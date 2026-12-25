//! PROTOTYPE (issue 111, branch `proto/111-envelope`): a 440 Hz sawtooth on voice 3 through a
//! slow release at volume 15 and 7, oracle against the shipped 6581 parameters: the level error
//! per envelope code (ENV3), the two scaled to match over the sustained part.

use sidra_sid::Model;
use sidra_sid::registry::{self, Params};
use xtask::fit::{self, Command, Group, PAL, Stimulus, render, simulate};

#[test]
#[ignore = "prototype; needs the fit-oracle harness"]
fn release() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let text = std::fs::read_to_string(root.join("crates/sidra-sid/src/params/fitted.rs")).unwrap();
    let ms = |n: u32| Command::Clock(PAL / 1000 * n);
    let w = |r: u8, v: u8| Command::Write(r, v);
    let mut commands = vec![ms(100)];
    for vol in [0x0F, 0x07] {
        commands.extend([w(0x18, vol), w(0x0E, 0x45), w(0x0F, 0x1D), w(0x13, 0x00), w(0x14, 0xFA)]);
        commands.extend([w(0x12, 0x21), ms(300), w(0x12, 0x20), ms(7000)]);
    }
    let stimulus = Stimulus { group: Group::Dac, model: Model::Mos6581, clock: PAL, commands };
    let harness = fit::harness(root).unwrap();
    let oracle = fit::capture(&harness, &stimulus, &root.join(fit::CACHE_DIR)).unwrap();
    let mut board = *registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    board.highpass.value = render::recorded_highpass(&text).unwrap();
    let run = simulate(Params::of(Model::Mos6581), &board, &stimulus);
    let env_mismatch = oracle.env3.iter().zip(&run.env3).filter(|(a, b)| a != b).count();
    println!("release: env3 mismatches {env_mismatch}");
    let start = (PAL / 10) as usize;
    let half = (PAL / 1000 * 7300) as usize;
    let len = oracle.output.len().min(run.output.len());
    for (v, range) in [(15, start..start + half), (7, start + half..(start + 2 * half).min(len))] {
        // Runs of constant ENV3 code; per code, the AC RMS of each.
        let mut per = std::collections::BTreeMap::<u8, (f64, f64, usize)>::new();
        let mut i = range.start;
        while i < range.end {
            let code = oracle.env3[i];
            let mut j = i;
            while j < range.end && oracle.env3[j] == code {
                j += 1;
            }
            if j - i > 2000 {
                let (a, b) = (i + 500, j);
                let r: Vec<f64> = oracle.output[a..b].iter().map(|&x| f64::from(x)).collect();
                let m = &run.output[a..b];
                let ac = |x: &[f64]| {
                    let mean = x.iter().sum::<f64>() / x.len() as f64;
                    x.iter().map(|v| (v - mean).powi(2)).sum::<f64>()
                };
                let e = per.entry(code).or_default();
                e.0 += ac(&r);
                e.1 += ac(m);
                e.2 += b - a;
            }
            i = j;
        }
        let db = |(r, m, n): (f64, f64, usize)| (10.0 * (r / n as f64).log10(), 10.0 * (m / n as f64).log10());
        per.remove(&0xFF);
        let top = db(*per.values().next_back().unwrap());
        for (&code, &e) in per.iter().rev() {
            let (r, m) = db(e);
            println!(
                "release vol {v:>2} env {code:3}: oracle {:7.2} dB rel  sidra {:7.2} dB rel  err {:+.3}",
                r - top.0,
                m - top.1,
                (m - top.1) - (r - top.0)
            );
        }
    }
}
