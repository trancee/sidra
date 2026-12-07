//! PROTOTYPE (issue 93, throwaway): a static-level pre-fit (DC-structure segment means) by
//! multi-start Nelder–Mead, then the distortion stage from the best seed (with TAIL93 set).
use argmin::core::{CostFunction, Error, Executor};
use argmin::solver::neldermead::NelderMead;
use sidra_sid::{BoardKind, Model, params::fitted as f, registry::{self, Filter, Params}};
use std::sync::atomic::AtomicBool;
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, Stage, Stimulus, capture, harness, loss::snr_db, simulate, stage, stimuli};

const VDD: f64 = 12.0;

fn place(base: &stage::Candidate, x: &[f64]) -> stage::Candidate {
    let mut t = *base;
    let Filter::Die(die) = &mut t.params.filter else { panic!() };
    for (amp, x) in [(&mut die.amp.value, &x[0..3]), (&mut die.vol_amp.value, &x[3..6])] {
        amp.centre = x[0].clamp(0.01, VDD - 0.01);
        amp.gain = x[1].max(0.01);
        amp.swing = x[2].clamp(0.01, amp.centre.min(VDD - amp.centre));
    }
    die.ext_in.value = x[6].clamp(0.0, VDD);
    die.amp.value.tail = x[9].max(0.0);
    die.vol_amp.value.tail = x[10].max(0.0);
    let v = &mut t.params.voice_volts.value;
    v.zero = x[7];
    v.range = x[8];
    t
}

struct Static<'a> { base: stage::Candidate, s: &'a Stimulus, segs: Vec<std::ops::Range<usize>>, levels: Vec<f64> }

fn means(out: &[f64], segs: &[std::ops::Range<usize>]) -> Vec<f64> {
    segs.iter().map(|r| { let h = r.start + r.len() / 2; out[h..r.end].iter().sum::<f64>() / (r.end - h) as f64 }).collect()
}

impl Static<'_> {
    fn cost(&self, x: &[f64]) -> f64 {
        let c = place(&self.base, x);
        let mut b = c.board;
        b.highpass.value = c.comparison_highpass;
        let m = means(&simulate(&c.params, &b, self.s).output, &self.segs);
        let n = m.len() as f64;
        let (mm, mr) = (m.iter().sum::<f64>() / n, self.levels.iter().sum::<f64>() / n);
        let cov: f64 = m.iter().zip(&self.levels).map(|(a, r)| (a - mm) * (r - mr)).sum();
        let var: f64 = m.iter().map(|a| (a - mm).powi(2)).sum();
        // Hold the level gain near the oracle's known volts-to-output scale.
        let g = f::OUTPUT_GAIN.value;
        let k = if var > 0.0 { cov / var } else { 0.0 };
        let _ = k;
        let off = mr - g * mm;
        (m.iter().zip(&self.levels).map(|(a, r)| (r - g * a - off).powi(2)).sum::<f64>() / n).sqrt()
    }
}

impl CostFunction for &Static<'_> {
    type Param = Vec<f64>;
    type Output = f64;
    fn cost(&self, x: &Self::Param) -> Result<f64, Error> { Ok(Static::cost(self, x)) }
}

fn nm(p: &Static, x0: Vec<f64>) -> (Vec<f64>, f64) {
    let mut simplex = vec![x0.clone()];
    for i in 0..x0.len() { let mut v = x0.clone(); v[i] += if v[i] == 0.0 { 0.1 } else { v[i] * 0.1 }; simplex.push(v); }
    let s = NelderMead::new(simplex).with_sd_tolerance(1e-2).unwrap();
    let st = Executor::new(p, s).configure(|s| s.max_iters(600)).run().unwrap().state;
    (st.best_param.unwrap(), st.best_cost)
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
    let board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    let base = stage::Candidate { params: *Params::of(Model::Mos6581), board, output_gain: f::OUTPUT_GAIN.value, comparison_highpass: 1.2372116458937017, combined_snr: [f64::NAN; 4] };
    let r0 = &refs[0];
    let segs: Vec<_> = r0.stimulus.segments().iter().skip(1)
        .filter(|g| [4, 11, 18].iter().all(|&i| g.regs[i] & 0x20 == 0) && g.regs[4] != 0x08)
        .map(|g| g.range()).collect();
    println!("{} static segments", segs.len());
    let p = Static { base, s: &r0.stimulus, levels: means(&r0.output, &segs), segs };
    let t = std::time::Instant::now();
    let Filter::Die(d) = &base.params.filter else { panic!() };
    let cur = vec![d.amp.value.centre, d.amp.value.gain, d.amp.value.swing, d.vol_amp.value.centre, d.vol_amp.value.gain, d.vol_amp.value.swing, d.ext_in.value, base.params.voice_volts.value.zero, base.params.voice_volts.value.range, 0.0, 0.0];
    println!("current {:.0} ({:.1?})", p.cost(&cur), t.elapsed());
    // Seeds: mixer centre and voice zero spread over the rails, so the first input can saturate.
    let mut seeds = Vec::new();
    for mc in [3.0f64, 4.5, 6.0, 7.5] { for dz in [-3.0, -1.5, 1.5, 3.0] { for mg in [3.0, 20.0] { for tail in [0.0, 0.2] {
        seeds.push(vec![mc, mg, mc.min(VDD - mc) * 0.8, 6.0, 5.0, 4.5, mc + dz, mc + dz, 1.0, tail, 0.0]);
    }}}}
    let mut scored: Vec<(f64, Vec<f64>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds.chunks(8).map(|ch| { let p = &p; sc.spawn(move || ch.iter().map(|x| (p.cost(x), x.clone())).collect::<Vec<_>>()) }).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("grid best {:.0} {:?} ({:.0?})", scored[0].0, scored[0].1, t.elapsed());
    let mut best: Vec<(Vec<f64>, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = scored.iter().take(6).map(|(_, x)| { let p = &p; let x = x.clone(); sc.spawn(move || nm(p, x)) }).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    best.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (x, c) in &best { println!("nm {c:.0} {x:.3?}"); }
    println!("pre-fit done {:.0?}", t.elapsed());
    let mut c = place(&base, &best[0].0);
    let mut b = c.board; b.highpass.value = c.comparison_highpass;
    let snr: f64 = refs.iter().map(|r| { let m = simulate(&c.params, &b, &r.stimulus).output; let k = r.stimulus.segments()[0].len; snr_db(&r.output[k..], &m[k..]).db }).sum::<f64>() / refs.len() as f64;
    println!("seeded distortion snr {snr:.3}");
    if std::env::var("TAIL93").is_ok() {
        let loss = stage::fit_stage(Stage::Distortion, &mut c, &refs, &AtomicBool::new(false)).unwrap_or(f64::NAN);
        let Filter::Die(d) = &c.params.filter else { panic!() };
        println!("distortion {loss:.3} amp {:?} vol {:?} ext {} volts {:?} ({:.0?})", d.amp.value, d.vol_amp.value, d.ext_in.value, c.params.voice_volts.value, t.elapsed());
    }
}
