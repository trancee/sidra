//! PROTOTYPE (issue 111, branch `proto/111-envelope`): the T2-style envelope error (10 ms RMS
//! in dB, sidra scaled to the oracle's loudness, frames above -50 dBFS) of the shipped 6581
//! parameters on the fit-oracle references. Run once per `fitted.rs` to compare builds.

use sidra_sid::Model;
use sidra_sid::registry::{self, Params};
use xtask::fit::{self, Group, render, simulate};

fn envelope_db(x: &[f64], win: usize) -> Vec<f64> {
    x.chunks_exact(win)
        .map(|c| {
            let rms = (c.iter().map(|v| v * v).sum::<f64>() / win as f64).sqrt();
            (20.0 * (rms + 1e-12).log10()).max(-60.0)
        })
        .collect()
}

fn centre(x: &[f64]) -> Vec<f64> {
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    x.iter().map(|v| v - mean).collect()
}

fn p95(mut d: Vec<f64>) -> f64 {
    d.sort_by(f64::total_cmp);
    d.get(d.len() * 95 / 100).copied().unwrap_or(0.0)
}

#[test]
#[ignore = "prototype; needs the fit-oracle captures"]
fn envelope() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (references, _) = fit::references(root).unwrap();
    let text = std::fs::read_to_string(root.join("crates/sidra-sid/src/params/fitted.rs")).unwrap();
    let params = *Params::of(Model::Mos6581);
    let mut board = *registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    board.highpass.value = render::recorded_highpass(&text).unwrap();
    for r in references.iter().filter(|r| r.stimulus.model == Model::Mos6581) {
        if !matches!(r.stimulus.group, Group::Dac | Group::Dc | Group::Distortion) {
            continue;
        }
        let run = simulate(&params, &board, &r.stimulus);
        let win = r.stimulus.clock as usize / 100;
        let skip = r.stimulus.segments()[0].len;
        let reference: Vec<f64> = centre(&r.output[skip..]).iter().map(|v| v / 32768.0).collect();
        let model = centre(&run.output[skip..]);
        let std = |x: &[f64]| (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
        let gain = std(&reference) / std(&model).max(1e-12);
        let model: Vec<f64> = model.iter().map(|v| v * gain).collect();
        let (er, em) = (envelope_db(&reference, win), envelope_db(&model, win));
        let d: Vec<f64> = er
            .iter()
            .zip(&em)
            .filter(|(r, _)| **r > -50.0)
            .map(|(r, m)| (r - m).abs())
            .collect();
        let signed: Vec<f64> = er.iter().zip(&em).filter(|(r, _)| **r > -50.0).map(|(r, m)| m - r).collect();
        let mean = d.iter().sum::<f64>() / d.len().max(1) as f64;
        let bias = signed.iter().sum::<f64>() / signed.len().max(1) as f64;
        println!(
            "env {:?} {} Hz: frames {} mean {mean:.3} p95 {:.3} bias {bias:+.3}",
            r.stimulus.group,
            r.stimulus.clock,
            d.len(),
            p95(d.clone())
        );
        if r.stimulus.group == Group::Distortion {
            // Each sawtooth segment's level error: filt, voices, volume.
            for (k, seg) in r.stimulus.segments().iter().skip(1).take(24).enumerate() {
                let range = seg.start - skip + win..seg.start - skip + seg.len;
                let (a, b) = (envelope_db(&reference[range.clone()], win), envelope_db(&model[range], win));
                let rl = a.iter().sum::<f64>() / a.len() as f64;
                let ml = b.iter().sum::<f64>() / b.len() as f64;
                println!(
                    "env dist {} filt {} voices {} vol {:>2}: ref {rl:7.2} dB err {:+.3}",
                    r.stimulus.clock, k / 12, k % 12 / 4 + 1, [15, 11, 7, 3][k % 4], ml - rl
                );
            }
        }
        if r.stimulus.group == Group::Dac {
            // Per 50 ms of the envelope walk: level and signed error, to see the compression shape.
            for (k, chunk) in er.chunks(5).zip(em.chunks(5)).enumerate() {
                let rl = chunk.0.iter().sum::<f64>() / chunk.0.len() as f64;
                let ml = chunk.1.iter().sum::<f64>() / chunk.1.len() as f64;
                println!("env dac {} t{:>4} ms: ref {rl:7.2} dB err {:+.3}", r.stimulus.clock, k * 50, ml - rl);
            }
        }
    }
}
