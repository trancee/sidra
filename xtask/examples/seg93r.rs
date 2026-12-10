//! PROTOTYPE (issue 93, throwaway): per-segment distortion residual at the chain's final values.
use sidra_sid::{BoardKind, Model, params::fitted as f, registry::{self, Params}};
use std::sync::atomic::AtomicBool;
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, Stage, capture, harness, loss::snr_db, simulate, stage, stimuli};

pub fn chain_params() -> (Params, registry::Board) {
    let mut p = *Params::of(Model::Mos6581);
    if let registry::Filter::Die(d) = &mut p.filter {
        d.amp.value = f::AMP.value;
        d.vol_amp.value = f::VOL_AMP.value;
        d.ext_in.value = f::EXT_IN.value;
        d.filter_amp.value = f::FILTER_AMP.value;
        d.vcr.value = f::VCR.value;
        d.fc_dac.value = f::FC_DAC.value;
        d.fc_volts.value = f::FC_VOLTS.value;
        d.voice_resistor.value = f::VOICE_RESISTOR.value;
        d.res_feedback.value = f::RES_FEEDBACK.value;
        d.resistors.value.mode = f::MODE_RESISTOR.value;
    }
    p.voice_volts.value = f::VOICE_VOLTS.value;
    p.voice_dc.value = f::VOICE_DC.value;
    let mut b = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    b.highpass.value = 1.2327172001174742;
    (p, b)
}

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
    let (params, board) = chain_params();
    let shipped = *Params::of(Model::Mos6581);
    println!("shipped Params::of: {:.2} dB", mean_snr(&shipped, &board, &refs));
    println!("chain values (dac_dc amps): {:.2} dB", mean_snr(&params, &board, &refs));
    let mut c = stage::Candidate { params, board, output_gain: f::OUTPUT_GAIN.value, comparison_highpass: board.highpass.value, combined_snr: [f64::NAN; 4] };
    let t = std::time::Instant::now();
    let loss = stage::fit_stage(Stage::Distortion, &mut c, &refs, &AtomicBool::new(false)).unwrap();
    println!("distortion refit {loss:.3} dB in {:.0?}", t.elapsed());
    let registry::Filter::Die(d) = &c.params.filter else { panic!() };
    println!("mode {} amp {:?}\nvol {:?}\next {} volts {:?}", d.resistors.value.mode, d.amp.value, d.vol_amp.value, d.ext_in.value, c.params.voice_volts.value);
    table(&c.params, &board, &refs);
}

fn mean_snr(p: &Params, b: &registry::Board, refs: &[stage::Reference]) -> f64 {
    refs.iter().map(|r| { let m = simulate(p, b, &r.stimulus).output; let k = r.stimulus.segments()[0].len; snr_db(&r.output[k..], &m[k..]).db }).sum::<f64>() / refs.len() as f64
}

pub fn table(params: &Params, board: &registry::Board, refs: &[stage::Reference]) {
    for rf in refs {
            let s = &rf.stimulus;
            let r = &rf.output;
            let m = simulate(params, board, s).output;
            let clock = s.clock;
            let segs = s.segments();
            let skip = segs[0].len;
            let l = snr_db(&r[skip..], &m[skip..]);
            let n = (r.len() - skip) as f64;
            let total: f64 = r[skip..].iter().zip(&m[skip..]).map(|(a, b)| (a - l.gain * b - l.offset).powi(2)).sum();
            println!("clock {clock} snr {:.2} dB gain {:.3} offset {:.0} res_rms {:.0}", l.db, l.gain, l.offset, (total / n).sqrt());
            println!("seg  ctl1 ctl2 ctl3 filt mode  share%  meanres  ref_mu  sim_mu  ref_ac  sim_ac");
            for (i, g) in segs.iter().enumerate().skip(1) {
                let rr = g.range();
                let k = rr.len() as f64;
                let res: Vec<f64> = rr.clone().map(|t| r[t] - l.gain * m[t] - l.offset).collect();
                let e: f64 = res.iter().map(|x| x * x).sum();
                let mr = res.iter().sum::<f64>() / k;
                let mu = |v: &dyn Fn(usize) -> f64| rr.clone().map(|t| v(t)).sum::<f64>() / k;
                let ac = |v: &dyn Fn(usize) -> f64| { let m0 = mu(v); (rr.clone().map(|t| (v(t) - m0).powi(2)).sum::<f64>() / k).sqrt() };
                let rf = |t: usize| r[t];
                let sf = |t: usize| l.gain * m[t] + l.offset;
                if e / total > 0.01 || std::env::var("SEGALL").is_ok() {
                    println!("{i:3}  {:02X}   {:02X}   {:02X}   {:02X}   {:02X}  {:6.2} {:8.0} {:7.0} {:7.0} {:7.0} {:7.0}", g.regs[4], g.regs[11], g.regs[18], g.regs[0x17], g.regs[0x18], 100.0 * e / total, mr, mu(&rf), mu(&sf), ac(&rf), ac(&sf));
                }
            }
        }
    
}
