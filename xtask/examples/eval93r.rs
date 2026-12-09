//! PROTOTYPE (issue 93, throwaway): the distortion refit's end point on both stimulus groups, and a mode-resistor scan.
use sidra_sid::{BoardKind, Model, params::fitted as f, registry::{self, Amp, Params}};
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, capture, harness, loss::snr_db, simulate, stage, stimuli};

pub fn chain() -> (Params, registry::Board) { chain_params() }
fn chain_params() -> (Params, registry::Board) {
    let mut p = *Params::of(Model::Mos6581);
    if let registry::Filter::Die(d) = &mut p.filter {
        d.amp.value = f::AMP.value; d.vol_amp.value = f::VOL_AMP.value; d.ext_in.value = f::EXT_IN.value;
        d.filter_amp.value = f::FILTER_AMP.value; d.vcr.value = f::VCR.value; d.fc_dac.value = f::FC_DAC.value;
        d.fc_volts.value = f::FC_VOLTS.value; d.voice_resistor.value = f::VOICE_RESISTOR.value;
        d.res_feedback.value = f::RES_FEEDBACK.value; d.resistors.value.mode = f::MODE_RESISTOR.value;
    }
    p.voice_volts.value = f::VOICE_VOLTS.value; p.voice_dc.value = f::VOICE_DC.value;
    let mut b = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    b.highpass.value = 1.2327172001174742;
    (p, b)
}

pub fn endpoint() -> (Params, registry::Board) {
    let (mut p, b) = chain_params();
    if let registry::Filter::Die(d) = &mut p.filter {
        d.amp.value = Amp { centre: 2.839655531027184, gain: 0.018469220429758168, swing: 2.839655531027184, tail: 0.04433501191576426, knots: None };
        d.vol_amp.value = Amp { centre: 2.7049961405826783, gain: 6.788027764190473, swing: 2.7049961405826783, tail: 0.06184148592627225, knots: None };
        d.ext_in.value = 7.630717791165589;
        d.resistors.value.mode = 275.4571598072931;
    }
    p.voice_volts.value.zero = 6.737487865269378;
    (p, b)
}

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
    let dist = refs(Group::Distortion);
    let groups = [Group::Dac, Group::Dc];
    let (cp, b) = chain_params();
    let (ep, _) = endpoint();
    for g in groups {
        let r = refs(g);
        println!("{g:?}: chain {:.2} dB, distortion end point {:.2} dB", mean_snr(&cp, &b, &r), mean_snr(&ep, &b, &r));
    }
    for mode in [150.0, 275.46, 400.0, 550.0, 750.0, 1000.0] {
        let mut p = ep;
        if let registry::Filter::Die(d) = &mut p.filter { d.resistors.value.mode = mode; }
        println!("mode {mode:7.1} kΩ: distortion {:.2} dB", mean_snr(&p, &b, &dist));
    }
}
