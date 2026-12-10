//! PROTOTYPE (issue 93, throwaway): Levenberg–Marquardt fit of measured (knot) mixer and volume
//! amp transfers, plus EXT IN, the voices' zero level and the mode resistor, jointly over the
//! Dac, Dc and Distortion references. `lm93 chain|endpoint [iters]`.
#[path = "seg93r.rs"]
#[allow(dead_code)]
mod seg;
#[path = "eval93r.rs"]
#[allow(dead_code)]
mod eval;
use sidra_sid::{Model, registry::{self, AMP_KNOTS, Params}};
use std::sync::atomic::{AtomicUsize, Ordering};
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, capture, harness, loss::snr_db, simulate, stage, stimuli};

const N: usize = 2 * AMP_KNOTS + 3;

fn refs() -> Vec<stage::Reference> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut v = Vec::new();
    for g in [Group::Dac, Group::Dc, Group::Distortion] {
        for clock in [PAL, NTSC] {
            for s in stimuli(Model::Mos6581, clock) {
                if s.group != g { continue; }
                let c = capture(&h, &s, &cache).unwrap();
                v.push(stage::Reference { output: c.output.iter().map(|&x| f64::from(x)).collect(), osc3: c.osc3, stimulus: s });
            }
        }
    }
    v
}

fn sample(a: &registry::Amp) -> [f64; AMP_KNOTS] {
    let step = 12.0 / (AMP_KNOTS - 1) as f64;
    std::array::from_fn(|i| { let v = step * i as f64; a.centre - a.swing * (a.gain * (v - a.centre) / a.swing).tanh() - a.tail * (v - a.centre) })
}

fn monotone(k: &mut [f64]) {
    for i in 0..k.len() { k[i] = k[i].clamp(0.0, 12.0); if i > 0 && k[i] > k[i - 1] { k[i] = k[i - 1]; } }
}

pub fn place(base: &Params, x: &[f64]) -> Params {
    let mut p = *base;
    let registry::Filter::Die(d) = &mut p.filter else { panic!() };
    let mut m: [f64; AMP_KNOTS] = x[..AMP_KNOTS].try_into().unwrap();
    let mut v: [f64; AMP_KNOTS] = x[AMP_KNOTS..2 * AMP_KNOTS].try_into().unwrap();
    monotone(&mut m); monotone(&mut v);
    d.amp.value.knots = Some(m);
    d.vol_amp.value.knots = Some(v);
    d.ext_in.value = x[2 * AMP_KNOTS].clamp(0.0, 12.0);
    p.voice_volts.value.zero = x[2 * AMP_KNOTS + 1];
    if std::env::var("TIE").is_ok() { d.ext_in.value = p.voice_volts.value.zero; }
    d.resistors.value.mode = x[2 * AMP_KNOTS + 2].max(1.0);
    p
}

struct Ctx { refs: Vec<stage::Reference>, board: registry::Board, dec: usize }

impl Ctx {
    /// One reference's normalised, level-matched, decimated residual.
    fn residual(&self, p: &Params, i: usize) -> Vec<f64> {
        let r = &self.refs[i];
        let m = simulate(p, &self.board, &r.stimulus).output;
        let k = r.stimulus.segments()[0].len;
        let rr: Vec<f64> = r.output[k..].iter().step_by(self.dec).copied().collect();
        let mm: Vec<f64> = m[k..].iter().step_by(self.dec).copied().collect();
        let n = rr.len() as f64;
        let (mr, mm_) = (rr.iter().sum::<f64>() / n, mm.iter().sum::<f64>() / n);
        let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
        for (a, b) in rr.iter().zip(&mm) { sxy += (a - mr) * (b - mm_); sxx += (b - mm_).powi(2); syy += (a - mr).powi(2); }
        let g = if sxx > 0.0 { sxy / sxx } else { 0.0 };
        let norm = syy.sqrt();
        rr.iter().zip(&mm).map(|(a, b)| ((a - mr) - g * (b - mm_)) / norm).collect()
    }

    /// Residuals for many parameter sets, all (set, reference) pairs across the cores.
    fn batch(&self, sets: &[Params]) -> Vec<Vec<Vec<f64>>> {
        let jobs: Vec<(usize, usize)> = (0..sets.len()).flat_map(|s| (0..self.refs.len()).map(move |r| (s, r))).collect();
        let next = AtomicUsize::new(0);
        let out: Vec<std::sync::Mutex<Vec<f64>>> = jobs.iter().map(|_| Default::default()).collect();
        std::thread::scope(|sc| {
            for _ in 0..std::thread::available_parallelism().map_or(8, |n| n.get()) {
                sc.spawn(|| loop {
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= jobs.len() { break; }
                    let (s, r) = jobs[j];
                    *out[j].lock().unwrap() = self.residual(&sets[s], r);
                });
            }
        });
        let mut flat = out.into_iter().map(|m| m.into_inner().unwrap());
        (0..sets.len()).map(|_| (0..self.refs.len()).map(|_| flat.next().unwrap()).collect()).collect()
    }

    fn report(&self, p: &Params) -> String {
        let mut per = [0.0; 3];
        for (i, r) in self.refs.iter().enumerate() {
            let m = simulate(p, &self.board, &r.stimulus).output;
            let k = r.stimulus.segments()[0].len;
            let g = match r.stimulus.group { Group::Dac => 0, Group::Dc => 1, _ => 2 };
            per[g] += snr_db(&r.output[k..], &m[k..]).db / 2.0;
            let _ = i;
        }
        format!("dac {:.2} dc {:.2} distortion {:.2}", per[0], per[1], per[2])
    }
}

fn cost(r: &[Vec<f64>]) -> f64 { r.iter().map(|v| v.iter().map(|x| x * x).sum::<f64>()).sum() }

fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs())).unwrap();
        a.swap(c, p); b.swap(c, p);
        for r in c + 1..n { let f = a[r][c] / a[c][c]; for k in c..n { a[r][k] -= f * a[c][k]; } b[r] -= f * b[c]; }
    }
    let mut x = vec![0.0; n];
    for c in (0..n).rev() { x[c] = (b[c] - (c + 1..n).map(|k| a[c][k] * x[k]).sum::<f64>()) / a[c][c]; }
    x
}

pub fn base(start: &str) -> (Params, registry::Board) {
    if start == "chain" { eval::chain() } else { eval::endpoint() }
}

pub fn load(file: &str) -> Vec<f64> {
    let text = std::fs::read_to_string(file).unwrap();
    text.trim_matches(|c| c == '[' || c == ']' || c == '\n').split(", ").map(|v| v.parse().unwrap()).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start = args.get(1).map_or("endpoint", String::as_str);
    let iters: usize = args.get(2).map_or(25, |s| s.parse().unwrap());
    let (base, board) = if start == "chain" { eval::chain() } else { eval::endpoint() };
    if let Some(file) = args.get(3) {
        let text = std::fs::read_to_string(file).unwrap();
        let x: Vec<f64> = text.trim_matches(|c| c == '[' || c == ']' || c == '\n').split(", ").map(|v| v.parse().unwrap()).collect();
        let p = place(&base, &x);
        let dist: Vec<_> = refs().into_iter().filter(|r| r.stimulus.group == Group::Distortion).collect();
        seg::table(&p, &board, &dist);
        return;
    }
    let refs = refs();
    let len: usize = refs.iter().map(|r| r.output.len()).sum();
    let dec = (len / 300_000).max(1);
    println!("refs {} samples {len} decimation {dec}", refs.len());
    let ctx = Ctx { refs, board, dec };
    let registry::Filter::Die(d) = &base.filter else { panic!() };
    let seed = std::env::var("SEED").ok().map(|f| load(&f));
    let mut x: Vec<f64> = sample(&d.amp.value).into_iter().chain(sample(&d.vol_amp.value)).collect();
    x.extend([d.ext_in.value, base.voice_volts.value.zero, d.resistors.value.mode]);
    if let Some(s) = seed { x = s; }
    assert_eq!(x.len(), N);
    {
        let (mut m, mut v) = (x[..AMP_KNOTS].to_vec(), x[AMP_KNOTS..2 * AMP_KNOTS].to_vec());
        monotone(&mut m); monotone(&mut v);
        x[..AMP_KNOTS].copy_from_slice(&m); x[AMP_KNOTS..2 * AMP_KNOTS].copy_from_slice(&v);
    }
    let tanh_p = base;
    println!("tanh seed: {}", ctx.report(&tanh_p));
    println!("knot seed: {}", ctx.report(&place(&base, &x)));
    let mut lambda = 1e-2;
    let mut r0 = ctx.batch(&[place(&base, &x)]).remove(0);
    let mut c0 = cost(&r0);
    let t = std::time::Instant::now();
    for it in 0..iters {
        let hs: Vec<f64> = (0..N).map(|i| if i == N - 1 { 2.0 } else { 0.02 }).collect();
        let sets: Vec<Params> = (0..N).map(|i| { let mut y = x.clone(); y[i] += hs[i]; place(&base, &y) }).collect();
        let cols = ctx.batch(&sets);
        let flat0: Vec<f64> = r0.iter().flatten().copied().collect();
        let jac: Vec<Vec<f64>> = cols.iter().zip(&hs).map(|(c, h)| c.iter().flatten().zip(&flat0).map(|(a, b)| (a - b) / h).collect()).collect();
        let jtj: Vec<Vec<f64>> = (0..N).map(|i| (0..N).map(|j| jac[i].iter().zip(&jac[j]).map(|(a, b)| a * b).sum()).collect()).collect();
        let jtr: Vec<f64> = (0..N).map(|i| jac[i].iter().zip(&flat0).map(|(a, b)| a * b).sum()).collect();
        let mut accepted = false;
        for _ in 0..8 {
            let mut a = jtj.clone();
            for i in 0..N { a[i][i] += lambda * (jtj[i][i] + 1e-12); }
            let step = solve(a, jtr.iter().map(|v| -v).collect());
            let y: Vec<f64> = x.iter().zip(&step).map(|(a, b)| a + b).collect();
            let r1 = ctx.batch(&[place(&base, &y)]).remove(0);
            let c1 = cost(&r1);
            if c1 < c0 { x = y; r0 = r1; c0 = c1; lambda = (lambda / 3.0).max(1e-7); accepted = true; break; }
            lambda *= 4.0;
        }
        let per: Vec<String> = r0.iter().map(|v| format!("{:.1}", -10.0 * v.iter().map(|x| x * x).sum::<f64>().log10())).collect();
        println!("it {it:2} cost {c0:.5} lambda {lambda:.1e} per-ref dB [{}] {:.0?}{}", per.join(" "), t.elapsed(), if accepted { "" } else { " (no step)" });
        std::fs::write(std::env::var("XOUT").unwrap_or("/tmp/lm93_x.txt".into()), format!("{x:?}")).unwrap();
        if !accepted { break; }
    }
    let p = place(&base, &x);
    println!("final: {}", ctx.report(&p));
    let registry::Filter::Die(d) = &p.filter else { panic!() };
    println!("mix knots {:?}\nvol knots {:?}\next {:.3} zero {:.3} mode {:.1}", d.amp.value.knots.unwrap(), d.vol_amp.value.knots.unwrap(), d.ext_in.value, p.voice_volts.value.zero, d.resistors.value.mode);
}
