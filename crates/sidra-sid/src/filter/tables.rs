//! Builds the filter's tables from `crate::math` (construction only).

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
/// The EKV current scale that gives a snake pinching off `pinch` volts above its source a
/// small-signal resistance of `kohm` kΩ: the conductance `is·F'(u)/ut` at `u = pinch/ut`.
fn snake_is(kohm: f64, ut: f64, pinch: f64) -> f64 {
    let e = math::exp(pinch / ut / 2.0);
    let slope = math::ln(1.0 + e) * e / (1.0 + e);
    ut / (kohm * 1e3) / slope
}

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

/// An amp's transfer and slope tables.
fn amp_tables(a: &registry::Amp) -> Amp {
    let (lo, hi) = AMP_RANGE;
    let a = *a;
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
    let a = p.mixer.value[registry::MIXER_REFERENCE];
    let (lo, hi) = AMP_RANGE;
    // vx − A(vx) rises monotonically: invert the filter amp's by bisection on a uniform grid of
    // its values.
    let out = amp(&p.filter_amp.value);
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
    Die {
        mixer: p.mixer.value.map(|a| amp_tables(&a)),
        vol_amp: amp_tables(&p.vol_amp.value),
        filter_amp: amp_tables(&p.filter_amp.value),
        integrator,
        ekv,
        vfc,
        vcr_vt: v.vt,
        vcr_n: v.n,
        vcr_ut: v.ut,
        vcr_theta: v.theta,
        vcr_is: 2.0 * v.n * v.kp * v.ut * v.ut,
        snake_vp: p.filter_amp.value.centre + p.snake_pinch.value,
        snake_is: (
            snake_is(p.resistors.value.bp_snake, v.ut, p.snake_pinch.value),
            snake_is(p.resistors.value.lp_snake, v.ut, p.snake_pinch.value),
        ),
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
