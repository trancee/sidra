//! PROTOTYPE (issue 92, throwaway): refits the filter stage alone (with EXTRA die scales) from
//! the committed levels and prints the loss and the fitted values.
use sidra_sid::{BoardKind, Model, registry::{self, Filter, Params}, params::fitted as f};
use std::sync::atomic::AtomicBool;
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, Stage, capture, harness, stage, stimuli};

fn main() {
    for (i, k) in ["LEAKV", "LEAKHP", "LEAKBP"].iter().enumerate() {
        let v: f64 = std::env::var(k).ok().map_or(0.0, |v| v.parse().unwrap());
        sidra_sid::filter::PROTO_LEAKS[i].store(v.to_bits(), std::sync::atomic::Ordering::Relaxed);
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut refs = Vec::new();
    for clock in [PAL, NTSC] {
        for s in stimuli(Model::Mos6581, clock) {
            if s.group != Group::Filter { continue; }
            let c = capture(&h, &s, &cache).unwrap();
            refs.push(stage::Reference { output: c.output.iter().map(|&v| f64::from(v)).collect(), osc3: c.osc3, stimulus: s });
        }
    }
    let p = *Params::of(Model::Mos6581);
    let board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    let mut c = stage::Candidate { params: p, board, output_gain: f::OUTPUT_GAIN.value, comparison_highpass: 1.2372116458937017, combined_snr: [f64::NAN; 4] };
    let t = std::time::Instant::now();
    let loss = stage::fit_stage(Stage::Filter, &mut c, &refs, &AtomicBool::new(false)).unwrap();
    let Filter::Die(d) = &c.params.filter else { panic!() };
    println!("EXTRA={} loss {loss:.4} in {:.0}s", std::env::var("EXTRA").unwrap_or_default(), t.elapsed().as_secs_f64());
    println!("  vcr {:?}\n  famp {:?}\n  fcv {:.3} 2r {:.2} vr {:.1} rf {:.2} range {:.3}", d.vcr.value, d.filter_amp.value, d.fc_volts.value, d.fc_dac.value.two_r, d.voice_resistor.value, d.res_feedback.value, c.params.voice_volts.value.range);
    println!("  resistors {:?}", d.resistors.value);
}
