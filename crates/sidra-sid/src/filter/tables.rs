//! Builds the filter's tables from `crate::math` (construction only).

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::{Amp, Die, Integrator, Linear, Node, Table};
use crate::dac;
use crate::math;
use crate::registry::{self, DieFilter, Svf};

/// Grid points of the amp and integrator tables, over the 0–12 V supply rails.
const AMP_POINTS: usize = 8192;
const AMP_RANGE: (f64, f64) = (0.0, 12.0);
/// The EKV table's normalised-voltage range and point count (0.05 steps): it spans gate overdrives up to ~12.5 V
/// at Ut = 26 mV; the function is 0 to f64 precision below its low end.
const EKV_RANGE: (f64, f64) = (-80.0, 480.0);
const EKV_POINTS: usize = 11_201;

/// The time constant, in seconds, of the resonance amp's running average (a 20 Hz corner):
/// below every cutoff the resonance slope shapes, and settled within 50 ms of a change.
pub(super) const RES_DC_TAU: f64 = 1.0 / (2.0 * core::f64::consts::PI * 20.0);

/// The share of a step a first-order lag of time constant `tau` follows within `dt`.
pub(super) fn follow(tau: f64, dt: f64) -> f64 {
    1.0 - math::exp(-dt / tau)
}

pub(super) fn sample(lo: f64, hi: f64, points: usize, f: impl Fn(f64) -> f64) -> Table {
    let step = (hi - lo) / (points - 1) as f64;
    Table {
        lo,
        scale: 1.0 / step,
        y: (0..points).map(|i| f(lo + step * i as f64)).collect(),
    }
}

fn amp(p: &registry::Amp) -> impl Fn(f64) -> f64 {
    move |v| {
        p.centre - p.swing * math::tanh(p.gain * (v - p.centre) / p.swing) - p.tail * (v - p.centre)
    }
}

/// PROTOTYPE (issue 93, throwaway): a square-law NMOS inverter op-amp, switched on per amp.
pub mod proto {
    use core::sync::atomic::{AtomicU64, Ordering};

    /// Bit 1 the mixer amp, 2 the volume amp, 4 the filter amp.
    pub static ON: AtomicU64 = AtomicU64::new(0);
    /// Driver threshold, load threshold (negative, depletion), driver/load β ratio, λ, stages.
    /// One design per amp: mixer, volume, filter.
    static P: [[AtomicU64; 5]; 3] = [const { [const { AtomicU64::new(0) }; 5] }; 3];

    pub fn set(on: u64, p: [f64; 5]) {
        set_each(on, [p; 3]);
    }

    pub fn set_each(on: u64, p: [[f64; 5]; 3]) {
        for (amp, p) in P.iter().zip(p) {
            for (a, v) in amp.iter().zip(p) {
                a.store(v.to_bits(), Ordering::SeqCst);
            }
        }
        ON.store(on, Ordering::SeqCst);
    }

    pub(crate) fn get(bit: u64) -> (u64, [f64; 5]) {
        if bit == 0 {
            return (0, [0.0; 5]);
        }
        let amp = &P[bit.trailing_zeros() as usize];
        (
            ON.load(Ordering::SeqCst),
            core::array::from_fn(|i| f64::from_bits(amp[i].load(Ordering::SeqCst))),
        )
    }

    /// Per-input-count mixer curves (centre, gain, swing), n = 0..8; on when `MIX_ON` is set.
    pub static MIX_ON: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    static MIX: [[AtomicU64; 3]; 8] = [const { [const { AtomicU64::new(0) }; 3] }; 8];

    pub fn set_mixers(on: bool, curves: [[f64; 3]; 8]) {
        for (slot, c) in MIX.iter().zip(curves) {
            for (a, v) in slot.iter().zip(c) {
                a.store(v.to_bits(), Ordering::SeqCst);
            }
        }
        MIX_ON.store(on, Ordering::SeqCst);
    }

    pub(crate) fn mixers() -> Option<[[f64; 3]; 8]> {
        MIX_ON.load(Ordering::SeqCst).then(|| {
            core::array::from_fn(|n| {
                core::array::from_fn(|i| f64::from_bits(MIX[n][i].load(Ordering::SeqCst)))
            })
        })
    }

    const VDD: f64 = 12.0;

    /// One inverter stage's output: the driver's current meets the depletion load's.
    pub fn stage(vin: f64, p: &[f64; 5]) -> f64 {
        let (vtd, vtl, k, lambda) = (p[0], p[1], p[2], p[3]);
        let od = vin - vtd;
        let driver = |vo: f64| {
            if od <= 0.0 {
                0.0
            } else if vo >= od {
                0.5 * k * od * od * (1.0 + lambda * vo)
            } else {
                k * (od * vo - 0.5 * vo * vo) * (1.0 + lambda * vo)
            }
        };
        let load = |vo: f64| {
            let vds = VDD - vo;
            let pinch = -vtl;
            if vds >= pinch {
                0.5 * pinch * pinch * (1.0 + lambda * vds)
            } else {
                (pinch * vds - 0.5 * vds * vds) * (1.0 + lambda * vds)
            }
        };
        let (mut lo, mut hi) = (0.0, VDD);
        for _ in 0..50 {
            let m = 0.5 * (lo + hi);
            if driver(m) < load(m) { lo = m } else { hi = m }
        }
        0.5 * (lo + hi)
    }

    pub fn cascade(v: f64, p: &[f64; 5]) -> f64 {
        let mut x = v;
        for _ in 0..(p[4] as usize).max(1) {
            x = stage(x, p);
        }
        x
    }
}

/// The amp's transfer curve: the tanh model, or the prototype NMOS inverter biased to `centre`.
fn curve(a: &registry::Amp, bit: u64) -> Box<dyn Fn(f64) -> f64 + '_> {
    let (on, p) = proto::get(bit);
    if on & bit == 0 {
        return Box::new(amp(a));
    }
    // Shift the input so the cascade's fixed point sits at the amp's centre.
    let c = a.centre;
    let (mut lo, mut hi) = (-24.0, 36.0);
    for _ in 0..60 {
        let m = 0.5 * (lo + hi);
        if proto::cascade(m, &p) > c { lo = m } else { hi = m }
    }
    let shift = 0.5 * (lo + hi) - c;
    Box::new(move |v| proto::cascade(v + shift, &p))
}

/// An amp's transfer and slope tables.
fn amp_tables(a: &registry::Amp, bit: u64) -> Amp {
    let (lo, hi) = AMP_RANGE;
    let a = *a;
    if proto::get(bit).0 & bit != 0 {
        let out = sample(lo, hi, AMP_POINTS, curve(&a, bit));
        let step = (hi - lo) / (AMP_POINTS - 1) as f64;
        let slope_y: Vec<f64> = (0..AMP_POINTS)
            .map(|i| {
                let (i0, i1) = (i.saturating_sub(1), (i + 1).min(AMP_POINTS - 1));
                (out.y[i1] - out.y[i0]) / (step * (i1 - i0) as f64)
            })
            .collect();
        let centre_slope = {
            let i = ((a.centre - lo) / step) as usize;
            slope_y[i.min(AMP_POINTS - 1)]
        };
        return Amp {
            slope: Table {
                lo,
                scale: 1.0 / step,
                y: slope_y,
            },
            out,
            centre: a.centre,
            gain: -centre_slope,
        };
    }
    let slope = move |v: f64| {
        let t = math::tanh(a.gain * (v - a.centre) / a.swing);
        -a.gain * (1.0 - t * t) - a.tail
    };
    Amp {
        out: sample(lo, hi, AMP_POINTS, amp(&a)),
        slope: sample(lo, hi, AMP_POINTS, slope),
        centre: a.centre,
        gain: a.gain + a.tail,
    }
}

pub(super) fn die(p: &DieFilter) -> Die {
    let a = p.amp.value;
    let (lo, hi) = AMP_RANGE;
    // vx − A(vx) rises monotonically: invert the filter amp's by bisection on a uniform grid of
    // its values.
    let out = curve(&p.filter_amp.value, 4);
    let h = |v: f64| v - out(v);
    let integrator = sample(h(lo), h(hi), AMP_POINTS, |u| {
        let (mut l, mut r) = (lo, hi);
        for _ in 0..60 {
            let m = (l + r) / 2.0;
            if h(m) < u { l = m } else { r = m }
        }
        (l + r) / 2.0
    });
    let ekv = sample(EKV_RANGE.0, EKV_RANGE.1, EKV_POINTS, |u| {
        let l = math::ln(1.0 + math::exp(u / 2.0));
        l * l
    });
    let ladder: Vec<f64> = dac::table(&p.fc_dac.value, 12);
    // FC selects within the upper half of the 12-bit ladder (bit 11 set).
    let fc = &ladder[0x800..];
    let vfc = (0..0x800)
        .map(|code| (p.fc_volts.value * fc[code]).min(p.fc_ceiling.value))
        .collect();
    let v = p.vcr.value;
    let rest = Node {
        vx: a.centre,
        out: a.centre,
    };
    let mixers = proto::mixers().map_or_else(Vec::new, |curves| {
        curves
            .iter()
            .map(|&[centre, gain, swing]| {
                amp_tables(&registry::Amp { centre, gain, swing, ..a }, 0)
            })
            .collect()
    });
    Die {
        mixers,
        amp: amp_tables(&a, 1),
        vol_amp: amp_tables(&p.vol_amp.value, 2),
        filter_amp: amp_tables(&p.filter_amp.value, 4),
        integrator,
        ekv,
        vfc,
        vcr_vt: v.vt,
        vcr_n: v.n,
        vcr_ut: v.ut,
        vcr_theta: v.theta,
        vcr_is: 2.0 * v.n * v.kp * v.ut * v.ut,
        cap: p.cap.value,
        dt: super::PAL_DT,
        opamp_tau: p.opamp_tau.value,
        follow: follow(p.opamp_tau.value, super::PAL_DT),
        res_slope: p.res_slope.value / 2047.0,
        res_dc: a.centre,
        settle: follow(RES_DC_TAU, super::PAL_DT),
        ext: p.ext_in.value,
        r: p.resistors.value,
        voice: p.voice_resistor.value,
        res_feedback: p.res_feedback.value,
        res: rest,
        hp: rest,
        bp: Integrator {
            vc: 0.0,
            node: rest,
        },
        lp: Integrator {
            vc: 0.0,
            node: rest,
        },
        mix: rest,
        vol: Node {
            vx: p.vol_amp.value.centre,
            out: p.vol_amp.value.centre,
        },
    }
}

pub(super) fn linear(p: &Svf) -> Linear {
    let (f0, f1) = p.cutoff;
    let (q0, q1) = p.q;
    Linear {
        w: (0..0x800)
            .map(|fc| {
                2.0 * core::f64::consts::PI
                    * (f0 + (f1 - f0) * f64::from(fc) / 2047.0)
                    * super::PAL_DT
            })
            .collect(),
        damping: core::array::from_fn(|res| 1.0 / (q0 + (q1 - q0) * res as f64 / 15.0)),
        dt: super::PAL_DT,
        centre: p.centre,
        hp: 0.0,
        bp: 0.0,
        lp: 0.0,
    }
}
