//! Fit loss metrics on worked examples (issue 46, seam b).

use xtask::fit::loss::{Block, FINE, Release, bit_errors, env_level_db, log_psd_db, snr_db};

/// A 1 % error orthogonal to the signal and to DC leaves 10·log10(1.0001 / 0.0001) dB.
#[test]
fn a_one_percent_orthogonal_error_is_forty_db() {
    let reference = [1.0, -1.0, 1.0, -1.0];
    let model = [1.01, -0.99, 0.99, -1.01];

    let fit = snr_db(&reference, &model);

    assert!((fit.db - 40.000_434).abs() < 1e-5, "{}", fit.db);
}

/// The level is solved in closed form: a scaled and shifted copy matches exactly.
#[test]
fn snr_solves_gain_and_offset() {
    let reference = [0.0, 1.0, 4.0, 2.0];
    let model = [3.0, 5.0, 11.0, 7.0];

    let fit = snr_db(&reference, &model);

    assert_eq!((fit.gain, fit.offset), (0.5, -1.5));
    assert!(fit.db > 200.0, "{}", fit.db);
}

#[test]
fn bit_errors_count_differing_bits() {
    assert_eq!(bit_errors(&[0xFF, 0x00, 0x5A], &[0xFE, 0x0F, 0x5A]), 5);
}

fn noise(n: usize, seed: u32) -> Vec<f64> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(x >> 8) / f64::from(1u32 << 24) - 0.5
        })
        .collect()
}

#[test]
fn identical_spectra_have_no_log_psd_error() {
    let block = noise(9852, 1);

    assert_eq!(log_psd_db(&[Block::new(&block, &block)]), 0.0);
}

/// reSIDfp's filter path carries a numeric noise floor near −80 dB of the filter references'
/// peak, which the chip doesn't have (issue 95), so content more than 70 dB under a series'
/// peak doesn't count. A bin-centred tone's peak bin over a Hann segment of N samples is
/// A²N/(6σ²) times a white noise's bin, so σ = 6.4e-4 × 0.289 under a unit tone at N = 2048
/// sits 90 dB under the peak.
#[test]
fn content_ninety_db_under_the_peak_does_not_count() {
    let tone: Vec<f64> = (0..9852)
        .map(|i| (std::f64::consts::TAU * 20.0 * i as f64 / 2048.0).sin())
        .collect();
    let hissy: Vec<f64> = tone
        .iter()
        .zip(noise(9852, 1))
        .map(|(t, n)| t + 6.4e-4 * n)
        .collect();

    let error = log_psd_db(&[Block::new(&tone, &hissy)]);

    assert!(error < 0.1, "{error}");
}

/// One level offset serves the whole capture: a block at twice the level of another lands
/// half of 6.02 dB either side of it.
#[test]
fn one_level_offset_serves_every_block() {
    let (a, b) = (noise(9852, 1), noise(9852, 2));
    let doubled: Vec<f64> = b.iter().map(|x| 2.0 * x).collect();

    let error = log_psd_db(&[Block::new(&a, &a), Block::new(&b, &doubled)]);

    assert!((error - 3.010_3).abs() < 1e-4, "{error}");
}

/// Weights set each block's share of the offset and of the mean: with the doubled block at
/// weight 3, the offset lands a quarter of 6.02 dB from it and three quarters from the other,
/// so the loss is (1 · ¾ + 3 · ¼) / 4 of 6.02 dB.
#[test]
fn a_block_weight_scales_its_share_of_the_loss() {
    let (a, b) = (noise(9852, 1), noise(9852, 2));
    let doubled: Vec<f64> = b.iter().map(|x| 2.0 * x).collect();
    let heavy = Block {
        weight: 3.0,
        ..Block::new(&b, &doubled)
    };

    let error = log_psd_db(&[Block::new(&a, &a), heavy]);

    assert!((error - 2.257_7).abs() < 1e-4, "{error}");
}

/// Noise through a resonant low-pass at `corner` Hz, Q 5, at the PAL φ2 rate (RBJ cookbook
/// biquad).
fn resonant_lowpass(x: &[f64], corner: f64) -> Vec<f64> {
    let w = 2.0 * std::f64::consts::PI * corner / 985_248.0;
    let alpha = w.sin() / (2.0 * 5.0);
    let (b0, b1, a0, a1, a2) = (
        (1.0 - w.cos()) / 2.0,
        1.0 - w.cos(),
        1.0 + alpha,
        -2.0 * w.cos(),
        1.0 - alpha,
    );
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    x.iter()
        .map(|&x0| {
            let y0 = (b0 * x0 + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2) / a0;
            (x2, x1, y2, y1) = (x1, x0, y1, y0);
            y0
        })
        .collect()
}

/// A resonance moved from 300 to 420 Hz sits under the coarse bins' first bin (≈481 Hz), which
/// see little more than a level change the offset removes; the fine bins (≈120 Hz) see the peak
/// move (issue 108).
#[test]
fn fine_bins_see_a_resonance_below_the_coarse_first_bin() {
    let source = noise(39_410, 3);
    let (reference, model) = (
        resonant_lowpass(&source, 300.0),
        resonant_lowpass(&source, 420.0),
    );
    let coarse = Block::new(&reference, &model);
    let fine = Block {
        segment: FINE,
        ..coarse
    };

    let (coarse, fine) = (log_psd_db(&[coarse]), log_psd_db(&[fine]));

    assert!(fine > 3.0 * coarse, "fine {fine}, coarse {coarse}");
}

/// A release's codes, each held 3000 cycles, and a 440 Hz-ish tone per code at the
/// amplitude `amplitude(code)`.
fn release(codes: &[u8], amplitude: impl Fn(u8) -> f64) -> (Vec<u8>, Vec<f64>) {
    let held: Vec<u8> = codes.iter().flat_map(|&c| [c; 3000]).collect();
    let tone = held
        .iter()
        .enumerate()
        .map(|(i, &c)| amplitude(c) * (i as f64 * 0.002_8).sin())
        .collect();
    (held, tone)
}

/// Issue 111: the envelope DAC loss compares each code's level to the release's highest code
/// below $FF (whose level carries the gate's transient), so a uniform gain, and any level at
/// $FF, cost nothing.
#[test]
fn a_uniform_gain_has_no_envelope_level_error() {
    let (codes, reference) = release(&[0xFF, 0x80, 0x10, 0x01], |c| f64::from(c) + 1.0);
    let model: Vec<f64> = reference
        .iter()
        .zip(&codes)
        .map(|(x, &c)| if c == 0xFF { 5.0 * x } else { 2.0 * x })
        .collect();

    let error = env_level_db(&[Release {
        reference: &reference,
        model: &model,
        codes: &codes,
    }]);

    assert!(error.abs() < 1e-9, "{error}");
}

/// Each code below the highest is one error, its level difference in dB: codes $10 and $01
/// 1 dB loud give a 1 dB mean.
#[test]
fn every_lower_code_one_db_loud_is_one_db_of_envelope_level_error() {
    let (codes, reference) = release(&[0x80, 0x10, 0x01], |c| f64::from(c) + 1.0);
    let loud = 10f64.powf(1.0 / 20.0);
    let model: Vec<f64> = reference
        .iter()
        .zip(&codes)
        .map(|(x, &c)| if c == 0x80 { *x } else { loud * x })
        .collect();

    let error = env_level_db(&[Release {
        reference: &reference,
        model: &model,
        codes: &codes,
    }]);

    assert!((error - 1.0).abs() < 1e-3, "{error}");
}

/// A release that holds only one code long enough measures no relative level, so the loss
/// refuses it rather than report a vacuous 0 dB.
#[test]
#[should_panic(expected = "no release holds two codes")]
fn a_release_without_two_held_codes_is_refused() {
    let (codes, reference) = release(&[0xFF, 0x80], |c| f64::from(c) + 1.0);

    env_level_db(&[Release {
        reference: &reference,
        model: &reference,
        codes: &codes,
    }]);
}
