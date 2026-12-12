//! PROTOTYPE (issue 95, throwaway): the filter stage alone from the committed fit. `NOFIT=1`
//! evaluates the committed values (with `ROUT` ohms); otherwise refits (`ROUT0` frees Rout).
use sidra_sid::{BoardKind, Model, params::fitted as f, registry::{self, Filter, Params}};
use std::sync::atomic::AtomicBool;
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, Stage, capture, harness, stage, stimuli};

fn main() {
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
    let mut p = *Params::of(Model::Mos6581);
    let Filter::Die(d) = &mut p.filter else { panic!() };
    d.vcr.value = f::VCR.value; d.filter_amp.value = f::FILTER_AMP.value; d.fc_dac.value = f::FC_DAC.value;
    d.fc_volts.value = f::FC_VOLTS.value; d.voice_resistor.value = f::VOICE_RESISTOR.value; d.res_feedback.value = f::RES_FEEDBACK.value;
    if let Ok(v) = std::env::var("UT") { d.vcr.value.ut = v.parse().unwrap(); }
    let board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    let mut c = stage::Candidate { params: p, board, output_gain: f::OUTPUT_GAIN.value, comparison_highpass: 1.2306747315759667, combined_snr: [f64::NAN; 4] };
    let t = std::time::Instant::now();
    let loss = stage::fit_stage(Stage::Filter, &mut c, &refs, &AtomicBool::new(false)).unwrap();
    let Filter::Die(d) = &c.params.filter else { panic!() };
    println!("ROUT={:?} ROUT0={:?} THETA0={:?} loss {loss:.4} in {:.0}s", std::env::var("ROUT").ok(), std::env::var("ROUT0").ok(), std::env::var("THETA0").ok(), t.elapsed().as_secs_f64());
    if std::env::var("NOFIT").is_err() {
        println!("  vcr {:?}\n  famp {:?}\n  fcv {:.3} 2r {:.2} vr {:.1} rf {:.2} range {:.3}", d.vcr.value, d.filter_amp.value, d.fc_volts.value, d.fc_dac.value.two_r, d.voice_resistor.value, d.res_feedback.value, c.params.voice_volts.value.range);
    }
}
