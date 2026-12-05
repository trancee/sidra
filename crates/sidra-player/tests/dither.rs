//! 16-bit quantisation with seeded TPDF dither (spec §2.4, §3.13).

use sidra_player::Dither;

/// A slow sine at -6 dBFS, so every code in its range is visited many times.
fn signal(n: usize) -> Vec<f32> {
    (0..n).map(|i| 0.5 * (i as f32 * 0.001).sin()).collect()
}

fn quantise(seed: u64, samples: &[f32]) -> Vec<i16> {
    let mut dither = Dither::new(seed);
    samples.iter().map(|&x| dither.quantise(x)).collect()
}

#[test]
fn the_same_seed_gives_the_same_samples_and_another_seed_does_not() {
    let x = signal(10_000);
    assert_eq!(quantise(7, &x), quantise(7, &x));
    assert_ne!(quantise(7, &x), quantise(8, &x));
}

#[test]
fn the_dither_is_triangular_within_one_lsb_and_zero_mean() {
    let x = signal(200_000);
    let q = quantise(1, &x);
    let errors: Vec<f64> = x
        .iter()
        .zip(&q)
        .map(|(&x, &q)| f64::from(q) - f64::from(x) * 32768.0)
        .collect();
    // TPDF spans ±1 LSB before rounding, so the error stays within ±1.5 LSB.
    assert!(errors.iter().all(|e| e.abs() <= 1.5), "{errors:?}");
    let mean = errors.iter().sum::<f64>() / errors.len() as f64;
    assert!(mean.abs() < 0.01, "mean {mean}");
    // Rounding (1/12) plus two uniform ±0.5 LSB sources (2/12) gives 1/4 LSB².
    let variance = errors.iter().map(|e| (e - mean).powi(2)).sum::<f64>() / errors.len() as f64;
    assert!((variance - 0.25).abs() < 0.01, "variance {variance}");
}

#[test]
fn full_scale_and_beyond_clamp_to_the_16_bit_range() {
    let mut dither = Dither::new(0);
    for _ in 0..1000 {
        assert_eq!(dither.quantise(2.0), i16::MAX);
        assert_eq!(dither.quantise(-2.0), i16::MIN);
        assert!(dither.quantise(1.0) >= i16::MAX - 1);
        assert!(dither.quantise(-1.0) <= i16::MIN + 1);
    }
    assert_eq!(dither.quantise(f32::NAN), 0);
}
