//! PROTOTYPE (issue 108), throwaway: the LP peak at low FC and resonance 15, sidra (this
//! branch's fitted.rs) against the oracle, and what the filter loss sees of it.
//! Run: cargo test --release -p xtask --test proto108 -- --ignored --nocapture

use std::path::Path;

use rustfft::{FftPlanner, num_complex::Complex};
use sidra_sid::registry::{Board, Params};
use sidra_sid::{BoardKind, Model};
use xtask::fit::loss::log_psd_db;
use xtask::fit::{CACHE_DIR, Group, PAL, Segment, Stimulus, capture, harness, simulate, stimuli};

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

/// Amplitude of `x` at `f` Hz (Hann-windowed single-bin DFT).
fn amplitude(x: &[f64], f: f64) -> f64 {
    let n = x.len();
    let w = 2.0 * std::f64::consts::PI * f / f64::from(PAL);
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let h = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos();
        re += v * h * (w * i as f64).cos();
        im -= v * h * (w * i as f64).sin();
    }
    (re * re + im * im).sqrt()
}

/// PROTOTYPE (issue 108, tone probe): a 110 Hz sawtooth through the LP at low FC; the filter's
/// response per harmonic (filtered over unfiltered, dB), oracle against this build's fitted.rs.
/// Also the current filter stimulus's noise loss, for ranking parameter sets on both.
#[test]
#[ignore]
fn proto108_tone() {
    use xtask::fit::Command::{Clock, Write};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut board = *Board::of(BoardKind::for_model(Model::Mos6581));
    board.highpass.value = std::env::var("HP").map_or(16.0, |s| s.parse().unwrap());
    let params = Params::of(Model::Mos6581);

    // Noise loss on the current filter stimulus.
    let noise = stimuli(Model::Mos6581, PAL)
        .into_iter()
        .find(|s| s.group == Group::Filter)
        .unwrap();
    let captured = capture(&harness, &noise, &cache).unwrap();
    let reference: Vec<f64> = captured.output.iter().map(|&v| f64::from(v)).collect();
    let run = simulate(params, &board, &noise);
    let blocks: Vec<_> = noise
        .segments()
        .iter()
        .skip(1)
        .filter(|s| s.len > TRANSIENT)
        .map(|s| {
            let range = s.start + TRANSIENT..s.start + s.len;
            (&reference[range.clone()], &run.output[range])
        })
        .collect();
    println!("noise loss (filter stimulus): {:.3}", log_psd_db(&blocks));
    for (name, r) in [("sweep", 0..816), ("dc-sink", 816..912), ("sustain8", 912..1020), ("sustain4", 1020..1128)] {
        println!("  {name}: {:.3} ({} blocks)", log_psd_db(&blocks[r.start.min(blocks.len())..r.end.min(blocks.len())]), blocks.len());
    }

    // Tone stimulus: saw at 110 Hz, 100 ms per setting.
    let freq: u16 = 1873;
    let f0 = f64::from(freq) * f64::from(PAL) / f64::from(1u32 << 24);
    let cycles = PAL / 10;
    let fcs = [320u16, 352, 384, 416, 448, 480, 512, 768];
    let mut commands = vec![Clock(PAL)];
    let fc = |c: &mut Vec<_>, fc: u16| {
        c.push(Write(0x15, (fc & 7) as u8));
        c.push(Write(0x16, (fc >> 3) as u8));
    };
    commands.extend([Write(0x00, freq as u8), Write(0x01, (freq >> 8) as u8), Write(0x05, 0)]);
    let mut labels = Vec::new();
    for sustain in [0xFu8, 0x8] {
        commands.extend([Write(0x06, sustain << 4), Write(0x04, 0x21), Write(0x18, 0x1F)]);
        commands.extend([Write(0x17, 0x00), Clock(cycles)]);
        labels.push((sustain, 0xFFu8, 0u16));
        for res in [0u8, 10, 15] {
            commands.push(Write(0x17, res << 4 | 1));
            for &f in &fcs {
                fc(&mut commands, f);
                commands.push(Clock(cycles));
                labels.push((sustain, res, f));
            }
        }
    }
    let tone = Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands };
    let captured = capture(&harness, &tone, &cache).unwrap();
    let reference: Vec<f64> = captured.output.iter().map(|&v| f64::from(v)).collect();
    let run = simulate(params, &board, &tone);
    let segments: Vec<_> = tone.segments().into_iter().skip(1).collect();
    let harmonics: Vec<f64> = (1..).map(|k| k as f64 * f0).take_while(|&f| f < 8000.0).collect();
    let skip = 20_000;
    let response = |x: &[f64], s: &Segment| -> Vec<f64> {
        let x = &x[s.start + skip..s.start + s.len];
        harmonics.iter().map(|&f| 20.0 * (amplitude(x, f) + 1e-9).log10()).collect()
    };
    let mut total = (0.0, 0usize);
    println!("sus res  fc | oracle_pk sidra_pk  Hz | offset_db rms_db");
    for (i, s) in segments.iter().enumerate() {
        let (sustain, res, f) = labels[i];
        if res == 0xFF {
            continue;
        }
        let base = segments[labels.iter().position(|l| l.0 == sustain && l.1 == 0xFF).unwrap()];
        let (r0, m0) = (response(&reference, &base), response(&run.output, &base));
        let (r, m) = (response(&reference, s), response(&run.output, s));
        let hr: Vec<f64> = r.iter().zip(&r0).map(|(a, b)| a - b).collect();
        let hm: Vec<f64> = m.iter().zip(&m0).map(|(a, b)| a - b).collect();
        let pk = |h: &[f64]| {
            let k = (0..h.len()).max_by(|&i, &j| h[i].total_cmp(&h[j])).unwrap();
            harmonics[k]
        };
        let d: Vec<f64> = hm.iter().zip(&hr).map(|(a, b)| a - b).collect();
        let offset = d.iter().sum::<f64>() / d.len() as f64;
        let rms = (d.iter().map(|d| (d - offset).powi(2)).sum::<f64>() / d.len() as f64).sqrt();
        total = (total.0 + rms, total.1 + 1);
        if res == 15 && (f == 384 || f == 448) {
            let row: Vec<String> = hr.iter().zip(&hm).zip(&harmonics).step_by(2).take(30).map(|((r, m), h)| format!("{h:.0}:{r:+.0}/{m:+.0}")).collect();
            println!("  H oracle/sidra: {}", row.join(" "));
        }
        println!(
            "{sustain:>3x} {res:>3} {f:>4} | {:>8.0} {:>8.0} {:>+5.0} | {offset:>+6.2} {rms:.2}",
            pk(&hr),
            pk(&hm),
            pk(&hm) - pk(&hr)
        );
    }
    println!("tone loss (mean rms_db): {:.3}", total.0 / total.1 as f64);
}

/// PROTOTYPE (issue 108, confirm): the fit's own filter scorer on the shipped parameters
/// (`Params::of`, i.e. after the whole chain), PAL and NTSC, against the header's loss.
#[test]
#[ignore]
fn proto108_shipped_filter_loss() {
    use xtask::fit::stage::{Candidate, Reference, score_filter};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let references: Vec<Reference> = [PAL, xtask::fit::NTSC]
        .into_iter()
        .flat_map(|clock| stimuli(Model::Mos6581, clock))
        .filter(|s| s.group == Group::Filter)
        .map(|stimulus| {
            let captured = capture(&harness, &stimulus, &cache).unwrap();
            Reference {
                output: captured.output.iter().map(|&v| f64::from(v)).collect(),
                osc3: captured.osc3,
                stimulus,
            }
        })
        .collect();
    let mut candidate = Candidate::initial(Model::Mos6581);
    candidate.params = *Params::of(Model::Mos6581);
    candidate.comparison_highpass = std::env::var("HP").unwrap().parse().unwrap();
    println!("shipped filter loss (fit scorer): {:.3}", score_filter(&candidate, &references));
}
