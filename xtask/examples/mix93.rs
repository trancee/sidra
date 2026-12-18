//! PROTOTYPE (issue 93, throwaway): a mixer amp curve per connected-input count, EXT IN tied
//! to the voices' zero level. Levenberg–Marquardt over each used count's centre, gain and swing,
//! the volume amp, the zero level and the mode resistor, jointly on Dac, Dc and Distortion.
//! `mix93 fit [iters]`; `SEED` resumes from a printed vector.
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


/// The mixer's connected inputs in a segment: direct voices and EXT, and the selected modes.
fn count(regs: &[u8; 0x19]) -> usize {
    let (filt, mode) = (regs[0x17], regs[0x18]);
    let direct = (0..4)
        .filter(|&i| filt >> i & 1 == 0 && !(i == 2 && mode & 0x80 != 0))
        .count();
    direct + (4..7).filter(|&b| mode >> b & 1 != 0).count()
}

/// x: per used count (centre, gain, swing), then vol (centre, gain, swing), zero, mode.
fn place(base: &Params, used: &[usize], x: &[f64]) -> Params {
    let mut p = *base;
    let registry::Filter::Die(d) = &mut p.filter else { panic!() };
    let a = d.amp.value;
    let mut curves = [[a.centre, a.gain, a.swing]; 8];
    for (j, &n) in used.iter().enumerate() {
        let c = x[3 * j].clamp(0.5, 11.5);
        let rail = c.min(12.0 - c);
        curves[n] = [c, x[3 * j + 1].max(1e-3), x[3 * j + 2].clamp(1e-3, rail)];
    }
    proto_nmos::set_mixers(true, curves);
    let o = 3 * used.len();
    let c = x[o].clamp(0.5, 11.5);
    d.vol_amp.value.centre = c;
    d.vol_amp.value.gain = x[o + 1].max(1e-3);
    d.vol_amp.value.swing = x[o + 2].clamp(1e-3, c.min(12.0 - c));
    p.voice_volts.value.zero = x[o + 3];
    d.ext_in.value = x[o + 3].clamp(0.0, 12.0);
    d.resistors.value.mode = x[o + 4].max(1.0);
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
    used: Vec<usize>,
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

    fn residuals(&self, x: &[f64]) -> Vec<f64> {
        let p = centred(place(&self.base, &self.used, x));
        let next = AtomicUsize::new(0);
        let out: Vec<std::sync::Mutex<Vec<f64>>> =
            self.refs.iter().map(|_| Default::default()).collect();
        std::thread::scope(|sc| {
            for _ in 0..std::thread::available_parallelism().map_or(8, |n| n.get()) {
                sc.spawn(|| loop {
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= self.refs.len() {
                        break;
                    }
                    *out[j].lock().unwrap() = self.residual(&p, j);
                });
            }
        });
        out.into_iter().flat_map(|m| m.into_inner().unwrap()).collect()
    }

    fn report(&self, x: &[f64]) -> String {
        let p = centred(place(&self.base, &self.used, x));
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
    let iters: usize = args.get(2).map_or(20, |s| s.parse().unwrap());
    let base = *Params::of(Model::Mos6581);
    let registry::Filter::Die(d) = &base.filter else { panic!() };
    let mut board = *registry::Board::of(BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 1.230_474_401_197_270_1;
    let refs = refs();
    let mut used: Vec<usize> = refs
        .iter()
        .flat_map(|r| r.stimulus.segments().into_iter().skip(1).map(|s| count(&s.regs)))
        .collect();
    used.sort_unstable();
    used.dedup();
    let a = d.amp.value;
    let v = d.vol_amp.value;
    let mut x: Vec<f64> = used.iter().flat_map(|_| [a.centre, a.gain, a.swing]).collect();
    x.extend([v.centre, v.gain, v.swing, base.voice_volts.value.zero, d.resistors.value.mode]);
    if let Ok(seed) = std::env::var("SEED") {
        x = seed.split(',').map(|v| v.trim().parse().unwrap()).collect();
    }
    let len: usize = refs.iter().map(|r| r.output.len()).sum();
    let dec = (len / 300_000).max(1);
    let ctx = Ctx { refs, base, used, board, dec };
    println!("used counts {:?}, {} parameters", ctx.used, x.len());
    println!("start (tie, shared curve): {}", ctx.report(&x));
    let mut r = ctx.residuals(&x);
    let mut c = cost(&r);
    let mut lambda = 1e-2;
    for it in 0..iters {
        let n = x.len();
        let jac: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                let h = 1e-4 * x[i].abs().max(1e-2);
                let mut xp = x.clone();
                xp[i] += h;
                let rp = ctx.residuals(&xp);
                rp.iter().zip(&r).map(|(a, b)| (a - b) / h).collect()
            })
            .collect();
        let jtj: Vec<Vec<f64>> = (0..n)
            .map(|i| (0..n).map(|k| jac[i].iter().zip(&jac[k]).map(|(a, b)| a * b).sum()).collect())
            .collect();
        let jtr: Vec<f64> = (0..n)
            .map(|i| -jac[i].iter().zip(&r).map(|(a, b)| a * b).sum::<f64>())
            .collect();
        let mut improved = false;
        for _ in 0..8 {
            let mut m = jtj.clone();
            for i in 0..n {
                m[i][i] += lambda * jtj[i][i].max(1e-12);
            }
            let dx = solve(m, jtr.clone());
            let xn: Vec<f64> = x.iter().zip(&dx).map(|(a, b)| a + b).collect();
            let rn = ctx.residuals(&xn);
            let cn = cost(&rn);
            if cn < c {
                (x, r, c) = (xn, rn, cn);
                lambda = (lambda / 3.0).max(1e-7);
                improved = true;
                break;
            }
            lambda *= 4.0;
        }
        println!("iter {it} cost {c:.5} lambda {lambda:.1e}");
        if !improved {
            break;
        }
    }
    println!("end: {}", ctx.report(&x));
    println!("SEED={}", x.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(","));
}
