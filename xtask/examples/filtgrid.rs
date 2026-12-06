//! PROTOTYPE (issue 89, throwaway): filter-stage loss evaluator.
//! stdin lines: vt kp n fc_volts res_fb res_fixed binres(0/1) [ntsc_dt(0/1)]
use sidra_sid::Model;
use sidra_sid::registry::{Filter, Params};
use std::io::BufRead;
use xtask::fit::{self, Group, NTSC, PAL, loss::log_psd_db};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let harness = fit::harness(root).unwrap();
    let cache = root.join(fit::CACHE_DIR);
    let mut refs = Vec::new();
    for clock in [PAL, NTSC] {
        for s in fit::stimuli(Model::Mos6581, clock) {
            if s.group == Group::Filter {
                let cap = fit::capture(&harness, &s, &cache).unwrap();
                let o: Vec<f64> = cap.output.iter().map(|&v| f64::from(v)).collect();
                refs.push((s, o));
            }
        }
    }
    let mut board =
        *sidra_sid::registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.224;
    let die_res = match Params::of(Model::Mos6581).filter {
        Filter::Die(d) => d.resistors.value.res,
        _ => unreachable!(),
    };
    for line in std::io::stdin().lock().lines() {
        let a: Vec<f64> = line
            .unwrap()
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let mut params = *Params::of(Model::Mos6581);
        if let Filter::Die(d) = &mut params.filter {
            (d.vcr.value.vt, d.vcr.value.kp, d.vcr.value.n) = (a[0], a[1], a[2]);
            d.fc_volts.value = a[3];
            if a.len() > 10 {
                d.fc_dac.value.two_r = d.fc_dac.value.r * a[10];
            }
            if a.len() > 11 {
                d.fc_dac.value.terminated = a[11] != 0.0;
            }
            if a.len() > 8 {
                (d.filter_amp.value.gain, d.filter_amp.value.swing) = (a[7], a[8]);
            }
            d.res_feedback.value = a[4];
            if a.len() > 9 {
                d.voice_resistor.value *= a[9];
            }
            let r = &mut d.resistors.value;

            if a[6] != 0.0 {
                let total: f64 = die_res.iter().map(|k| 1.0 / k).sum();
                let msb = 15.0 / 8.0 / total;
                r.res = [8.0 * msb, 4.0 * msb, 2.0 * msb, msb];
            }
        }
        let losses: Vec<f64> = std::thread::scope(|sc| {
            let hs: Vec<_> = refs
                .iter()
                .map(|(s, o)| {
                    let (params, board) = (&params, &board);
                    sc.spawn(move || {
                        let run = fit::simulate(params, board, s);
                        if s.clock == PAL && std::env::var_os("DUMP").is_some() {
                            let b: Vec<u8> = run
                                .output
                                .iter()
                                .flat_map(|v| (*v as f32).to_le_bytes())
                                .collect();
                            std::fs::write(root.join(".cache/diag89/best.f32"), b).unwrap();
                        }
                        let blocks: Vec<_> = s
                            .segments()
                            .iter()
                            .skip(1)
                            .filter(|g| g.len > 1024)
                            .map(|g| {
                                let r = g.start + 1024..g.start + g.len;
                                (&o[r.clone()], &run.output[r])
                            })
                            .collect();
                        log_psd_db(&blocks)
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mean = losses.iter().sum::<f64>() / losses.len() as f64;
        println!("{mean:.4} {losses:.4?}");
    }
}
