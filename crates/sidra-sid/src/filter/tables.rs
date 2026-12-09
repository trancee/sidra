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

pub(super) fn sample(lo: f64, hi: f64, points: usize, f: impl Fn(f64) -> f64) -> Table {
    let step = (hi - lo) / (points - 1) as f64;
    Table {
        lo,
        scale: 1.0 / step,
        y: (0..points).map(|i| f(lo + step * i as f64)).collect(),
    }
}

/// PROTOTYPE (issue 93): the knot segment holding `v` and its position within it.
fn segment(v: f64) -> (usize, f64) {
    let step = AMP_RANGE.1 / (registry::AMP_KNOTS - 1) as f64;
    let i = ((v / step).max(0.0) as usize).min(registry::AMP_KNOTS - 2);
    (i, (v - step * i as f64) / step)
}

fn amp(p: &registry::Amp) -> impl Fn(f64) -> f64 {
    let p = *p;
    move |v| match p.knots {
        Some(k) => {
            let (i, t) = segment(v);
            k[i] + (k[i + 1] - k[i]) * t
        }
        None => {
            p.centre - p.swing * math::tanh(p.gain * (v - p.centre) / p.swing)
                - p.tail * (v - p.centre)
        }
    }
}

/// The amp's rest point, where its output equals its input, and its slope's magnitude there.
fn rest(p: &registry::Amp) -> (f64, f64) {
    let Some(k) = p.knots else {
        return (p.centre, p.gain + p.tail);
    };
    let out = amp(p);
    let (mut l, mut r) = AMP_RANGE;
    for _ in 0..60 {
        let m = (l + r) / 2.0;
        if m - out(m) < 0.0 { l = m } else { r = m }
    }
    let c = (l + r) / 2.0;
    let (i, _) = segment(c);
    let step = AMP_RANGE.1 / (registry::AMP_KNOTS - 1) as f64;
    (c, (k[i] - k[i + 1]) / step)
}

/// An amp's transfer and slope tables.
fn amp_tables(a: &registry::Amp) -> Amp {
    let (lo, hi) = AMP_RANGE;
    let a = *a;
    let slope = move |v: f64| match a.knots {
        Some(k) => {
            let (i, _) = segment(v);
            (k[i + 1] - k[i]) / (hi / (registry::AMP_KNOTS - 1) as f64)
        }
        None => {
            let t = math::tanh(a.gain * (v - a.centre) / a.swing);
            -a.gain * (1.0 - t * t) - a.tail
        }
    };
    let (centre, gain) = rest(&a);
    Amp {
        out: sample(lo, hi, AMP_POINTS, amp(&a)),
        slope: sample(lo, hi, AMP_POINTS, slope),
        centre,
        gain,
    }
}

pub(super) fn die(p: &DieFilter) -> Die {
    let a = p.amp.value;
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
    let vfc = (0..0x800).map(|code| p.fc_volts.value * fc[code]).collect();
    let v = p.vcr.value;
    let rest_node = Node {
        vx: rest(&a).0,
        out: rest(&a).0,
    };
    Die {
        amp: amp_tables(&a),
        vol_amp: amp_tables(&p.vol_amp.value),
        filter_amp: amp_tables(&p.filter_amp.value),
        integrator,
        ekv,
        vfc,
        vcr_vt: v.vt,
        vcr_n: v.n,
        vcr_ut: v.ut,
        vcr_is: 2.0 * v.n * v.kp * v.ut * v.ut,
        cap: p.cap.value,
        dt: super::PAL_DT,
        ext: p.ext_in.value,
        r: p.resistors.value,
        voice: p.voice_resistor.value,
        res_feedback: p.res_feedback.value,
        res: rest_node,
        hp: rest_node,
        bp: Integrator {
            vc: 0.0,
            node: rest_node,
        },
        lp: Integrator {
            vc: 0.0,
            node: rest_node,
        },
        mix: rest_node,
        vol: Node {
            vx: rest(&p.vol_amp.value).0,
            out: rest(&p.vol_amp.value).0,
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
