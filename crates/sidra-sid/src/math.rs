//! Deterministic transcendental functions for table builders (spec §2.4, ADR 0002).
//!
//! Plain IEEE-754 operations only (no platform `libm`, no fused multiply-add), so every
//! target computes bit-identical results. They are built for accuracy, not speed: tables
//! are filled once per chip, never on the per-cycle path.

const LOG2_E: f64 = core::f64::consts::LOG2_E;
// ln 2 = LN2_HI + LN2_LO to ~2^-85: `k * LN2_HI` is exact for |k| < 2^11 (its low 32 bits are
// zero), and LN2_LO carries the next 53 bits.
const LN2_HI: f64 = f64::from_bits(0x3FE6_2E42_FEE0_0000);
const LN2_LO: f64 = f64::from_bits(0x3DEA_39EF_3579_3C76);

/// Rounds to the nearest integer, ties away from zero.
fn round(x: f64) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

/// 2^k for k in the normal exponent range -1022..=1023.
fn pow2(k: i32) -> f64 {
    f64::from_bits(((k + 1023) as u64) << 52)
}

/// e^x.
pub fn exp(x: f64) -> f64 {
    if x > 709.8 {
        return f64::INFINITY;
    }
    if x < -745.2 {
        return 0.0;
    }
    let k = round(x * LOG2_E);
    let r = (x - k as f64 * LN2_HI) - k as f64 * LN2_LO;
    // Taylor series of e^r for |r| <= ln2/2; the r^14 term is below 1e-17.
    let mut sum = 1.0;
    for n in (1..=13).rev() {
        sum = 1.0 + sum * r / n as f64;
    }
    // Scale in two exact halves, so 2^k itself never has to be a normal number.
    sum * pow2(k / 2) * pow2(k - k / 2)
}

/// The natural logarithm of x: −∞ at 0, NaN below 0; subnormal x is not supported.
pub fn ln(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x == f64::INFINITY {
        return x;
    }
    // x = m · 2^e with m in [√½, √2).
    let bits = x.to_bits();
    let mut e = ((bits >> 52) & 0x7FF) as i32 - 1023;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);
    if m > core::f64::consts::SQRT_2 {
        m /= 2.0;
        e += 1;
    }
    // ln m = 2 atanh s with s = (m−1)/(m+1), |s| < 0.172; the s^25 term is below 1e-19.
    let f = m - 1.0;
    let s = f / (2.0 + f);
    let s2 = s * s;
    let mut sum = 0.0;
    for n in (0..=11).rev() {
        sum = 1.0 / (2 * n + 1) as f64 + sum * s2;
    }
    let e = e as f64;
    e * LN2_HI + (2.0 * s * sum + e * LN2_LO)
}

/// e^y − 1, without the cancellation of `exp(y) - 1` for small |y|.
fn exp_m1(y: f64) -> f64 {
    if y.abs() >= 1.0 {
        return exp(y) - 1.0;
    }
    // Taylor series y(1 + y/2(1 + y/3(…))); the y^21 term is below 1e-19.
    let mut sum = 1.0;
    for n in (2..=20).rev() {
        sum = 1.0 + sum * y / n as f64;
    }
    y * sum
}

/// The hyperbolic tangent.
pub fn tanh(x: f64) -> f64 {
    // tanh x = 1 − 2^-54 or closer to 1 beyond |x| = 19.
    if x.abs() > 19.0 {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    let t = exp_m1(2.0 * x);
    t / (t + 2.0)
}

// π/2 = PIO2_1 + PIO2_2 + PIO2_3 to ~2^-150: the first two carry 33 bits each, so
// `k * PIO2_1` and `k * PIO2_2` are exact for |k| < 2^20.
const PIO2_1: f64 = f64::from_bits(0x3FF9_21FB_5440_0000);
const PIO2_2: f64 = f64::from_bits(0x3DD0_B461_1A60_0000);
const PIO2_3: f64 = f64::from_bits(0x3BA3_198A_2E03_7073);

/// The sine of x: NaN for a non-finite x; accurate for |x| < 2^20·π/2.
pub fn sin(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    // x = k·π/2 + r with |r| ≤ π/4.
    let k = round(x * core::f64::consts::FRAC_2_PI);
    let kf = k as f64;
    let r = ((x - kf * PIO2_1) - kf * PIO2_2) - kf * PIO2_3;
    let r2 = r * r;
    // Taylor series to r^19 and r^18; the next terms are below 1e-19 at |r| = π/4.
    let (mut s, mut c) = (1.0, 1.0);
    for n in (1..=9).rev() {
        s = 1.0 - s * r2 / ((2 * n) * (2 * n + 1)) as f64;
        c = 1.0 - c * r2 / ((2 * n - 1) * (2 * n)) as f64;
    }
    match k & 3 {
        0 => r * s,
        1 => c,
        2 => -(r * s),
        _ => -c,
    }
}

/// The square root of x: NaN below 0; subnormal x is not supported.
pub fn sqrt(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 || x == f64::INFINITY {
        return x;
    }
    // Halve the exponent for a start within a factor of √2, then Newton (error squares each step).
    let e = ((x.to_bits() >> 52) & 0x7FF) as i32 - 1023;
    let mut y = pow2(e / 2);
    for _ in 0..7 {
        y = 0.5 * (y + x / y);
    }
    y
}
