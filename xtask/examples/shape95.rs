//! PROTOTYPE (issue 95, throwaway): dumps oracle vs sidra filter-stage outputs with the
//! committed filter fit, per stimulus, for the Python loss breakdown in prototype/92-filter-shape.
use sidra_sid::{BoardKind, Model, params::fitted as f, registry::{self, Filter, Params}};
use std::io::Write;
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, capture, harness, loss::log_psd_db, simulate, stimuli};

fn main() {
    let th: f64 = std::env::var("THETA").ok().map_or(0.0, |v| v.parse().unwrap());
    sidra_sid::PROTO_THETA.store(th.to_bits(), std::sync::atomic::Ordering::Relaxed);
    let tau: f64 = std::env::var("TAU").ok().map_or(0.0, |v| v.parse().unwrap());
    sidra_sid::PROTO_TAU.store(tau.to_bits(), std::sync::atomic::Ordering::Relaxed);
    let rout: f64 = std::env::var("ROUT").ok().map_or(0.0, |v| v.parse().unwrap());
    sidra_sid::PROTO_ROUT.store(rout.to_bits(), std::sync::atomic::Ordering::Relaxed);
    let hp: f64 = std::env::var("HP").ok().map_or(1.2306747315759667, |v| v.parse().unwrap());
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let out = root.join(".cache/diag95");
    std::fs::create_dir_all(&out).unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut p = *Params::of(Model::Mos6581);
    let Filter::Die(d) = &mut p.filter else { panic!() };
    d.vcr.value = f::VCR.value; d.filter_amp.value = f::FILTER_AMP.value; d.fc_dac.value = f::FC_DAC.value;
    d.fc_volts.value = f::FC_VOLTS.value; d.voice_resistor.value = f::VOICE_RESISTOR.value; d.res_feedback.value = f::RES_FEEDBACK.value;
    let env = |k: &str, d: f64| std::env::var(k).ok().map_or(d, |v| v.parse().unwrap());
    // Overrides from a refit: VT KP N GAIN SWING FCV TWOR VR RF RANGE.
    d.vcr.value.vt = env("VT", d.vcr.value.vt); d.vcr.value.kp = env("KP", d.vcr.value.kp); d.vcr.value.n = env("N", d.vcr.value.n);
    d.filter_amp.value.gain = env("GAIN", d.filter_amp.value.gain); d.filter_amp.value.swing = env("SWING", d.filter_amp.value.swing);
    d.fc_volts.value = env("FCV", d.fc_volts.value); d.fc_dac.value.two_r = env("TWOR", d.fc_dac.value.two_r);
    d.voice_resistor.value = env("VR", d.voice_resistor.value); d.res_feedback.value = env("RF", d.res_feedback.value);
    d.resistors.value.bp_leak *= env("BPLEAK", 1.0); d.resistors.value.lp_leak *= env("LPLEAK", 1.0);
    p.voice_volts.value.range = env("RANGE", p.voice_volts.value.range);
    let dump = std::env::var("NODUMP").is_err();
    let mut board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    board.highpass.value = hp;
    let (mut total, mut n) = (0.0, 0);
    for (ci, clock) in [PAL, NTSC].into_iter().enumerate() {
        for (si, s) in stimuli(Model::Mos6581, clock).into_iter().enumerate() {
            if s.group != Group::Filter { continue; }
            let c = capture(&h, &s, &cache).unwrap();
            let r: Vec<f64> = c.output.iter().map(|&v| f64::from(v)).collect();
            let m = simulate(&p, &board, &s).output;
            let segs: Vec<_> = s.segments().into_iter().skip(1).filter(|g| g.len > 1024).collect();
            let blocks: Vec<_> = segs.iter().map(|g| { let rg = g.start + 1024..g.start + g.len; (&r[rg.clone()], &m[rg]) }).collect();
            let loss = log_psd_db(&blocks);
            total += loss; n += 1;
            let tag = format!("{ci}_{si}");
            if !dump { continue; }
            let mut fo = std::fs::File::create(out.join(format!("{tag}.f64"))).unwrap();
            for (a, b) in r.iter().zip(&m) { fo.write_all(&a.to_le_bytes()).unwrap(); fo.write_all(&b.to_le_bytes()).unwrap(); }
            let mut fs = std::fs::File::create(out.join(format!("{tag}.segs"))).unwrap();
            for g in &segs { writeln!(fs, "{} {} {}", g.start, g.len, g.regs.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(",")).unwrap(); }
            println!("{tag} loss {loss:.3} segs {}", segs.len());
        }
    }
    println!("mean {:.3}", total / f64::from(n));
}
