//! PROTOTYPE (issue 114), throwaway: can any 6581 filter parameter set place the LP res-15
//! resonance where the oracle does at FC 512–768 (Wizball), and what does it cost the filter
//! loss and the high-resonance guard? Parameters override via env (see `apply`).
//! Run: cargo test --release -p xtask --test proto114 -- --ignored --nocapture

use std::path::Path;
use std::sync::atomic::AtomicBool;

use sidra_sid::Model;
use sidra_sid::registry::{Filter, Params};
use xtask::fit::Command::{Clock, Write};
use xtask::fit::stage::{Candidate, Reference, high_resonance_loss, shipped_losses};
use xtask::fit::{CACHE_DIR, Group, NTSC, PAL, Segment, Stimulus, capture, harness, simulate, stimuli};

fn env(name: &str) -> Option<f64> {
    std::env::var(name).ok().map(|s| s.parse().unwrap())
}

/// Overrides from env; each prints when used.
fn apply(params: &mut Params) {
    let Filter::Die(d) = &mut params.filter else { panic!("6581 die filter") };
    let mut set = |name: &str, field: &mut f64| {
        if let Some(v) = env(name) {
            eprintln!("override {name} {} -> {v}", *field);
            *field = v;
        }
    };
    set("FC_VOLTS", &mut d.fc_volts.value);
    set("FC_CEIL", &mut d.fc_ceiling.value);
    set("VT", &mut d.vcr.value.vt);
    set("KP", &mut d.vcr.value.kp);
    set("N", &mut d.vcr.value.n);
    set("THETA", &mut d.vcr.value.theta);
    set("AMP_GAIN", &mut d.filter_amp.value.gain);
    set("AMP_CENTRE", &mut d.filter_amp.value.centre);
    set("AMP_SWING", &mut d.filter_amp.value.swing);
    set("RES_FB", &mut d.res_feedback.value);
    set("RES_SLOPE", &mut d.res_slope.value);
    set("TAU", &mut d.opamp_tau.value);
    set("VOICE_R", &mut d.voice_resistor.value);
    set("CAP", &mut d.cap.value);
    set("FC_2R", &mut d.fc_dac.value.two_r);
    set("HP_RES", &mut d.resistors.value.hp_res);
    set("HP_FB", &mut d.resistors.value.hp_feedback);
    set("HP_LP", &mut d.resistors.value.hp_lp);
    set("BP_LEAK", &mut d.resistors.value.bp_leak);
    set("LP_LEAK", &mut d.resistors.value.lp_leak);
    for (name, a) in [("LEAK_VG", &sidra_sid::proto::LEAK_VG), ("LEAK_KP", &sidra_sid::proto::LEAK_KP), ("INT_CENTRE", &sidra_sid::proto::INT_CENTRE), ("INT_GAIN", &sidra_sid::proto::INT_GAIN), ("INT_SWING", &sidra_sid::proto::INT_SWING), ("GATE_VX", &sidra_sid::proto::GATE_VX)] {
        if let Some(v) = env(name) {
            eprintln!("override {name} {v}");
            sidra_sid::proto::set(a, v);
        }
    }
    if let Some(w) = env("GATE_W") {
        eprintln!("override GATE_W {w}");
        let r = &mut d.resistors.value;
        for gate in [&mut r.bp_gate, &mut r.lp_gate] {
            let sum = gate.0 + gate.1;
            *gate = (w * sum, (1.0 - w) * sum);
        }
    }
    for (i, r) in d.resistors.value.res.iter_mut().enumerate() {
        if let Some(v) = env("RES_SCALE") {
            if i == 0 {
                eprintln!("override RES_SCALE x{v}");
            }
            *r *= v;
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

#[test]
#[ignore]
fn proto114_lp_res15() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut candidate = Candidate::initial(Model::Mos6581);
    candidate.params = *Params::of(Model::Mos6581);
    let text = std::fs::read_to_string(root.join("crates/sidra-sid/src/params/fitted.rs")).unwrap();
    candidate.comparison_highpass = xtask::fit::render::recorded_highpass(&text).unwrap();
    apply(&mut candidate.params);

    // Tone: 110 Hz sawtooth, 100 ms per setting, LP, sustain F; RES 0 and 15 over FC.
    let freq: u16 = 1873;
    let f0 = f64::from(freq) * f64::from(PAL) / f64::from(1u32 << 24);
    let cycles = PAL / 10;
    let fcs: Vec<u16> = (2..=10).map(|k| k * 128).collect();
    let mut commands = vec![Clock(PAL)];
    commands.extend([Write(0x00, freq as u8), Write(0x01, (freq >> 8) as u8), Write(0x05, 0)]);
    commands.extend([Write(0x06, (env("SUSTAIN").unwrap_or(15.0) as u8) << 4), Write(0x04, 0x21), Write(0x18, 0x1F)]);
    commands.extend([Write(0x17, 0x00), Clock(cycles)]);
    let mut labels = vec![(0xFFu8, 0u16)];
    for res in [0u8, 15] {
        commands.push(Write(0x17, res << 4 | 1));
        for &f in &fcs {
            commands.push(Write(0x15, (f & 7) as u8));
            commands.push(Write(0x16, (f >> 3) as u8));
            commands.push(Clock(cycles));
            labels.push((res, f));
        }
    }
    let tone = Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands };
    let captured = capture(&harness, &tone, &cache).unwrap();
    let reference: Vec<f64> = captured.output.iter().map(|&v| f64::from(v)).collect();
    let run = simulate(&candidate.params, &candidate.board, &tone);
    let segments: Vec<Segment> = tone.segments().into_iter().skip(1).collect();
    let harmonics: Vec<f64> = (1..).map(|k| k as f64 * f0).take_while(|&f| f < 12_000.0).collect();
    let skip = 20_000;
    let response = |x: &[f64], s: &Segment| -> Vec<f64> {
        let x = &x[s.start + skip..s.start + s.len];
        harmonics.iter().map(|&f| 20.0 * (amplitude(x, f) + 1e-9).log10()).collect()
    };
    let (r0, m0) = (response(&reference, &segments[0]), response(&run.output, &segments[0]));
    let peak = |h: &[f64]| {
        let k = (0..h.len()).max_by(|&i, &j| h[i].total_cmp(&h[j])).unwrap();
        (harmonics[k], h[k])
    };
    let (mut oct, mut rms15, mut gain15, mut n15, mut rms0) = (0.0, 0.0, 0.0, 0, 0.0);
    println!("res   fc | oracle_pk gain | sidra_pk gain | oct    dgain | rms_db");
    for (i, s) in segments.iter().enumerate().skip(1) {
        let (res, f) = labels[i];
        let hr: Vec<f64> = response(&reference, s).iter().zip(&r0).map(|(a, b)| a - b).collect();
        let hm: Vec<f64> = response(&run.output, s).iter().zip(&m0).map(|(a, b)| a - b).collect();
        let d: Vec<f64> = hm.iter().zip(&hr).map(|(a, b)| a - b).collect();
        let offset = d.iter().sum::<f64>() / d.len() as f64;
        let rms = (d.iter().map(|d| (d - offset).powi(2)).sum::<f64>() / d.len() as f64).sqrt();
        let ((pr, gr), (pm, gm)) = (peak(&hr), peak(&hm));
        let o = (pm / pr).log2();
        if res == 15 {
            oct += o.abs();
            rms15 += rms;
            gain15 += (gm - gr).abs();
            n15 += 1;
        } else {
            rms0 += rms;
        }
        if res == 15 && (f == 640 || f == 384) {
            let row: Vec<String> = hr.iter().zip(&hm).zip(&harmonics).step_by(3).map(|((r, m), h)| format!("{:.1}k:{r:+.0}/{m:+.0}", h / 1000.0)).collect();
            println!("  oracle/sidra dB: {}", row.join(" "));
        }
        println!("{res:>3} {f:>4} | {pr:>6.0} {gr:>+5.1} | {pm:>6.0} {gm:>+5.1} | {o:>+5.2} {:>+5.1} | {rms:.2}", gm - gr);
    }
    let n = f64::from(n15);
    println!("SUMMARY tone res15: mean|oct| {:.3}  mean|dgain| {:.2}  mean rms_db {:.2}  res0 rms_db {:.2}", oct / n, gain15 / n, rms15 / n, rms0 / n);

    if std::env::var("NOISE").is_ok() {
        let mut references = Vec::new();
        for clock in [PAL, NTSC] {
            for stimulus in stimuli(Model::Mos6581, clock) {
                let captured = capture(&harness, &stimulus, &cache).unwrap();
                references.push(Reference {
                    output: captured.output.iter().map(|&v| f64::from(v)).collect(),
                    osc3: captured.osc3,
                    env3: captured.env3,
                    stimulus,
                });
            }
        }
        let cancel = AtomicBool::new(false);
        let losses = shipped_losses(&candidate, &references, &cancel).unwrap();
        let high = high_resonance_loss(&candidate, &references, &cancel).unwrap();
        println!("SUMMARY noise: losses {losses:.3?}  high-res LP {high:.3} (guard 1.740)");
    }
}

/// Level map: the transfer (filtered over unfiltered, per harmonic) by mode, RES, FC and sustain,
/// for the oracle and sidra: where does the oracle's response change with input level?
#[test]
#[ignore]
fn proto114_level_map() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut params = *Params::of(Model::Mos6581);
    apply(&mut params);
    let board = Candidate::initial(Model::Mos6581).board;
    let freq: u16 = 1873;
    let f0 = f64::from(freq) * f64::from(PAL) / f64::from(1u32 << 24);
    let harmonics: Vec<f64> = (1..).map(|k| k as f64 * f0).take_while(|&f| f < 12_000.0).collect();
    let cycles = PAL / 10;
    let skip = 20_000;
    let modes = [(0x10u8, "LP"), (0x20, "BP"), (0x40, "HP")];
    let quick = std::env::var("LM_QUICK").is_ok();
    let fcs: &[u16] = if quick { &[256, 384, 640] } else { &[256, 384, 640, 1024] };
    println!("mode res   fc sus | oracle_pk  gain  low | sidra_pk  gain  low | oct");
    for sustain in [4u8, 8, 15] {
        let mut commands = vec![Clock(PAL)];
        commands.extend([Write(0x00, freq as u8), Write(0x01, (freq >> 8) as u8), Write(0x05, 0)]);
        commands.extend([Write(0x06, sustain << 4), Write(0x04, 0x21), Write(0x17, 0), Write(0x18, 0x0F), Clock(cycles)]);
        let mut labels = vec![];
        for &(mode, name) in &modes {
            for res in [0u8, 15] {
                if quick && res == 0 && name != "BP" {
                    continue;
                }
                for &f in fcs {
                    commands.extend([Write(0x18, mode | 0x0F), Write(0x17, res << 4 | 1)]);
                    commands.extend([Write(0x15, (f & 7) as u8), Write(0x16, (f >> 3) as u8), Clock(cycles)]);
                    labels.push((name, res, f));
                }
            }
        }
        let stimulus = Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands };
        let reference: Vec<f64> = capture(&harness, &stimulus, &cache).unwrap().output.iter().map(|&v| f64::from(v)).collect();
        let run = simulate(&params, &board, &stimulus);
        let segments: Vec<Segment> = stimulus.segments().into_iter().skip(1).collect();
        let response = |x: &[f64], s: &Segment| -> Vec<f64> {
            let x = &x[s.start + skip..s.start + s.len];
            harmonics.iter().map(|&f| 20.0 * (amplitude(x, f) + 1e-9).log10()).collect()
        };
        let (dr, dm) = (response(&reference, &segments[0]), response(&run.output, &segments[0]));
        let peak = |h: &[f64]| {
            let k = (0..h.len()).max_by(|&i, &j| h[i].total_cmp(&h[j])).unwrap();
            (harmonics[k], h[k])
        };
        for (s, &(name, res, f)) in segments.iter().skip(1).zip(&labels) {
            let hr: Vec<f64> = response(&reference, s).iter().zip(&dr).map(|(a, b)| a - b).collect();
            let hm: Vec<f64> = response(&run.output, s).iter().zip(&dm).map(|(a, b)| a - b).collect();
            let ((pr, gr), (pm, gm)) = (peak(&hr), peak(&hm));
            println!("{name:>4} {res:>3} {f:>4} {sustain:>3} | {pr:>8.0} {gr:>+5.1} {:>+5.1} | {pm:>8.0} {gm:>+5.1} {:>+5.1} | {:+.2}", hr[0], hm[0], (pm / pr).log2());
        }
    }
}

/// Swing analysis: the BP integrator's node swings and mean small-signal VCR conductance at
/// BP RES 0, per FC and sustain (sidra only).
#[test]
#[ignore]
fn proto114_swing() {
    use sidra_sid::proto::{self, TRACE, get};
    let mut params = *Params::of(Model::Mos6581);
    apply(&mut params);
    let board = Candidate::initial(Model::Mos6581).board;
    proto::set(&proto::TRACE_ON, 1.0);
    let freq: u16 = 1873;
    println!(" fc sus |  n      mean_g(uS) | vin min..max | vx min..max | vp-vx min..max | mean vin vx vp-vx");
    for fc in [256u16, 384, 640] {
        for sustain in [0u8, 4, 8, 15] {
            let mut commands = vec![Clock(PAL)];
            commands.extend([Write(0x00, freq as u8), Write(0x01, (freq >> 8) as u8), Write(0x05, 0)]);
            commands.extend([Write(0x06, sustain << 4), Write(0x04, 0x21), Write(0x18, 0x2F), Write(0x17, 0x01)]);
            commands.extend([Write(0x15, (fc & 7) as u8), Write(0x16, (fc >> 3) as u8), Clock(PAL / 5)]);
            let stimulus = Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands };
            proto::reset(u64::from(PAL + PAL / 10));
            simulate(&params, &board, &stimulus);
            let t: Vec<f64> = TRACE.iter().map(get).collect();
            println!("{fc:>4} {sustain:>3} | {:>6} {:>10.3e} | {:.3}..{:.3} | {:.3}..{:.3} | {:.3}..{:.3} | {:.4} {:.4} {:+.4}", t[0], t[1] / t[0] * 1e6, t[2], t[3], t[4], t[5], t[6], t[7], t[8] / t[0], t[9] / t[0], t[10] / t[0]);
        }
    }
}

/// DC shift: the output's mean (relative to the sustain-0 mean of the same setting) by mode,
/// FC and sustain, for the oracle and sidra (each in its own units, normalised by its
/// sustain-F fundamental amplitude of the unfiltered voice).
#[test]
#[ignore]
fn proto114_dc_shift() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let harness = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut params = *Params::of(Model::Mos6581);
    apply(&mut params);
    let board = Candidate::initial(Model::Mos6581).board;
    let freq: u16 = 1873;
    let f0 = f64::from(freq) * f64::from(PAL) / f64::from(1u32 << 24);
    let cycles = PAL / 10;
    let skip = 20_000;
    let settings = [(0x0Fu8, 0u16, "direct"), (0x2F, 256, "BP"), (0x2F, 384, "BP"), (0x1F, 256, "LP"), (0x1F, 384, "LP")];
    let mut table: Vec<(String, Vec<(f64, f64)>)> = settings.iter().map(|s| (format!("{:>6} {:>4}", s.2, s.1), vec![])).collect();
    let mut scale = (1.0, 1.0);
    for sustain in [15u8, 0, 4, 8] {
        let mut commands = vec![Clock(PAL)];
        commands.extend([Write(0x00, freq as u8), Write(0x01, (freq >> 8) as u8), Write(0x05, 0)]);
        commands.extend([Write(0x06, sustain << 4), Write(0x04, 0x21), Clock(cycles)]);
        for &(mode, fc, _) in &settings {
            commands.extend([Write(0x18, mode), Write(0x17, if fc == 0 { 0 } else { 1 })]);
            commands.extend([Write(0x15, (fc & 7) as u8), Write(0x16, (fc >> 3) as u8), Clock(cycles * 2)]);
        }
        let stimulus = Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands };
        let reference: Vec<f64> = capture(&harness, &stimulus, &cache).unwrap().output.iter().map(|&v| f64::from(v)).collect();
        let run = simulate(&params, &board, &stimulus);
        let segments: Vec<Segment> = stimulus.segments().into_iter().skip(2).collect();
        let mean = |x: &[f64], s: &Segment| {
            let x = &x[s.start + skip..s.start + s.len];
            x.iter().sum::<f64>() / x.len() as f64
        };
        if sustain == 15 {
            let s = &segments[0];
            scale = (amplitude(&reference[s.start + skip..s.start + s.len], f0), amplitude(&run.output[s.start + skip..s.start + s.len], f0));
        }
        for (row, s) in table.iter_mut().zip(&segments) {
            row.1.push((mean(&reference, s) / scale.0 * 1e4, mean(&run.output, s) / scale.1 * 1e4));
        }
    }
    println!("setting       | oracle  s0→4→8→F (rel s0)        | sidra  s0→4→8→F (rel s0)");
    for (name, v) in &table {
        // v order: F, 0, 4, 8
        let o = [v[1].0, v[2].0, v[3].0, v[0].0];
        let m = [v[1].1, v[2].1, v[3].1, v[0].1];
        let f = |a: [f64; 4]| a.iter().map(|x| format!("{:+7.1}", x - a[0])).collect::<Vec<_>>().join(" ");
        println!("{name} | {} | {}", f(o), f(m));
    }
}
