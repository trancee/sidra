//! Fit loss metrics on worked examples (issue 46, seam b).

use xtask::fit::loss::{Block, FINE, bit_errors, log_psd_db, snr_db};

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
