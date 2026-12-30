//! PROTOTYPE (issue 95): the first 10 s of Wizball #7's vsid write stream, one voice at a time,
//! through the fit oracle and the compiled 6581: does the fit oracle see the T2 imbalance?

use sidra_sid::Model;
use xtask::fit::Command::{Clock, Write};
use xtask::fit::stage::{Candidate, Reference, model_outputs};
use xtask::fit::{CACHE_DIR, Group, PAL, Stimulus, capture, harness, render};

#[test]
#[ignore]
fn proto_wizdump() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let dump = std::fs::read_to_string("/Users/grosswilerp/Projects/sidra/.cache/t2/vsid-dump/Wizball-7.txt").unwrap();
    let limit = 10 * 985_248u64;
    let text = std::fs::read_to_string(root.join("crates/sidra-sid/src/params/fitted.rs")).unwrap();
    let mut candidate = Candidate::initial(Model::Mos6581);
    candidate.params = *sidra_sid::registry::Params::of(Model::Mos6581);
    candidate.comparison_highpass = render::recorded_highpass(&text).unwrap();
    for (variant, solo) in [(0u8, 0usize), (1, 0), (2, 0), (0, 5), (1, 5)] {
        let mut last = [0u8; 3];
        let mut commands = vec![];
        let mut t = 0u64;
        for line in dump.lines() {
            let f: Vec<u64> = line.split(' ').map(|x| x.parse().unwrap()).collect();
            t += f[0];
            if t > limit {
                break;
            }
            if f[0] > 0 {
                commands.push(Clock(f[0] as u32));
            }
            let mut reg = f[1] as u8;
            if variant >= 30 {
                let (src, dst) = ((variant - 30) / 3, (variant - 30) % 3);
                if reg < 21 {
                    if reg / 7 != src { continue; }
                    reg = reg % 7 + 7 * dst;
                }
                if reg == 23 { commands.push(Write(23, (f[2] as u8) & 0xF0)); continue; }
                commands.push(Write(reg, f[2] as u8));
                continue;
            }
            if variant >= 20 {
                if (14..21).contains(&reg) { continue; }
                if (7..14).contains(&reg) { reg += 7; }
            }
            let voice = usize::from(reg / 7);
            if reg < 21 && solo != 9 && voice != solo && !(variant >= 20 && voice == 2) {
                continue;
            }
            let mut value = f[2] as u8;
            match (variant, reg) {
                (1, 21) => value = 0,
                (1, 22) => value = 56,
                (2, 23) => value &= 0x0F,
                (3, 23) => value &= 0xF0,
                (4, 22) => value = (value as u32 * 2).min(255) as u8,
                (5..=8, 23) => value &= 0xF0,
                (9, 1 | 8) => value /= 4,
                (11, 4 | 11) => value |= 1,
                (13, 6 | 13) => value &= 0xF0,
                (14, 4 | 11) if value & 0xF0 != 0 => value |= 1,
                (15, 6 | 13) => value |= 0x0F,
                (21, 20) => value &= 0xF0,
                (22, 20) => value |= 0x0F,
                (16, 4 | 11 | 18) => {
                    let v = usize::from(reg / 7);
                    if value & 0xF0 == 0 && value & 0x08 == 0 { value = last[v] & 0xF0; } else { last[v] = value; }
                }
                (12, 4) => value = if value & 0x80 != 0 { value & 0x0F | 0x20 } else { value },
                (10, 8) => value /= 16,
                (5, 18) => value |= 1,
                (6, 19) => value = 0,
                (7, 18) => value = (value & 0x0F) | 0x20,
                (8, 18) => value = (value & 0x0F) | 0x10,
                _ => {}
            }
            commands.push(Write(reg, value));
        }
        commands.push(Clock((limit - t.min(limit)) as u32 + 1000));
        let stimulus = Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands };
        let c = capture(&harness, &stimulus, &root.join(CACHE_DIR)).unwrap();
        let reference = Reference { output: c.output.iter().map(|&v| f64::from(v)).collect(), osc3: c.osc3, env3: c.env3, stimulus };
        let run = model_outputs(&candidate, std::slice::from_ref(&reference)).remove(0);
        let model = &run.output;
        let oracle = &reference.output;
        let n = oracle.len().min(model.len());
        let rms = |x: &[f64]| {
            let m = x.iter().sum::<f64>() / x.len() as f64;
            (x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / x.len() as f64).sqrt()
        };
        let range = n / 5..n;
        let name = if variant >= 30 { format!("stream v{} on voice {}", (variant - 30) / 3 + 1, (variant - 30) % 3 + 1) } else { format!("v{} variant {variant}", solo + 1) };
        let highpass = |x: &[f64], hz: f64| {
            let a = (-2.0 * std::f64::consts::PI * hz / 985_248.0).exp();
            let mut y = vec![0.0; x.len()];
            for i in 1..x.len() {
                y[i] = a * (y[i - 1] + x[i] - x[i - 1]);
            }
            y
        };
        let lowband = |x: &[f64]| {
            let h = highpass(x, 40.0);
            let a = (-2.0 * std::f64::consts::PI * 40.0 / 985_248.0).exp();
            let mut y = vec![0.0; x.len()];
            for i in 1..x.len() { y[i] = a * y[i - 1] + (1.0 - a) * x[i]; }
            let _ = h;
            y
        };
        let db = |m: &[f64], o: &[f64]| 20.0 * (rms(&m[n / 5..n]) / rms(&o[n / 5..n])).log10();
        if (20..30).contains(&variant) {
            let m = run.env3.len().min(reference.env3.len());
            let diff = (0..m).filter(|&i| run.env3[i] != reference.env3[i]).count();
            let first = (0..m).find(|&i| run.env3[i] != reference.env3[i]);
            let mean = |e: &[u8]| e.iter().map(|&v| f64::from(v)).sum::<f64>() / e.len() as f64;
            println!("   env3 differs at {diff}/{m} cycles, first {first:?}, mean model {:.2} oracle {:.2}", mean(&run.env3[..m]), mean(&reference.env3[..m]));
            if let Some(i) = first { println!("   around: model {:?} oracle {:?}", &run.env3[i.saturating_sub(3)..(i+30).min(m)], &reference.env3[i.saturating_sub(3)..(i+30).min(m)]); }
        }
        println!("   hp40 {:+.2}  hp1000 {:+.2}  lp40 {:+.2}  lp40 rms model {:.3e} oracle {:.3e}",
            db(&highpass(&model[..n], 40.0), &highpass(&oracle[..n], 40.0)),
            db(&highpass(&model[..n], 1000.0), &highpass(&oracle[..n], 1000.0)),
            db(&lowband(&model[..n]), &lowband(&oracle[..n])),
            rms(&lowband(&model[..n])[n / 5..n]), rms(&lowband(&oracle[..n])[n / 5..n]));
        if solo == 5 { println!("   silent rms model {:.3e} V oracle {:.3e}", rms(&model[n / 5..n]), rms(&oracle[n / 5..n])); }
        println!("{name}: model-oracle {:+.2} dB", 20.0 * (rms(&model[range.clone()]) / rms(&oracle[range])).log10());
    }
}
