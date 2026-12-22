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

/// Hann-windowed, zero-padded power spectrum; returns (peak Hz in 150..6000, spectrum).
fn peak(x: &[f64]) -> f64 {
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
    let (lo, hi) = ((150.0 / hz(1)) as usize, (6000.0 / hz(1)) as usize);
    let smooth = |k: usize| p[k - half..=k + half].iter().sum::<f64>();
    let k = (lo..hi).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b))).unwrap();
    hz(k)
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
    println!("mode res fc  | oracle_hz sidra_hz octaves | loss_db");
    for mode in [0x10u8, 0x20] {
        for res in [15u8, 10] {
            for fc in [128u16, 256, 384, 512, 640, 768, 1024, 1536] {
                let Some(s) = segments.iter().find(|s| {
                    let f = u16::from(s.regs[0x15] & 7) | u16::from(s.regs[0x16]) << 3;
                    f == fc && s.regs[0x17] == (res << 4 | 1) && s.regs[0x18] & 0x70 == mode
                }) else {
                    continue;
                };
                let range = s.start + TRANSIENT..s.start + s.len;
                let (r, m) = (&reference[range.clone()], &run.output[range]);
                let (pr, pm) = (peak(r), peak(m));
                println!(
                    "{mode:#04x} {res:>3} {fc:>4} | {pr:>8.0} {pm:>8.0} {:>+6.2} | {:.3}",
                    (pm / pr).log2(),
                    log_psd_db(&[(r, m)])
                );
            }
        }
    }
}
