//! The two-stage resampler (issue 47): output length and frequency response.

use sidra_player::Resampler;

const PAL: u32 = 985_248;
const NTSC: u32 = 1_022_730;

/// After N cycles exactly ⌊N · rate / clock⌋ samples have come out, however the input is
/// split into pushes.
#[test]
fn the_output_length_after_n_cycles_is_exact_whatever_the_push_sizes() {
    for clock in [PAL, NTSC] {
        for rate in [44_100, 48_000] {
            let mut resampler = Resampler::new(clock, rate);
            let (mut out, mut cycles) = (Vec::new(), 0_u64);
            // Chunk sizes cycle through odd lengths, so pushes straddle every output boundary.
            for chunk in [1, 7, 8, 9, 22, 23, 1000, 4095].iter().cycle().take(400) {
                resampler.push(&vec![0.0; *chunk], &mut out);
                cycles += *chunk as u64;

                let want = cycles * u64::from(rate) / u64::from(clock);
                assert_eq!(
                    out.len() as u64,
                    want,
                    "{clock} Hz → {rate} Hz after {cycles}"
                );
            }
        }
    }
}

/// Output samples left out while the filters fill.
const SETTLE: usize = 2000;

/// The output of a `freq` Hz sine of amplitude ½ over `seconds`, past the settle.
fn tone(clock: u32, rate: u32, freq: f64, seconds: f64) -> Vec<f32> {
    let mut resampler = Resampler::new(clock, rate);
    let cycles = (f64::from(clock) * seconds) as usize;
    let w = 2.0 * std::f64::consts::PI * freq / f64::from(clock);
    let input: Vec<f32> = (0..cycles)
        .map(|n| (0.5 * (w * n as f64).sin()) as f32)
        .collect();
    let mut out = Vec::new();
    resampler.push(&input, &mut out);
    out.split_off(SETTLE)
}

/// The amplitude of the `freq` Hz component of `samples`, by least squares.
fn amplitude(samples: &[f32], rate: u32, freq: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * freq / f64::from(rate);
    let (mut ss, mut sc, mut cc, mut ys, mut yc) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (k, &y) in samples.iter().enumerate() {
        let (s, c) = (w * k as f64).sin_cos();
        let y = f64::from(y);
        (ss, sc, cc, ys, yc) = (ss + s * s, sc + s * c, cc + c * c, ys + y * s, yc + y * c);
    }
    let det = ss * cc - sc * sc;
    let (a, b) = ((ys * cc - yc * sc) / det, (yc * ss - ys * sc) / det);
    a.hypot(b)
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

#[test]
fn the_passband_is_flat_to_20_khz_within_a_tenth_of_a_db() {
    for clock in [PAL, NTSC] {
        for rate in [44_100, 48_000] {
            for freq in [
                100.0, 1000.0, 5000.0, 10_000.0, 15_000.0, 19_000.0, 20_000.0,
            ] {
                let out = tone(clock, rate, freq, 0.25);

                let gain = db(amplitude(&out, rate, freq) / 0.5);
                assert!(
                    gain.abs() <= 0.1,
                    "{clock} Hz → {rate} Hz at {freq} Hz: {gain:.4} dB"
                );
            }
        }
    }
}

/// Tones that would fold into the passband, at either stage, come out at least 96 dB down.
#[test]
fn tones_that_would_alias_into_the_passband_are_rejected_by_96_db() {
    for clock in [PAL, NTSC] {
        let mid = f64::from(clock) / 8.0;
        for rate in [44_100, 48_000] {
            let rate_hz = f64::from(rate);
            // Folding at the stage-1 rate, then at the output rate.
            for freq in [
                mid - 5000.0,
                2.0 * mid + 19_000.0,
                rate_hz - 5000.0,
                rate_hz - 19_000.0,
            ] {
                let out = tone(clock, rate, freq, 0.1);

                let rms = (out.iter().map(|&y| f64::from(y).powi(2)).sum::<f64>()
                    / out.len() as f64)
                    .sqrt();
                let level = db(rms / (0.5 / 2f64.sqrt()));
                assert!(
                    level <= -96.0,
                    "{clock} Hz → {rate} Hz at {freq} Hz: {level:.1} dB"
                );
            }
        }
    }
}
