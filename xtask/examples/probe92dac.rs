//! PROTOTYPE (issue 92, throwaway): dac_dc SNR under the pre-issue-90 voice volts / amps.
use sidra_sid::{BoardKind, Model, params::fitted as f, registry::{self, Amp, Filter, Params, VoiceVolts}};
use std::sync::atomic::AtomicBool;
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, Stage, capture, harness, loss::snr_db, simulate, stage, stimuli};

fn main() {
    let variant = std::env::args().nth(1).unwrap_or_default();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut refs = Vec::new();
    for clock in [PAL, NTSC] {
        for s in stimuli(Model::Mos6581, clock) {
            if !matches!(s.group, Group::Dac | Group::Dc) { continue; }
            let c = capture(&h, &s, &cache).unwrap();
            refs.push(stage::Reference { output: c.output.iter().map(|&v| f64::from(v)).collect(), osc3: c.osc3, stimulus: s });
        }
    }
    let mut p = *Params::of(Model::Mos6581);
    let Filter::Die(d) = &mut p.filter else { panic!() };
    let old_amp = Amp { centre: 6.0, gain: 8.156734192502013, swing: 6.0, tail: 0.0 };
    if variant.contains("amp") { d.amp.value = old_amp; d.vol_amp.value = old_amp; }
    if variant.contains("volts") { p.voice_volts.value = VoiceVolts { zero: 6.959116567527723, range: 2.1019116209729907 }; }
    if let Some(r) = std::env::var("RANGE").ok() { p.voice_volts.value.range = r.parse().unwrap(); }
    if let Some(k) = std::env::var("K").ok() {
        let k: f64 = k.parse().unwrap();
        let Filter::Die(d) = &mut p.filter else { panic!() };
        let c0 = d.amp.value.centre;
        p.voice_volts.value.zero = c0 + (p.voice_volts.value.zero - c0) * k;
        p.voice_volts.value.range *= k;
        d.amp.value.gain /= k; d.amp.value.tail /= k;
    }
    let board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    let mut c = stage::Candidate { params: p, board, output_gain: f::OUTPUT_GAIN.value, comparison_highpass: 1.2372116458937017, combined_snr: [f64::NAN; 4] };
    let eval = |c: &stage::Candidate| {
        let mut b = c.board; b.highpass.value = c.comparison_highpass;
        refs.iter().map(|r| {
            let m = simulate(&c.params, &b, &r.stimulus).output;
            let skip = r.stimulus.segments().first().map_or(0, |s| s.len);
            snr_db(&r.output[skip..], &m[skip..]).db
        }).sum::<f64>() / refs.len() as f64
    };
    println!("{variant}: fixed {:.3} vv {:?}", eval(&c), c.params.voice_volts.value);
    if std::env::var("REFIT").is_ok() {
        let loss = stage::fit_stage(Stage::DacDc, &mut c, &refs, &AtomicBool::new(false)).unwrap();
        let Filter::Die(d) = &c.params.filter else { panic!() };
        println!("{variant}: refit {loss:.3} vv {:?} amp {:?} vol {:?} dc {:#x}", c.params.voice_volts.value, d.amp.value, d.vol_amp.value, c.params.voice_dc.value);
    }
}
