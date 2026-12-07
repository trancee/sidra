//! PROTOTYPE (issue 93, throwaway): where the distortion residual lives, per segment.
use sidra_sid::{BoardKind, Model, params::fitted as f, registry::{self, Params}};
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, capture, harness, loss::snr_db, simulate, stimuli};

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut params = *Params::of(Model::Mos6581);
    if let registry::Filter::Die(d) = &mut params.filter {
        d.amp.value = registry::Amp { centre: 4.892985419348799, gain: 0.2776407896834775, swing: 4.892985419348799, tail: 0.0 };
        d.vol_amp.value = registry::Amp { centre: 4.683262304803392, gain: 5.7295298025869705, swing: 4.683262304803392, tail: 0.0 };
        d.ext_in.value = 6.750853898175807;
    }
    params.voice_volts.value.zero = 6.333008986412583;
    params.voice_volts.value.range = 0.8958890719723154;
    let mut board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.2372116458937017;
    let _ = f::OUTPUT_GAIN;
    for clock in [PAL, NTSC] {
        for s in stimuli(Model::Mos6581, clock) {
            if s.group != Group::Distortion { continue; }
            let r: Vec<f64> = capture(&h, &s, &cache).unwrap().output.iter().map(|&v| f64::from(v)).collect();
            let m = simulate(&params, &board, &s).output;
            let segs = s.segments();
            let skip = segs[0].len;
            let l = snr_db(&r[skip..], &m[skip..]);
            let n = (r.len() - skip) as f64;
            let mean = r[skip..].iter().sum::<f64>() / n;
            let var: f64 = r[skip..].iter().map(|x| (x - mean).powi(2)).sum();
            let total: f64 = r[skip..].iter().zip(&m[skip..]).map(|(a, b)| (a - l.gain * b - l.offset).powi(2)).sum();
            println!("clock {clock} snr {:.2} dB gain {:.1}", l.db, l.gain);
            println!("seg  ctl1 ctl2 ctl3 filt mode  share%  meanres  ref_ac  sim_ac");
            for (i, g) in segs.iter().enumerate().skip(1) {
                let rr = g.range();
                let k = rr.len() as f64;
                let res: Vec<f64> = rr.clone().map(|t| r[t] - l.gain * m[t] - l.offset).collect();
                let e: f64 = res.iter().map(|x| x * x).sum();
                let mr = res.iter().sum::<f64>() / k;
                let ac = |v: &dyn Fn(usize) -> f64| { let mu = rr.clone().map(|t| v(t)).sum::<f64>() / k; (rr.clone().map(|t| (v(t) - mu).powi(2)).sum::<f64>() / k).sqrt() };
                let ra = ac(&|t| r[t]);
                let sa = ac(&|t| l.gain * m[t]);
                if e / total > 0.005 {
                    println!("{i:3}  {:02X}   {:02X}   {:02X}   {:02X}   {:02X}  {:6.2} {:8.0} {:7.0} {:7.0}", g.regs[4], g.regs[11], g.regs[18], g.regs[0x17], g.regs[0x18], 100.0 * e / total, mr, ra, sa);
                }
            }
            println!("var/n {:.0}  res/n {:.0}", var / n, total / n);
        }
    }
}
