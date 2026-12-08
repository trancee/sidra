//! PROTOTYPE (issue 93, throwaway): re-fits only the distortion stage from fitted.rs values.
//! TAIL93=1 adds the mixer and volume amps' tail slopes to the levels search.
use sidra_sid::{BoardKind, Model, params::fitted as f, registry::{self, Filter, Params}};
use std::sync::atomic::AtomicBool;
use xtask::fit::{Stage, NTSC, PAL, capture, harness, stage, stimuli, CACHE_DIR, Group};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut refs = Vec::new();
    for clock in [PAL, NTSC] {
        for s in stimuli(Model::Mos6581, clock) {
            if s.group != Group::Distortion { continue; }
            let c = capture(&h, &s, &cache).unwrap();
            refs.push(stage::Reference { output: c.output.iter().map(|&v| f64::from(v)).collect(), osc3: c.osc3, stimulus: s });
        }
    }
    let board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    let mut c = stage::Candidate {
        params: { let mut p = *Params::of(Model::Mos6581); fitted_filter(&mut p); p },
        board,
        output_gain: f::OUTPUT_GAIN.value,
        comparison_highpass: 1.2372116458937017,
        combined_snr: [f64::NAN; 4],
    };
    if std::env::var("FROM198").is_ok() {
        let Filter::Die(d) = &mut c.params.filter else { panic!() };
        d.amp.value = registry::Amp { centre: 4.892985419348799, gain: 0.2776407896834775, swing: 4.892985419348799, tail: 0.0 };
        d.vol_amp.value = registry::Amp { centre: 4.683262304803392, gain: 5.7295298025869705, swing: 4.683262304803392, tail: 0.0 };
        d.ext_in.value = 6.750853898175807;
        c.params.voice_volts.value.zero = 6.333008986412583;
        c.params.voice_volts.value.range = 0.8958890719723154;
    }
    let t = std::time::Instant::now();
    let loss = stage::fit_stage(Stage::Distortion, &mut c, &refs, &AtomicBool::new(false)).unwrap_or(f64::NAN);
    println!("distortion {loss:.3} dB in {:.0?}", t.elapsed());
    let Filter::Die(d) = &c.params.filter else { panic!() };
    println!("vr {} mode {} amp {:?}\nvol {:?}\next {} volts {:?} gain {}", d.voice_resistor.value, d.resistors.value.mode, d.amp.value, d.vol_amp.value, d.ext_in.value, c.params.voice_volts.value, c.output_gain);
}

fn fitted_filter(p: &mut sidra_sid::registry::Params) {
    use sidra_sid::params::fitted as ff;
    let sidra_sid::registry::Filter::Die(d) = &mut p.filter else { panic!() };
    d.vcr.value = ff::VCR.value; d.filter_amp.value = ff::FILTER_AMP.value; d.fc_dac.value = ff::FC_DAC.value;
    d.fc_volts.value = ff::FC_VOLTS.value; d.voice_resistor.value = ff::VOICE_RESISTOR.value; d.res_feedback.value = ff::RES_FEEDBACK.value;
}
