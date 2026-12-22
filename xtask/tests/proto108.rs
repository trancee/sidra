//! PROTOTYPE (issue 108), throwaway: the LP peak at low FC and resonance 15, sidra (this
//! branch's fitted.rs) against the oracle, and what the filter loss sees of it.
//! Run: cargo test --release -p xtask --test proto108 -- --ignored --nocapture

use std::path::Path;

use rustfft::{FftPlanner, num_complex::Complex};
use sidra_sid::registry::{Board, Params};
use sidra_sid::{BoardKind, Model};
use xtask::fit::loss::log_psd_db;
use xtask::fit::{CACHE_DIR, Group, PAL, capture, harness, simulate, stimuli};

const TRANSIENT: usize = 1024;
const PAD: usize = 1 << 16;

/// Hann-windowed, zero-padded power spectrum, smoothed over ±60 Hz.
fn spectrum(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let mean = x.iter().sum::<f64>() / n as f64;
    let mut buf: Vec<Complex<f64>> = x
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos();
            Complex::new((v - mean) * w, 0.0)
        })
        .collect();
    buf.resize(PAD, Complex::default());
    FftPlanner::new().plan_fft_forward(PAD).process(&mut buf);
    let hz = |k: usize| k as f64 * f64::from(PAL) / PAD as f64;
    let p: Vec<f64> = buf.iter().map(|c| c.norm_sqr()).collect();
    // Smooth over ±60 Hz: noise makes single bins jumpy.
    let half = (60.0 / hz(1)) as usize;
    let (lo, hi) = ((150.0 / hz(1)) as usize, (8000.0 / hz(1)) as usize);
    let smooth = |k: usize| p[k - half..=k + half].iter().sum::<f64>();
    (0..PAD / 2).map(|k| if k < lo || k > hi { 0.0 } else { smooth(k) }).collect()
}

/// The resonance's frequency: the maximum of the spectrum over the same setting's at resonance 0.
fn peak(x: &[f64], base: &[f64]) -> f64 {
    let (s, b) = (spectrum(x), spectrum(base));
    let k = (1..PAD / 2)
        .filter(|&k| b[k] > 0.0)
        .max_by(|&i, &j| (s[i] / b[i]).total_cmp(&(s[j] / b[j])))
        .unwrap();
    k as f64 * f64::from(PAL) / PAD as f64
}

/// Proposed loss (issue 108 Q4): 8192-cycle Welch, 1/f-weighted bins up to 20 kHz.
fn proposed(r: &[f64], m: &[f64]) -> (f64, Vec<f64>) {
    let SEG: usize = std::env::var("SEG").map_or(8192, |s| s.parse().unwrap());
    let fs = f64::from(PAL);
    let max = (20_000.0 * SEG as f64 / fs) as usize;
    let psd = |x: &[f64]| -> Vec<f64> {
        let mut sum = vec![0.0; max];
        let mut n = 0;
        let mut start = 0;
        while start + SEG <= x.len() {
            let seg = &x[start..start + SEG];
            let mean = seg.iter().sum::<f64>() / SEG as f64;
            let mut buf: Vec<Complex<f64>> = seg
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / SEG as f64).cos();
                    Complex::new((v - mean) * w, 0.0)
                })
                .collect();
            FftPlanner::new().plan_fft_forward(SEG).process(&mut buf);
            for (s, c) in sum.iter_mut().zip(&buf[1..=max]) {
                *s += c.norm_sqr();
            }
            n += 1;
            start += SEG / 2;
        }
        sum.iter().map(|s| s / n as f64).collect()
    };
    let (pr, pm) = (psd(r), psd(m));
    let floor = |p: &[f64]| 1e-10 * p.iter().fold(0.0f64, |a, &b| a.max(b));
    let (fr, fm) = (floor(&pr), floor(&pm));
    let d: Vec<f64> = pr
        .iter()
        .zip(&pm)
        .map(|(a, b)| 10.0 * (a + fr).log10() - 10.0 * (b + fm).log10())
        .collect();
    let w: Vec<f64> = (1..=max).map(|k| 1.0 / k as f64).collect();
    let wsum: f64 = w.iter().sum();
    let offset = d.iter().zip(&w).map(|(d, w)| d * w).sum::<f64>() / wsum;
    let rms = (d.iter().zip(&w).map(|(d, w)| w * (d - offset).powi(2)).sum::<f64>() / wsum).sqrt();
    (rms, d)
}

#[test]
#[ignore]
fn proto108_low_fc_lp_peak() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let stimulus = stimuli(Model::Mos6581, PAL)
        .into_iter()
        .find(|s| s.group == Group::Filter)
        .unwrap();
    let captured = capture(&harness(root).unwrap(), &stimulus, &root.join(CACHE_DIR)).unwrap();
    let reference: Vec<f64> = captured.output.iter().map(|&v| f64::from(v)).collect();
    let mut board = *Board::of(BoardKind::for_model(Model::Mos6581));
    board.highpass.value = 16.0;
    let run = simulate(Params::of(Model::Mos6581), &board, &stimulus);

    let segments = stimulus.segments();
    println!("mode res fc  | oracle_hz sidra_hz octaves | loss_db proposed_db");
    for mode in [0x10u8, 0x20] {
        for res in [15u8, 10] {
            for fc in [128u16, 256, 384, 512, 640, 768, 1024, 1536] {
                let find = |res: u8| {
                    segments.iter().find(|s| {
                        let f = u16::from(s.regs[0x15] & 7) | u16::from(s.regs[0x16]) << 3;
                        f == fc && s.regs[0x17] == (res << 4 | 1) && s.regs[0x18] & 0x70 == mode
                    })
                };
                let (Some(s), Some(s0)) = (find(res), find(0)) else {
                    continue;
                };
                let range = s.start + TRANSIENT..s.start + s.len;
                let range0 = s0.start + TRANSIENT..s0.start + s0.len;
                let (r, m) = (&reference[range.clone()], &run.output[range]);
                let (pr, pm) = (
                    peak(r, &reference[range0.clone()]),
                    peak(m, &run.output[range0]),
                );
                let (p, d) = proposed(r, m);
                println!(
                    "{mode:#04x} {res:>3} {fc:>4} | {pr:>8.0} {pm:>8.0} {:>+6.2} | {:.3} {p:.3}",
                    (pm / pr).log2(),
                    log_psd_db(&[(r, m)])
                );
                if mode == 0x10 && res == 15 && fc == 384 {
                    let hz = f64::from(PAL) / 8192.0;
                    let row: Vec<String> = d.iter().enumerate().step_by(4).map(|(k, d)| format!("{:.0}:{d:+.1}", (k + 1) as f64 * hz)).collect();
                    println!("  diff dB (ref-model): {}", row.join(" "));
                }
            }
        }
    }
}
