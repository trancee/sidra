//! PROTOTYPE (issue 88), throwaway: is the oracle's OSC3 for combined waveforms a function of
//! the 12-bit AND, or does it need the individual waveforms?
use std::collections::{BTreeMap, HashMap};
use sidra_sid::Model;
use sidra_sid::registry::Params;
use xtask::fit::{Command, Group, PAL, capture, harness, simulate, stimuli, CACHE_DIR};

fn minority<K>(m: &HashMap<K, BTreeMap<u8, u64>>) -> (u64, usize) {
    let mut e = 0; let mut amb = 0;
    for v in m.values() { let tot: u64 = v.values().sum(); let mx = *v.values().max().unwrap(); e += tot - mx; if v.len() > 1 { amb += 1; } }
    (e, amb)
}

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let h = harness(root).unwrap();
    let stim = stimuli(Model::Mos6581, PAL).into_iter().find(|s| s.group == Group::Combined).unwrap();
    let cap = capture(&h, &stim, &root.join(CACHE_DIR)).unwrap();
    let mut params = *Params::of(Model::Mos6581);
    let and = sidra_sid::registry::Pulldown { strength: 0.0, falloff: 0.0, threshold: 1.0 };
    params.combined.saw_tri.value = and;
    params.combined.pulse_tri.value = and;
    params.combined.pulse_saw.value = and;
    params.combined.pulse_saw_tri.value = and;
    let board = *sidra_sid::registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    // Replace voice 3's waveform bits with one waveform.
    let only = |bit: u8| {
        let mut s = stim.clone();
        for c in &mut s.commands {
            if let Command::Write(0x12, v) = c {
                if *v & 0xF0 != 0 && *v & 0x80 == 0 { *v = (*v & 0x0F) | bit; }
            }
        }
        simulate(&params, &board, &s).wave3
    };
    let combo = simulate(&params, &board, &stim);
    let (tri, saw, pul) = (only(0x10), only(0x20), only(0x40));
    let segs = stim.segments();
    for (name, w) in [("saw_tri", 0x30u8), ("pulse_tri", 0x50), ("pulse_saw", 0x60), ("pulse_saw_tri", 0x70)] {
        let mut by_and: HashMap<u16, BTreeMap<u8, u64>> = HashMap::new();
        let mut by_pair: HashMap<(u16, u16, u16), BTreeMap<u8, u64>> = HashMap::new();
        let (mut n, mut and_err) = (0u64, 0u64);
        for s in segs.iter().skip(1).filter(|s| s.regs[0x12] & 0xF0 == w) {
            for i in s.range() {
                let a = combo.wave3[i];
                let r = cap.osc3[i];
                n += 1;
                if (a >> 4) as u8 != r { and_err += 1; }
                *by_and.entry(a).or_default().entry(r).or_default() += 1;
                let key = (if w & 0x10 != 0 { tri[i] } else { 0 }, if w & 0x20 != 0 { saw[i] } else { 0 }, if w & 0x40 != 0 { pul[i] } else { 0 });
                *by_pair.entry(key).or_default().entry(r).or_default() += 1;
            }
        }
        let (ae, aamb) = minority(&by_and);
        let (pe, pamb) = minority(&by_pair);
        let fitted = match w { 0x30 => sidra_sid::params::fitted::COMBINED.saw_tri.value, 0x50 => sidra_sid::params::fitted::COMBINED.pulse_tri.value, _ => and };
        let mut bad: Vec<_> = by_and.iter().filter_map(|(&a, m)| { let r = *m.keys().next().unwrap(); let p = (fitted.apply(a) >> 4) as u8; (p != r).then(|| (a, r, p, m.values().sum::<u64>())) }).collect();
        bad.sort();
        let bad_n: u64 = bad.iter().map(|b| b.3).sum();
        if let Ok(dir) = std::env::var("TABLE") {
            let mut t: Vec<_> = by_and.iter().map(|(&a, m)| format!("{a} {} {}", m.keys().next().unwrap(), m.values().sum::<u64>())).collect();
            t.sort();
            std::fs::write(format!("{dir}/{name}.txt"), t.join("\n")).unwrap();
        }
        println!("{name}: fitted-pulldown errors {bad_n} samples over {} keys", bad.len());
        if std::env::var("DUMP").is_ok_and(|d| d == name) {
            for (a, r, p, c) in &bad { println!("  and {a:012b} ref {:08b}0000 fit {:08b}0000 x{c}", r, p); }
        }
        println!("{name}: n={n} plainAND_err={and_err} | best-fn-of-AND err={ae} ({aamb}/{} ambiguous keys) | best-fn-of-inputs err={pe} ({pamb}/{} ambiguous)",
            by_and.len(), by_pair.len());
    }
}
