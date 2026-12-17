//! The filter's response to noise on voice 3, seen through `Sid::output` (spec §3.10).

use std::f64::consts::PI;

use sidra_sid::registry::{Filter, Params};
use sidra_sid::{Model, Sid};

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

/// reSIDfp: (fc, peak Hz, RES 15 rise dB); issues 101 and 102.
const ORACLE: [(u16, f64, f64); 6] = [
    (768, 5300.0, f64::NAN),
    (1024, 7700.0, 10.1),
    (1280, 11500.0, 10.6),
    (1536, 14900.0, 11.8),
    (1792, 15600.0, 13.7),
    (2047, 15600.0, 13.3),
];

#[test]
fn probe() {
    let bin = RATE / SEGMENT as f64;
    let mut line = format!(
        "tau={} resk={} fcv={} |",
        option_env!("PROTO_TAU").unwrap_or("0"),
        option_env!("PROTO_RESK").unwrap_or("0"),
        option_env!("PROTO_FCV").unwrap_or("fit")
    );
    let mut err = 0.0f64;
    for (fc, peak, rise) in ORACLE {
        let r15 = noise(Model::Mos6581, fc, 0xF4, BP);
        let r0 = noise(Model::Mos6581, fc, 0x04, BP);
        let flat = noise(Model::Mos6581, fc, 0, 0);
        let g = |p: &[f64], i: usize| 10.0 * (p[i] / flat[i]).log10();
        let (mut bi, mut bv) = (2, f64::MIN);
        for i in 2..84 {
            if g(&r15, i) > bv {
                bv = g(&r15, i);
                bi = i;
            }
        }
        let (f, d) = (bi as f64 * bin, bv - g(&r0, bi));
        if !rise.is_nan() {
            err = err.max((d - rise).abs());
        }
        line += &format!(" {fc}:{:+3.0}%/{d:4.1}({rise})", (f / peak - 1.0) * 100.0);
    }
    println!("PROBE {line} | max rise err {err:.1}");
}
