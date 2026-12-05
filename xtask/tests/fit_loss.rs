//! Fit loss metrics on worked examples (issue 46, seam b).

use xtask::fit::loss::{bit_errors, log_psd_db, snr_db};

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

    assert_eq!(log_psd_db(&[(&block, &block)]), 0.0);
}

/// One level offset serves the whole capture: a block at twice the level of another lands
/// half of 6.02 dB either side of it.
#[test]
fn one_level_offset_serves_every_block() {
    let (a, b) = (noise(9852, 1), noise(9852, 2));
    let doubled: Vec<f64> = b.iter().map(|x| 2.0 * x).collect();

    let error = log_psd_db(&[(&a, &a), (&b, &doubled)]);

    assert!((error - 3.010_3).abs() < 1e-4, "{error}");
}
