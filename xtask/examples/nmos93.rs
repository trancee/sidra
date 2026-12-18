//! PROTOTYPE (issue 93, throwaway): fits a shared square-law NMOS inverter op-amp design
//! (driver Vt, depletion load Vt, β ratio, λ; `STAGES` cascaded) plus each amp's centre, the
//! voices' zero level (EXT IN tied to it) and the mode resistor, by Levenberg–Marquardt jointly
//! over the Dac, Dc and Distortion references.
//!
//! `nmos93 curve` prints the stage curve; `nmos93 fit [iters]` fits from `SEED` (comma list) or
//! the defaults. Env: `ON` amp mask (1 mixer, 2 volume, 4 filter; default 3), `STAGES` (1).
use sidra_sid::registry::{self, Params};
use sidra_sid::{BoardKind, Model, proto_nmos};
use std::sync::atomic::{AtomicUsize, Ordering};
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, capture, harness, loss::snr_db, simulate, stage};

fn env(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .map_or(default, |v| v.parse().unwrap())
}

fn refs() -> Vec<stage::Reference> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let h = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut v = Vec::new();
    for g in [Group::Dac, Group::Dc, Group::Distortion] {
        for clock in [PAL, NTSC] {
            for s in xtask::fit::stimuli(Model::Mos6581, clock) {
                if s.group != g {
                    continue;
                }
                let c = capture(&h, &s, &cache).unwrap();
                v.push(stage::Reference {
                    output: c.output.iter().map(|&x| f64::from(x)).collect(),
                    osc3: c.osc3,
                    stimulus: s,
                });
            }
        }
    }
    v
}

const NAMES: [&str; 8] = [
    "vtd", "vtl", "ln_k", "lambda", "mix_c", "vol_c", "zero", "mode",
];

fn design(x: &[f64]) -> [f64; 5] {
    [
        x[0].clamp(0.1, 5.0),
        x[1].clamp(-10.0, -0.1),
        x[2].clamp(-3.0, 8.0).exp(),
        x[3].clamp(0.0, 0.5),
        env("STAGES", 1.0),
    ]
}

/// With `PER`, the volume and filter amps' own (vtl, ln_k, λ) at x[8..14]; the mixer's at x[1..4].
fn designs(x: &[f64]) -> [[f64; 5]; 3] {
    let mixer = design(x);
    if x.len() < 14 {
        return [mixer; 3];
    }
    let own = |o: usize| design(&[x[0], x[o], x[o + 1], x[o + 2]]);
    [mixer, own(8), own(11)]
}

fn place(base: &Params, x: &[f64]) -> Params {
    let mut p = *base;
    let registry::Filter::Die(d) = &mut p.filter else {
        panic!()
    };
    d.amp.value.centre = x[4].clamp(0.5, 11.5);
    d.vol_amp.value.centre = x[5].clamp(0.5, 11.5);
    p.voice_volts.value.zero = x[6];
    d.ext_in.value = x[6].clamp(0.0, 12.0);
    d.resistors.value.mode = x[7].max(1.0);
    p
}

/// The fit's `centred`: the filter amp shares the mixer amp's centre.
fn centred(mut p: Params) -> Params {
    if let registry::Filter::Die(d) = &mut p.filter {
        d.filter_amp.value.centre = d.amp.value.centre;
    }
    p
}

struct Ctx {
    refs: Vec<stage::Reference>,
    base: Params,
    board: registry::Board,
    dec: usize,
}

impl Ctx {
    fn residual(&self, p: &Params, i: usize) -> Vec<f64> {
        let r = &self.refs[i];
        let m = simulate(p, &self.board, &r.stimulus).output;
        let k = r.stimulus.segments()[0].len;
        let rr: Vec<f64> = r.output[k..].iter().step_by(self.dec).copied().collect();
        let mm: Vec<f64> = m[k..].iter().step_by(self.dec).copied().collect();
        let n = rr.len() as f64;
        let (mr, mm_) = (rr.iter().sum::<f64>() / n, mm.iter().sum::<f64>() / n);
        let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
        for (a, b) in rr.iter().zip(&mm) {
            sxy += (a - mr) * (b - mm_);
            sxx += (b - mm_).powi(2);
            syy += (a - mr).powi(2);
        }
        let g = if sxx > 0.0 { sxy / sxx } else { 0.0 };
        let norm = syy.sqrt();
        rr.iter()
            .zip(&mm)
            .map(|(a, b)| ((a - mr) - g * (b - mm_)) / norm)
            .collect()
    }

    /// Residuals of one parameter set over all references, across the cores. The prototype's
    /// design switch is global, so sets run one at a time.
    fn residuals(&self, on: u64, x: &[f64]) -> Vec<f64> {
        proto_nmos::set_each(on, designs(x));
        let p = centred(place(&self.base, x));
        let next = AtomicUsize::new(0);
        let out: Vec<std::sync::Mutex<Vec<f64>>> =
            self.refs.iter().map(|_| Default::default()).collect();
        std::thread::scope(|sc| {
            for _ in 0..std::thread::available_parallelism().map_or(8, |n| n.get()) {
                sc.spawn(|| {
                    loop {
                        let j = next.fetch_add(1, Ordering::Relaxed);
                        if j >= self.refs.len() {
                            break;
                        }
                        *out[j].lock().unwrap() = self.residual(&p, j);
                    }
                });
            }
        });
        out.into_iter()
            .flat_map(|m| m.into_inner().unwrap())
            .collect()
    }

    fn report(&self, on: u64, x: &[f64]) -> String {
        proto_nmos::set_each(on, designs(x));
        let p = centred(if on == 0 && std::env::var("RAW").is_ok() { self.base } else { place(&self.base, x) });
        let mut per = [(0.0, 0.0); 3];
        for r in &self.refs {
            let m = simulate(&p, &self.board, &r.stimulus).output;
            let k = r.stimulus.segments()[0].len;
            let g = match r.stimulus.group {
                Group::Dac => 0,
                Group::Dc => 1,
                _ => 2,
            };
            per[g].0 += snr_db(&r.output[k..], &m[k..]).db;
            per[g].1 += 1.0;
        }
        format!(
            "dac {:.2} dc {:.2} distortion {:.2}",
            per[0].0 / per[0].1,
            per[1].0 / per[1].1,
            per[2].0 / per[2].1
        )
    }
}

fn cost(r: &[f64]) -> f64 {
    r.iter().map(|x| x * x).sum()
}

fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .unwrap();
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for c in (0..n).rev() {
        x[c] = (b[c] - (c + 1..n).map(|k| a[c][k] * x[k]).sum::<f64>()) / a[c][c];
    }
    x
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map_or("fit", String::as_str);
    let iters: usize = args.get(2).map_or(20, |s| s.parse().unwrap());
    let on = env("ON", 3.0) as u64;
    let base = *Params::of(Model::Mos6581);
    let registry::Filter::Die(d) = &base.filter else {
        panic!()
    };
    let mut x = vec![
        1.0,
        -3.0,
        9f64.ln(),
        0.02,
        d.amp.value.centre,
        d.vol_amp.value.centre,
        base.voice_volts.value.zero,
        d.resistors.value.mode,
    ];
    if let Ok(seed) = std::env::var("SEED") {
        x = seed.split(',').map(|v| v.trim().parse().unwrap()).collect();
    }
    if std::env::var("PER").is_ok() && x.len() < 14 {
        let own = [x[1], x[2], x[3]];
        x.extend(own);
        x.extend(own);
    }
    if mode == "curve" {
        let p = design(&x);
        for i in 0..=24 {
            let v = 0.5 * f64::from(i);
            println!(
                "{v:5.2} {:7.3} {:7.3}",
                proto_nmos::stage(v, &p),
                proto_nmos::cascade(v, &p)
            );
        }
        return;
    }
    let mut board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.230_474_401_197_270_1;
    let refs = refs();
    let len: usize = refs.iter().map(|r| r.output.len()).sum();
    let dec = (len / 300_000).max(1);
    let ctx = Ctx {
        refs,
        base,
        board,
        dec,
    };
    println!(
        "refs {} decimation {dec} on {on} stages {}",
        ctx.refs.len(),
        env("STAGES", 1.0)
    );
    if mode == "seg" {
        // Error-energy share per segment of each Distortion reference, with one global level
        // match per reference (as the loss), so level errors show.
        proto_nmos::set_each(on, designs(&x));
        let p = centred(if std::env::var("RAW").is_ok() { ctx.base } else { place(&ctx.base, &x) });
        for r in ctx.refs.iter().filter(|r| r.stimulus.group == Group::Distortion) {
            let m = simulate(&p, &ctx.board, &r.stimulus).output;
            let segs = r.stimulus.segments();
            let k = segs[0].len;
            let (a, b) = (&r.output[k..], &m[k..]);
            let n = a.len() as f64;
            let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
            let sxy: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
            let sxx: f64 = b.iter().map(|y| (y - mb).powi(2)).sum();
            let g = sxy / sxx;
            let err = |i: usize| ((r.output[i] - ma) - g * (m[i] - mb)).powi(2);
            let sig = |i: usize| (r.output[i] - ma).powi(2);
            let total: f64 = (k..m.len()).map(err).sum();
            println!("ref {} samples, total snr {:.2}", m.len(), snr_db(a, b).db);
            let split = segs[25].start;
            let ext = segs.iter().position(|s| s.regs[0x17] & 0x08 != 0).map_or(m.len(), |j| segs[j].start);
            println!(
                "saw part snr {:.2} | dc_structure before EXT-filtered {:.2} | EXT-filtered tail {:.2}",
                snr_db(&r.output[k..split], &m[k..split]).db,
                snr_db(&r.output[split..ext], &m[split..ext]).db,
                snr_db(&r.output[ext..], &m[ext..]).db
            );
            for (j, s) in segs.iter().enumerate().skip(1) {
                let e: f64 = s.range().map(err).sum();
                let sg: f64 = s.range().map(sig).sum();
                let len = s.len as f64;
                let tail = s.start + s.len * 3 / 4..s.start + s.len;
                let q = (s.len / 4) as f64;
                let mean_ref = tail.clone().map(|i| r.output[i] - ma).sum::<f64>() / q;
                let mean_model = tail.map(|i| g * (m[i] - mb)).sum::<f64>() / q;
                let _ = len;
                if j >= 61 {
                    println!("      last-quarter mean oracle {mean_ref:9.1} model {mean_model:9.1}");
                }
                println!(
                    "{j:3} filt {:02X} mode {:02X} v1 {:02X} v2 {:02X} v3 {:02X} share {:5.1}% seg_snr {:6.2}",
                    s.regs[0x17], s.regs[0x18], s.regs[4], s.regs[11], s.regs[18],
                    100.0 * e / total, 10.0 * (sg / e).log10()
                );
            }
        }
        return;
    }
    if mode == "base" {
        println!("shipped (tanh): {}", ctx.report(0, &x));
        return;
    }
    println!("shipped (tanh): {}", ctx.report(0, &x));
    println!("start: {}  x {x:?}", ctx.report(on, &x));
    let mut r = ctx.residuals(on, &x);
    let mut c = cost(&r);
    let mut lambda = 1e-2;
    for it in 0..iters {
        let n = x.len();
        let jac: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                let h = 1e-4 * x[i].abs().max(1e-2);
                let mut xp = x.clone();
                xp[i] += h;
                let rp = ctx.residuals(on, &xp);
                rp.iter().zip(&r).map(|(a, b)| (a - b) / h).collect()
            })
            .collect();
        let jtj: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                (0..n)
                    .map(|k| jac[i].iter().zip(&jac[k]).map(|(a, b)| a * b).sum())
                    .collect()
            })
            .collect();
        let jtr: Vec<f64> = (0..n)
            .map(|i| -jac[i].iter().zip(&r).map(|(a, b)| a * b).sum::<f64>())
            .collect();
        let mut improved = false;
        for _ in 0..8 {
            let mut a = jtj.clone();
            for i in 0..n {
                a[i][i] += lambda * jtj[i][i].max(1e-12);
            }
            let dx = solve(a, jtr.clone());
            let xn: Vec<f64> = x.iter().zip(&dx).map(|(a, b)| a + b).collect();
            let rn = ctx.residuals(on, &xn);
            let cn = cost(&rn);
            if cn < c {
                (x, r, c) = (xn, rn, cn);
                lambda = (lambda / 3.0).max(1e-7);
                improved = true;
                break;
            }
            lambda *= 4.0;
        }
        let named: Vec<String> = NAMES
            .iter()
            .chain(["vol_vtl", "vol_ln_k", "vol_lambda", "flt_vtl", "flt_ln_k", "flt_lambda"].iter())
            .zip(&x)
            .map(|(n, v)| format!("{n} {v:.4}"))
            .collect();
        println!("iter {it} cost {c:.5} lambda {lambda:.1e} | {}", named.join(", "));
        if !improved {
            break;
        }
    }
    println!("end: {}", ctx.report(on, &x));
    println!(
        "SEED={}",
        x.iter()
            .map(|v| format!("{v}"))
            .collect::<Vec<_>>()
            .join(",")
    );
}
