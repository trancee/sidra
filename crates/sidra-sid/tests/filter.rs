//! The filter's response to noise on voice 3, seen through `Sid::output` (spec §3.10).

use std::f64::consts::PI;

use sidra_sid::registry::{Filter, Params};
use sidra_sid::{Board, BoardKind, Model, Sid};

const V3: u8 = 14;
const FREQ_HI: u8 = 1;
const CONTROL: u8 = 4;
const AD: u8 = 5;
const SR: u8 = 6;
const FC_LO: u8 = 0x15;
const FC_HI: u8 = 0x16;
const RES_FILT: u8 = 0x17;
const MODE_VOL: u8 = 0x18;

const LP: u8 = 0x10;
const BP: u8 = 0x20;
const HP: u8 = 0x40;
/// PAL φ2, the output's sample rate.
const RATE: f64 = 985_248.0;
const SEGMENT: usize = 4096;

/// In-place radix-2 FFT of `re`/`im`.
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (wr, wi) = (
            (-2.0 * PI / len as f64).cos(),
            (-2.0 * PI / len as f64).sin(),
        );
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                re[a] += tr;
                im[a] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

/// Welch power spectrum of `x`: Hann-windowed half-overlapping segments, averaged.
fn spectrum(x: &[f64]) -> Vec<f64> {
    let mut power = vec![0.0; SEGMENT / 2];
    for seg in x.windows(SEGMENT).step_by(SEGMENT / 2) {
        let mean = seg.iter().sum::<f64>() / SEGMENT as f64;
        let mut re: Vec<f64> = (0..SEGMENT)
            .map(|i| (seg[i] - mean) * (0.5 - 0.5 * (2.0 * PI * i as f64 / SEGMENT as f64).cos()))
            .collect();
        let mut im = vec![0.0; SEGMENT];
        fft(&mut re, &mut im);
        for (p, (r, i)) in power.iter_mut().zip(re.iter().zip(&im)) {
            *p += r * r + i * i;
        }
    }
    power
}

/// The mean power in dB between `lo` and `hi` Hz.
fn band(power: &[f64], lo: f64, hi: f64) -> f64 {
    let bin = RATE / SEGMENT as f64;
    let bins = &power[(lo / bin) as usize..=(hi / bin) as usize];
    10.0 * (bins.iter().sum::<f64>() / bins.len() as f64).log10()
}

/// The output's power spectrum with noise on voice 3, after the filter settles.
fn noise(model: Model, fc: u16, res_filt: u8, mode: u8) -> Vec<f64> {
    noise_on(Sid::new(model), fc, res_filt, mode)
}

fn noise_on(mut sid: Sid, fc: u16, res_filt: u8, mode: u8) -> Vec<f64> {
    sid.write(FC_LO, (fc & 7) as u8);
    sid.write(FC_HI, (fc >> 3) as u8);
    sid.write(RES_FILT, res_filt);
    sid.write(MODE_VOL, mode | 0x0F);
    sid.write(V3 + SR, 0xF0);
    sid.write(V3 + FREQ_HI, 0xFF);
    sid.write(V3 + CONTROL, 0x81);
    sid.clock(50_000);
    let samples: Vec<f64> = (0..1 << 16)
        .map(|_| {
            sid.clock(1);
            f64::from(sid.output())
        })
        .collect();
    spectrum(&samples)
}

/// Lows (150–400 Hz) over highs (6–12 kHz) in dB, relative to unfiltered noise.
fn tilt(model: Model, fc: u16, res_filt: u8, mode: u8) -> f64 {
    let tilt = |p: &[f64]| band(p, 150.0, 400.0) - band(p, 6000.0, 12_000.0);
    tilt(&noise(model, fc, res_filt, mode)) - tilt(&noise(model, fc, 0, 0))
}

/// Both models, each with a cutoff code low in its range (6581 ~1.4 kHz, 8580 ~1.5 kHz).
const MODELS: [(Model, u16); 2] = [(Model::Mos6581, 384), (Model::Mos8580, 256)];
/// Both models, each with a cutoff code that leaves the lows well below it (6581 ~5.3 kHz,
/// 8580 ~1.5 kHz).
const HIGHER: [(Model, u16); 2] = [(Model::Mos6581, 768), (Model::Mos8580, 256)];
/// Both models, each with a cutoff code mid-range (6581 ~2.6 kHz, 8580 ~3 kHz).
const MID: [(Model, u16); 2] = [(Model::Mos6581, 512), (Model::Mos8580, 512)];

#[test]
fn the_low_pass_output_passes_lows_and_cuts_highs() {
    for (model, fc) in MODELS {
        let tilt = tilt(model, fc, 0x04, LP);

        assert!(tilt > 20.0, "{model:?} {tilt}");
    }
}

#[test]
fn the_high_pass_output_passes_highs_and_cuts_lows() {
    for (model, fc) in HIGHER {
        let tilt = tilt(model, fc, 0x04, HP);

        assert!(tilt < -15.0, "{model:?} {tilt}");
    }
}

#[test]
fn the_band_pass_output_peaks_between_lows_and_highs() {
    for (model, fc) in MID {
        let p = noise(model, fc, 0x04, BP);
        let flat = noise(model, fc, 0, 0);
        let gain = |lo, hi| band(&p, lo, hi) - band(&flat, lo, hi);

        let (low, mid, high) = (
            gain(150.0, 400.0),
            gain(2000.0, 6000.0),
            gain(30_000.0, 60_000.0),
        );

        // reSIDfp's 6581 itself puts the mid band only 9.85 dB over the lows with this stimulus
        // (issue 108), so the lows' margin sits below that.
        assert!(
            mid > low + 8.0 && mid > high + 10.0,
            "{model:?} {low} {mid} {high}"
        );
    }
}

#[test]
fn a_higher_cutoff_lets_more_highs_through_the_low_pass() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let highs = |fc| band(&noise(model, fc, 0x04, LP), 6000.0, 12_000.0);

        let (low, high) = (highs(256), highs(2047));

        assert!(high > low + 10.0, "{model:?} {low} {high}");
    }
}

#[test]
fn mobility_degradation_lowers_the_6581_cutoff_most_at_high_cutoffs() {
    let highs = |theta: f64, fc| {
        let mut params = *Params::of(Model::Mos6581);
        let Filter::Die(die) = &mut params.filter else {
            unreachable!("the 6581 has a die filter")
        };
        die.vcr.value.theta = theta;
        let sid = Sid::with_params(Model::Mos6581, &params);
        band(&noise_on(sid, fc, 0x04, LP), 6000.0, 12_000.0)
    };
    let drop = |fc| highs(0.0, fc) - highs(0.3, fc);

    let (low, high) = (drop(128), drop(768));

    assert!(high > 1.0 && low.abs() < high / 2.0, "{low} {high}");
}

/// reSIDfp's 6581 RES 15 band-pass peak rises 10.1 dB over RES 0 at fc 1024 and 13.3 dB at
/// fc 2047 (issue 102).
#[test]
fn the_6581_resonance_rises_more_at_high_cutoffs() {
    let rise = |fc| {
        let peaked = noise(Model::Mos6581, fc, 0xF4, BP);
        let open = noise(Model::Mos6581, fc, 0x04, BP);
        let flat = noise(Model::Mos6581, fc, 0, 0);
        let bin = RATE / SEGMENT as f64;
        let audible = 2..=(20_000.0 / bin) as usize;
        let i = audible
            .max_by(|&a, &b| (peaked[a] / flat[a]).total_cmp(&(peaked[b] / flat[b])))
            .unwrap();
        10.0 * (peaked[i] / open[i]).log10()
    };

    let (low, high) = (rise(1024), rise(2047));

    assert!(high - low >= 2.0, "{low} {high}");
}

/// reSIDfp's 6581 peaks at 15.6 kHz at both fc 1792 and fc 2047 (issue 101).
#[test]
fn the_6581_cutoff_flattens_at_the_top_of_its_range() {
    let peak = |fc| {
        let p = noise(Model::Mos6581, fc, 0xF4, BP);
        let flat = noise(Model::Mos6581, fc, 0, 0);
        let bin = RATE / SEGMENT as f64;
        let audible = 2..=(20_000.0 / bin) as usize;
        let i = audible
            .max_by(|&a, &b| (p[a] / flat[a]).total_cmp(&(p[b] / flat[b])))
            .unwrap();
        i as f64 * bin
    };

    let (below, top) = (peak(1792), peak(2047));

    assert!(top <= below * 1.1, "{below} {top}");
}

#[test]
fn resonance_raises_the_band_pass_peak() {
    for (model, fc) in MID {
        let peak = |res: u8| {
            let p = noise(model, fc, res << 4 | 0x04, BP);
            band(&p, 2000.0, 6000.0)
        };

        let (flat, resonant) = (peak(0), peak(15));

        assert!(resonant > flat + 6.0, "{model:?} {flat} {resonant}");
    }
}

/// The 6581's low-pass −3 dB corner at `fc`, RES 15, with noise on voice 3 at `sustain`: the
/// filtered spectrum over the unfiltered one at the same level, smoothed and normalised to its
/// 60–150 Hz gain. The output is block-averaged by 8 for ~30 Hz bins.
fn resonant_corner(fc: u16, sustain: u8) -> f64 {
    const DECIMATE: usize = 8;
    let run = |res_filt, mode| {
        let mut sid = Sid::new(Model::Mos6581);
        sid.write(FC_LO, (fc & 7) as u8);
        sid.write(FC_HI, (fc >> 3) as u8);
        sid.write(RES_FILT, res_filt);
        sid.write(MODE_VOL, mode | 0x0F);
        sid.write(V3 + SR, sustain << 4);
        sid.write(V3 + FREQ_HI, 0xFF);
        sid.write(V3 + CONTROL, 0x81);
        sid.clock(200_000);
        let samples: Vec<f64> = (0..1 << 15)
            .map(|_| {
                (0..DECIMATE)
                    .map(|_| {
                        sid.clock(1);
                        f64::from(sid.output())
                    })
                    .sum::<f64>()
            })
            .collect();
        spectrum(&samples)
    };
    let (filtered, flat) = (run(0xF4, LP), run(0, 0));
    let bin = RATE / DECIMATE as f64 / SEGMENT as f64;
    let gain: Vec<f64> = (0..SEGMENT / 2 - 8)
        .map(|i| {
            let around = i.saturating_sub(4)..i + 5;
            let ratio: f64 = around.clone().map(|j| filtered[j] / flat[j]).sum();
            10.0 * (ratio / around.len() as f64).log10()
        })
        .collect();
    let reference = (60.0 / bin) as usize..=(150.0 / bin) as usize;
    let level = gain[reference.clone()].iter().sum::<f64>() / reference.count() as f64;
    let first = (150.0 / bin) as usize;
    let i = (first..gain.len())
        .find(|&i| gain[i] < level - 3.0)
        .unwrap();
    i as f64 * bin
}

/// reSIDfp's 6581 corner at RES 15, fc 256 rises from 586 Hz at sustain 2 to 1641 Hz at
/// sustain F, ×2.8: louder signals make its integrators conduct more (issue 95).
#[test]
fn the_6581_resonant_cutoff_rises_with_the_signal_level() {
    let (quiet, loud) = (resonant_corner(256, 0x2), resonant_corner(256, 0xF));

    assert!(loud >= 2.3 * quiet, "{quiet} {loud}");
}

/// The AC level in dB of a triangle on voice 1 at full sustain, routed by `res_filt` at FC 2047,
/// at the 6581 board's output: over three whole 4096-cycle periods, so the window's phase drops
/// out, once the board's high-pass has settled from the gate's DC step, 200 000 cycles on.
fn triangle_level(res_filt: u8) -> f64 {
    let mut sid = Sid::new(Model::Mos6581);
    let mut board = Board::new(BoardKind::for_model(Model::Mos6581));
    let mut run = |sid: &mut Sid, cycles| -> Vec<f64> {
        (0..cycles)
            .map(|_| {
                sid.clock(1);
                f64::from(board.clock(sid.output()))
            })
            .collect()
    };
    sid.write(FREQ_HI, 0x10);
    sid.write(CONTROL, 0x10);
    run(&mut sid, 4_000);
    sid.write(FC_LO, 0x07);
    sid.write(FC_HI, 0xFF);
    sid.write(RES_FILT, res_filt);
    sid.write(MODE_VOL, LP | 0x0F);
    sid.write(SR, 0xF0);
    sid.write(CONTROL, 0x11);
    run(&mut sid, 200_000);
    let samples = run(&mut sid, 3 * 4096);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let power = samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / samples.len() as f64;
    10.0 * power.log10()
}

/// reSIDfp's 6581 passes a full-level triangle through the open low-pass 2.57 dB under the
/// direct path, measured the same way (`proto/95-balance`, issue 95): the filter fit holds the
/// filtered level to it.
#[test]
fn the_6581s_open_low_pass_sits_3_db_under_the_direct_path() {
    let gain = triangle_level(0x01) - triangle_level(0x00);

    assert!((gain + 2.57).abs() <= 1.5, "{gain}");
}

#[test]
fn unfiltered_voices_bypass_the_filter() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let tilt = tilt(model, 0, 0x00, LP);

        assert!(tilt.abs() < 1.0, "{model:?} {tilt}");
    }
}

/// The output after voice 3 is held at full scale (pulse held high by the test bit, envelope
/// $FF) or left silent, routed by `res_filt` and `mode_vol`, once the filter settles.
fn steady(model: Model, full: bool, res_filt: u8, mode_vol: u8) -> f32 {
    steady_at(model, 0x400, full, res_filt, mode_vol)
}

fn steady_at(model: Model, fc: u16, full: bool, res_filt: u8, mode_vol: u8) -> f32 {
    let mut sid = Sid::new(model);
    sid.write(FC_LO, (fc & 7) as u8);
    sid.write(FC_HI, (fc >> 3) as u8);
    sid.write(RES_FILT, res_filt);
    sid.write(MODE_VOL, mode_vol);
    if full {
        sid.write(V3 + SR, 0xF0);
        sid.write(V3 + CONTROL, 0x49);
    }
    sid.clock(50_000);
    sid.output()
}

/// The die's summer and two integrators each invert, so the low pass passes DC inverted:
/// a full-scale voice raises the output around the filter but lowers it through the filter.
#[test]
fn the_low_pass_inverts_a_full_scale_voice_relative_to_the_direct_path() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let rise = |res_filt, mode_vol| {
            steady(model, true, res_filt, mode_vol) - steady(model, false, res_filt, mode_vol)
        };

        let (direct, filtered) = (rise(0x00, 0x0F), rise(0x04, 0x1F));

        assert!(
            direct > 0.2 && filtered < -0.2,
            "{model:?} {direct} {filtered}"
        );
    }
}

/// Volume scales the 8580's output around its DC centre: silent voices still offset it.
#[test]
fn the_8580_volume_scales_the_output_around_its_centre() {
    let level = |vol| steady(Model::Mos8580, false, 0x00, vol);

    let (v0, v5, v15) = (level(0x00), level(0x05), level(0x0F));

    assert!((v0 - 4.5).abs() < 1e-6, "{v0}");
    // Three silent voices at the 5 V voice zero, 0.5 V above the centre.
    assert!((v15 - v0 - 1.5).abs() < 1e-6, "{v0} {v15}");
    assert!(
        ((v15 - v0) / (v5 - v0) - 3.0).abs() < 1e-4,
        "{v0} {v5} {v15}"
    );
}

/// The mixer and volume amps have no memory: after a volume write the output settles within
/// the cycle.
#[test]
fn the_6581_output_settles_within_a_cycle_of_a_volume_write() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(MODE_VOL, 0x0F);
    sid.clock(1000);
    sid.write(MODE_VOL, 0x00);
    sid.clock(1);
    let first = sid.output();
    sid.clock(100);

    assert!(
        (sid.output() - first).abs() < 1e-4,
        "{first} {}",
        sid.output()
    );
}

/// The integrators settle where they draw no current, their input equal to their node
/// voltage, so the low pass's DC level doesn't depend on how strongly FC drives the VCRs.
#[test]
fn the_6581_low_pass_dc_level_is_independent_of_the_cutoff() {
    let dc = |fc| steady_at(Model::Mos6581, fc, true, 0x04, 0x1F);

    let (low, high) = (dc(0x010), dc(0x7F0));

    assert!((low - high).abs() < 1e-3, "{low} {high}");
}

/// With every voice and EXT IN filtered, the silent voices' DC still leaves the 6581 filter
/// passing a saw rather than latching its integrators at the rails (issue 98).
#[test]
fn the_6581_filter_passes_a_saw_with_every_voice_and_ext_in_filtered() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(MODE_VOL, LP | 0x0F);
    sid.write(RES_FILT, 0xF7);
    sid.write(FC_HI, 0x96);
    sid.clock(RATE as u32);
    sid.write(FREQ_HI, 0x10);
    sid.write(SR, 0xF0);
    sid.write(CONTROL, 0x21);
    sid.clock(RATE as u32 / 2);

    let out: Vec<f64> = (0..SEGMENT * 8)
        .map(|_| {
            sid.clock(1);
            f64::from(sid.output())
        })
        .collect();

    let mean = out.iter().sum::<f64>() / out.len() as f64;
    let variance = out.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / out.len() as f64;
    assert!(variance > 1e-6, "{variance}");
}

/// At full resonance the BP path no longer damps the summer, so the silent voices' DC must not
/// pin the integrators at the rails either (Wizball #9, issue 100).
#[test]
fn the_6581_filter_passes_a_triangle_with_every_voice_filtered_at_full_resonance() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(MODE_VOL, LP | 0x0F);
    sid.write(RES_FILT, 0xF7);
    sid.write(FC_HI, 0x91);
    sid.clock(RATE as u32);
    sid.write(FREQ_HI, 0x68);
    sid.write(AD, 0x03);
    sid.write(SR, 0x97);
    sid.write(CONTROL, 0x11);
    sid.clock(RATE as u32 / 2);

    let out: Vec<f64> = (0..SEGMENT * 8)
        .map(|_| {
            sid.clock(1);
            f64::from(sid.output())
        })
        .collect();

    let mean = out.iter().sum::<f64>() / out.len() as f64;
    let variance = out.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / out.len() as f64;
    assert!(variance > 1e-6, "{variance}");
}
