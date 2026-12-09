//! PROTOTYPE (issue 93, throwaway): one levels fit over Dac + Dc + Distortion together, from both basins.
#[path = "eval93r.rs"]
#[allow(dead_code)]
mod eval;
use sidra_sid::{Model, registry::{self, Params}};
use std::sync::atomic::AtomicBool;
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, Stage, capture, harness, loss::snr_db, simulate, stage, stimuli};

fn refs(group: Group) -> Vec<stage::Reference> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut v = Vec::new();
    for clock in [PAL, NTSC] {
        for s in stimuli(Model::Mos6581, clock) {
            if s.group != group { continue; }
            let c = capture(&h, &s, &cache).unwrap();
            v.push(stage::Reference { output: c.output.iter().map(|&x| f64::from(x)).collect(), osc3: c.osc3, stimulus: s });
        }
    }
    v
}

fn mean_snr(p: &Params, b: &registry::Board, refs: &[stage::Reference]) -> f64 {
    refs.iter().map(|r| { let m = simulate(p, b, &r.stimulus).output; let k = r.stimulus.segments()[0].len; snr_db(&r.output[k..], &m[k..]).db }).sum::<f64>() / refs.len() as f64
}

fn main() {
    let (dac, dc, dist) = (refs(Group::Dac), refs(Group::Dc), refs(Group::Distortion));
    println!("refs: dac {} dc {} distortion {}", dac.len(), dc.len(), dist.len());
    // fit_stage keeps only its stage's group, so relabel the Dac and Dc references.
    let all: Vec<_> = dac.iter().chain(&dc).chain(&dist).cloned().map(|mut r| { r.stimulus.group = Group::Distortion; r }).collect();
    for (name, (p, b)) in [("chain", eval::chain()), ("endpoint", eval::endpoint())] {
        let mut c = stage::Candidate { params: p, board: b, output_gain: 1.0, comparison_highpass: b.highpass.value, combined_snr: [f64::NAN; 4] };
        let t = std::time::Instant::now();
        let loss = stage::fit_stage(Stage::Distortion, &mut c, &all, &AtomicBool::new(false)).unwrap();
        let registry::Filter::Die(d) = &c.params.filter else { panic!() };
        println!("from {name}: joint {loss:.2} dB in {:.0?}; dac {:.2} dc {:.2} distortion {:.2}", t.elapsed(),
            mean_snr(&c.params, &b, &dac), mean_snr(&c.params, &b, &dc), mean_snr(&c.params, &b, &dist));
        println!("  mode {:.1} amp {:?}\n  vol {:?}\n  ext {:.3} zero {:.3}", d.resistors.value.mode, d.amp.value, d.vol_amp.value, d.ext_in.value, c.params.voice_volts.value.zero);
    }
}
