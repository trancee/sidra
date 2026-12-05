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

/// Welch segment length and hop, in φ2 cycles.
const SEGMENT: usize = 2048;
const HOP: usize = SEGMENT / 2;
/// The highest bin compared: ≈20 kHz at the ~1 MHz φ2 rate.
const MAX_BIN: usize = 42;
/// The PSD floor, relative to a series' peak, so silence doesn't dominate the log error.
const FLOOR: f64 = 1e-10;

/// The RMS log-PSD difference in dB between reference and model blocks, averaged over the
/// blocks. One dB offset, the mean difference, is removed across all blocks.
pub fn log_psd_db(blocks: &[(&[f64], &[f64])]) -> f64 {
    let mut fft = Welch::new();
    let psd: Vec<(Vec<f64>, Vec<f64>)> = blocks
        .iter()
        .map(|(r, m)| (fft.psd(r), fft.psd(m)))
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
    let count: usize = diffs.iter().map(Vec::len).sum();
    let offset = diffs.iter().flatten().sum::<f64>() / count as f64;
    let rms: f64 = diffs
        .iter()
        .map(|d| (d.iter().map(|x| (x - offset).powi(2)).sum::<f64>() / d.len() as f64).sqrt())
        .sum();
    rms / diffs.len() as f64
}

struct Welch {
    fft: std::sync::Arc<dyn rustfft::Fft<f64>>,
    window: Vec<f64>,
}

impl Welch {
    fn new() -> Self {
        let window = (0..SEGMENT)
            .map(|i| {
                let phase = 2.0 * std::f64::consts::PI * i as f64 / SEGMENT as f64;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        Self {
            fft: FftPlanner::new().plan_fft_forward(SEGMENT),
            window,
        }
    }

    /// The mean Hann-windowed periodogram of bins 1..=MAX_BIN.
    fn psd(&mut self, signal: &[f64]) -> Vec<f64> {
        let mut sum = vec![0.0; MAX_BIN];
        let mut segments = 0;
        let mut buf = vec![Complex::default(); SEGMENT];
        for start in (0..=signal.len().saturating_sub(SEGMENT)).step_by(HOP) {
            let Some(segment) = signal.get(start..start + SEGMENT) else {
                break;
            };
            let mean = segment.iter().sum::<f64>() / SEGMENT as f64;
            for ((b, x), w) in buf.iter_mut().zip(segment).zip(&self.window) {
                *b = Complex::new((x - mean) * w, 0.0);
            }
            self.fft.process(&mut buf);
            for (s, b) in sum.iter_mut().zip(&buf[1..=MAX_BIN]) {
                *s += b.norm_sqr();
            }
            segments += 1;
        }
        sum.iter().map(|s| s / f64::from(segments.max(1))).collect()
    }
}
