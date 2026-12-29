//! The fit stages' losses (spec §3.10): sample L2 as SNR, OSC3 bit errors, and Welch log-PSD
//! error. Levels are solved in closed form, never optimised.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

/// A least-squares level match of a model to a reference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The reference's variance over the residual's power, in dB.
    pub db: f64,
    /// `reference ≈ gain · model + offset`.
    pub gain: f64,
    pub offset: f64,
}

/// The SNR of `reference` against `model` after the best gain and offset.
pub fn snr_db(reference: &[f64], model: &[f64]) -> Level {
    let n = reference.len() as f64;
    let mean_r = reference.iter().sum::<f64>() / n;
    let mean_m = model.iter().sum::<f64>() / n;
    let (mut cov, mut var_m, mut var_r) = (0.0, 0.0, 0.0);
    for (r, m) in reference.iter().zip(model) {
        let (dr, dm) = (r - mean_r, m - mean_m);
        cov += dr * dm;
        var_m += dm * dm;
        var_r += dr * dr;
    }
    let gain = if var_m > 0.0 { cov / var_m } else { 0.0 };
    let offset = mean_r - gain * mean_m;
    let residual: f64 = reference
        .iter()
        .zip(model)
        .map(|(r, m)| (r - gain * m - offset).powi(2))
        .sum();
    Level {
        db: 10.0 * (var_r / residual).log10(),
        gain,
        offset,
    }
}

/// The SNR of `model` against `reference` as is, with no level match.
pub fn raw_snr_db(reference: &[f64], model: &[f64]) -> f64 {
    let n = reference.len() as f64;
    let mean = reference.iter().sum::<f64>() / n;
    let var: f64 = reference.iter().map(|r| (r - mean).powi(2)).sum();
    let residual: f64 = reference
        .iter()
        .zip(model)
        .map(|(r, m)| (r - m).powi(2))
        .sum();
    10.0 * (var / residual).log10()
}

/// The number of differing bits.
pub fn bit_errors(reference: &[u8], model: &[u8]) -> u64 {
    reference
        .iter()
        .zip(model)
        .map(|(r, m)| u64::from((r ^ m).count_ones()))
        .sum()
}

/// The default Welch segment length, in φ2 cycles: ≈481 Hz bins at the ~1 MHz φ2 rate.
pub const COARSE: usize = 2048;
/// The Welch segment length for low cutoffs: ≈120 Hz bins (issue 108).
pub const FINE: usize = 8192;
/// The highest bin compared at `COARSE`: ≈20 kHz at the ~1 MHz φ2 rate; longer segments
/// compare to the same frequency.
const MAX_BIN: usize = 42;
/// The PSD floor, relative to a series' peak, so silence doesn't dominate the log error: −70 dB,
/// above the numeric noise floor reSIDfp's filter path carries near −80 dB (issue 95).
const FLOOR: f64 = 1e-7;

/// One run of reference and model samples under one setting, its share of the loss, and the
/// Welch segment length its spectrum is taken over.
#[derive(Clone, Copy, Debug)]
pub struct Block<'a> {
    pub reference: &'a [f64],
    pub model: &'a [f64],
    pub weight: f64,
    pub segment: usize,
}

impl<'a> Block<'a> {
    /// A unit-weight block over `COARSE` segments.
    pub fn new(reference: &'a [f64], model: &'a [f64]) -> Self {
        Self {
            reference,
            model,
            weight: 1.0,
            segment: COARSE,
        }
    }
}

/// The RMS log-PSD difference in dB between reference and model blocks, their weighted mean.
/// One dB offset, the weighted mean difference per bin, is removed across all blocks.
pub fn log_psd_db(blocks: &[Block]) -> f64 {
    let mut welches: Vec<Welch> = Vec::new();
    let psd: Vec<(Vec<f64>, Vec<f64>)> = blocks
        .iter()
        .map(|b| {
            let fft = match welches.iter().position(|w| w.segment == b.segment) {
                Some(i) => &mut welches[i],
                None => {
                    welches.push(Welch::new(b.segment));
                    welches.last_mut().expect("just pushed")
                }
            };
            (fft.psd(b.reference), fft.psd(b.model))
        })
        .collect();
    let log = |series: Vec<&Vec<f64>>| -> Vec<Vec<f64>> {
        let peak = series
            .iter()
            .flat_map(|p| p.iter())
            .fold(0.0f64, |a, &b| a.max(b));
        series
            .iter()
            .map(|p| {
                p.iter()
                    .map(|x| 10.0 * (x + FLOOR * peak).log10())
                    .collect()
            })
            .collect()
    };
    let reference = log(psd.iter().map(|p| &p.0).collect());
    let model = log(psd.iter().map(|p| &p.1).collect());
    let diffs: Vec<Vec<f64>> = reference
        .iter()
        .zip(&model)
        .map(|(r, m)| r.iter().zip(m).map(|(r, m)| r - m).collect())
        .collect();
    let count: f64 = diffs
        .iter()
        .zip(blocks)
        .map(|(d, b)| b.weight * d.len() as f64)
        .sum();
    let offset = diffs
        .iter()
        .zip(blocks)
        .map(|(d, b)| b.weight * d.iter().sum::<f64>())
        .sum::<f64>()
        / count;
    let rms: f64 = diffs
        .iter()
        .zip(blocks)
        .map(|(d, b)| {
            b.weight * (d.iter().map(|x| (x - offset).powi(2)).sum::<f64>() / d.len() as f64).sqrt()
        })
        .sum();
    rms / blocks.iter().map(|b| b.weight).sum::<f64>()
}

struct Welch {
    segment: usize,
    fft: std::sync::Arc<dyn rustfft::Fft<f64>>,
    window: Vec<f64>,
}

impl Welch {
    fn new(segment: usize) -> Self {
        let window = (0..segment)
            .map(|i| {
                let phase = 2.0 * std::f64::consts::PI * i as f64 / segment as f64;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        Self {
            segment,
            fft: FftPlanner::new().plan_fft_forward(segment),
            window,
        }
    }

    /// The mean Hann-windowed periodogram of the bins from the first to ≈20 kHz, over
    /// half-overlapping segments.
    fn psd(&mut self, signal: &[f64]) -> Vec<f64> {
        let max_bin = MAX_BIN * self.segment / COARSE;
        let mut sum = vec![0.0; max_bin];
        let mut segments = 0;
        let mut buf = vec![Complex::default(); self.segment];
        for start in (0..=signal.len().saturating_sub(self.segment)).step_by(self.segment / 2) {
            let Some(segment) = signal.get(start..start + self.segment) else {
                break;
            };
            let mean = segment.iter().sum::<f64>() / self.segment as f64;
            for ((b, x), w) in buf.iter_mut().zip(segment).zip(&self.window) {
                *b = Complex::new((x - mean) * w, 0.0);
            }
            self.fft.process(&mut buf);
            for (s, b) in sum.iter_mut().zip(&buf[1..=max_bin]) {
                *s += b.norm_sqr();
            }
            segments += 1;
        }
        sum.iter().map(|s| s / f64::from(segments.max(1))).collect()
    }
}

/// One release of the envelope through its codes: the reference and model output and the
/// reference's ENV3 code per sample.
#[derive(Clone, Copy, Debug)]
pub struct Release<'a> {
    pub reference: &'a [f64],
    pub model: &'a [f64],
    pub codes: &'a [u8],
}

/// Runs of one code shorter than this are left out: the release passes through them too fast
/// for a level.
const MIN_RUN: usize = 2000;
/// Samples at the start of each run left out while the output settles on the new level.
const RUN_SETTLE: usize = 500;

/// The envelope DAC's level error (issue 111): the mean absolute difference in dB between
/// reference and model of each code's AC level relative to the release's highest code below
/// $FF, over every other code held long enough in every release. $FF is left out, as its
/// level carries the gate's transient; relative levels make one gain per release free.
pub fn env_level_db(releases: &[Release]) -> f64 {
    let mut errors = Vec::new();
    for release in releases {
        let mut energy = std::collections::BTreeMap::<u8, (f64, f64, usize)>::new();
        let mut start = 0;
        while start < release.codes.len() {
            let code = release.codes[start];
            let end = start
                + release.codes[start..]
                    .iter()
                    .take_while(|&&c| c == code)
                    .count();
            if end - start > MIN_RUN && code != 0xFF {
                let run = start + RUN_SETTLE..end;
                let entry = energy.entry(code).or_default();
                entry.0 += ac_energy(&release.reference[run.clone()]);
                entry.1 += ac_energy(&release.model[run.clone()]);
                entry.2 += run.len();
            }
            start = end;
        }
        let db = |(reference, model, n): (f64, f64, usize)| {
            (
                10.0 * (reference / n as f64).log10(),
                10.0 * (model / n as f64).log10(),
            )
        };
        let Some((&top, &top_energy)) = energy.iter().next_back() else {
            continue;
        };
        let (top_reference, top_model) = db(top_energy);
        for (&code, &e) in &energy {
            if code != top {
                let (reference, model) = db(e);
                errors.push((model - top_model) - (reference - top_reference));
            }
        }
    }
    assert!(
        !errors.is_empty(),
        "no release holds two codes for {MIN_RUN} samples"
    );
    errors.iter().map(|e| e.abs()).sum::<f64>() / errors.len() as f64
}

/// The sum of squared deviations from the mean.
fn ac_energy(x: &[f64]) -> f64 {
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    x.iter().map(|v| (v - mean).powi(2)).sum()
}
