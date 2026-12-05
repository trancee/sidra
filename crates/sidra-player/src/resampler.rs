//! The two-stage resampler from the φ2 cycle rate to an output rate (spec §3.13).
//!
//! Stage 1 is a fixed FIR low-pass that keeps every eighth cycle; stage 2 a polyphase
//! low-pass evaluated at each output instant, its phase table linearly interpolated. Both are
//! Kaiser-windowed sincs designed for 96 dB rejection and a passband flat to 20 kHz (or to
//! 2 kHz below the output Nyquist, if lower). Stage 2's stopband starts at the output rate
//! minus the passband edge, so whatever aliases lands above the passband.
//!
//! Output sample k stands for the instant (k + 1)/rate, delayed by the filters' group delay
//! (1 + (N₁ − 1)/2 + 4·N₂ cycles for N₁ stage-1 and N₂ stage-2 taps); it comes out as soon
//! as that instant has been clocked, so after N cycles exactly ⌊N · rate / clock⌋ samples
//! exist. All arithmetic is IEEE f64 in a fixed order, so every target agrees bit for bit
//! (ADR 0002).

use alloc::vec;
use alloc::vec::Vec;
use sidra_sid::math;

const DECIMATION: u64 = 8;
const STOPBAND_DB: f64 = 96.0;
const PASSBAND_HZ: f64 = 20_000.0;
/// Stage 2's phases per stage-1 sample; coefficients between them are interpolated.
const PHASES: usize = 256;

/// Resamples one channel of per-cycle chip output to an output rate.
#[derive(Clone)]
pub struct Resampler {
    clock: u64,
    rate: u64,
    /// Cycles clocked so far.
    cycles: u64,
    /// Output time since the last emitted sample, in units of 1/rate cycles.
    acc: u64,
    stage1: Vec<f64>,
    /// The last stage1.len() inputs, each stored twice so a window is one slice.
    inputs: Vec<f64>,
    input_at: usize,
    /// `PHASES + 1` rows of `taps` coefficients.
    stage2: Vec<f64>,
    taps: usize,
    /// The last taps + 1 stage-1 samples, each stored twice.
    decimated: Vec<f64>,
    decimated_at: usize,
}

impl Resampler {
    /// A resampler from a `clock` Hz φ2 to `rate` Hz; `rate` must be at least 8 kHz and
    /// below `clock / 8`.
    pub fn new(clock: u32, rate: u32) -> Self {
        assert!(
            (8_000..clock / DECIMATION as u32).contains(&rate),
            "output rate {rate} Hz out of range for a {clock} Hz clock"
        );
        let clock_hz = f64::from(clock);
        let mid = clock_hz / DECIMATION as f64;
        let rate_hz = f64::from(rate);

        // Stage 1 keeps the passband clean of everything that folds onto it at `mid`.
        let n1 = taps(PASSBAND_HZ, mid - PASSBAND_HZ, clock_hz);
        let cutoff = mid / 2.0 / clock_hz;
        let half = (n1 - 1) as f64 / 2.0;
        let stage1 = normalised((0..n1).map(|n| lowpass(n as f64 - half, cutoff, half)));

        let pass = PASSBAND_HZ.min(rate_hz / 2.0 - 2_000.0);
        let stop = rate_hz.min(mid) - pass;
        let n2 = taps(pass, stop, mid);
        let cutoff = (pass + stop) / 2.0 / mid;
        let half = n2 as f64 / 2.0;
        let mut stage2 = Vec::with_capacity((PHASES + 1) * n2);
        for p in 0..=PHASES {
            let mu = p as f64 / PHASES as f64;
            stage2.extend(normalised(
                (0..n2).map(|m| lowpass(m as f64 + mu - half, cutoff, half)),
            ));
        }

        Self {
            clock: u64::from(clock),
            rate: u64::from(rate),
            cycles: 0,
            acc: 0,
            inputs: vec![0.0; 2 * n1],
            input_at: 0,
            stage1,
            stage2,
            taps: n2,
            decimated: vec![0.0; 2 * (n2 + 1)],
            decimated_at: 0,
        }
    }

    /// Feeds one sample per cycle; appends every output sample that is now complete.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        for &x in input {
            self.clock_one(f64::from(x));
            self.acc += self.rate;
            if self.acc >= self.clock {
                self.acc -= self.clock;
                out.push(self.output() as f32);
            }
        }
    }

    fn clock_one(&mut self, x: f64) {
        let n1 = self.stage1.len();
        self.input_at = if self.input_at == 0 {
            n1
        } else {
            self.input_at
        } - 1;
        self.inputs[self.input_at] = x;
        self.inputs[self.input_at + n1] = x;
        self.cycles += 1;
        if self.cycles.is_multiple_of(DECIMATION) {
            let window = &self.inputs[self.input_at..self.input_at + n1];
            let y = dot(&self.stage1, window);
            let len = self.taps + 1;
            self.decimated_at = if self.decimated_at == 0 {
                len
            } else {
                self.decimated_at
            } - 1;
            self.decimated[self.decimated_at] = y;
            self.decimated[self.decimated_at + len] = y;
        }
    }

    /// The output at the instant `acc / rate` cycles before now.
    fn output(&self) -> f64 {
        // In stage-1 samples, the instant lies `back` whole samples plus `frac / span` behind
        // the newest one's successor.
        let span = DECIMATION * self.rate;
        let ahead = (self.cycles % DECIMATION) * self.rate;
        let (back, frac) = if ahead >= self.acc {
            (0, ahead - self.acc)
        } else {
            (1, ahead + span - self.acc)
        };
        let scaled = frac * PHASES as u64;
        let phase = (scaled / span) as usize;
        let w = (scaled % span) as f64 / span as f64;
        let n2 = self.taps;
        let a = &self.stage2[phase * n2..][..n2];
        let b = &self.stage2[(phase + 1) * n2..][..n2];
        let history = &self.decimated[self.decimated_at + back..][..n2];
        let mut sum = 0.0;
        for ((&a, &b), &s) in a.iter().zip(b).zip(history) {
            sum += (a + (b - a) * w) * s;
        }
        sum
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut sum = 0.0;
    for (x, y) in a.iter().zip(b) {
        sum += x * y;
    }
    sum
}

/// Kaiser's tap count for a `pass`–`stop` Hz transition at `rate` Hz.
fn taps(pass: f64, stop: f64, rate: f64) -> usize {
    let width = 2.0 * core::f64::consts::PI * (stop - pass) / rate;
    ((STOPBAND_DB - 7.95) / (2.285 * width)) as usize + 2
}

/// A Kaiser-windowed sinc low-pass with `cutoff` cycles per sample, at `x` samples from its
/// centre, for |x| ≤ `half`.
fn lowpass(x: f64, cutoff: f64, half: f64) -> f64 {
    let u = x / half;
    let beta = 0.1102 * (STOPBAND_DB - 8.7);
    let window = bessel_i0(beta * math::sqrt(1.0 - u * u)) / bessel_i0(beta);
    let arg = core::f64::consts::PI * 2.0 * cutoff * x;
    let sinc = if arg == 0.0 {
        1.0
    } else {
        math::sin(arg) / arg
    };
    sinc * window
}

/// The coefficients scaled to unit DC gain.
fn normalised(coefficients: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut c: Vec<f64> = coefficients.collect();
    let sum: f64 = c.iter().sum();
    for x in &mut c {
        *x /= sum;
    }
    c
}

/// The modified Bessel function I₀, by its power series.
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    let q = x * x / 4.0;
    let mut k = 1.0;
    while term > sum * 1e-17 {
        term *= q / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}
