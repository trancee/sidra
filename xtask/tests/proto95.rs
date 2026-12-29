//! PROTOTYPE (proto/95-chain): how the filter losses respond to the DC operating point.

use sidra_sid::Model;
use sidra_sid::registry::{Filter, MIXER_REFERENCE, Params};
use xtask::fit::stage::{Candidate, Reference, proto_psd};
use xtask::fit::{CACHE_DIR, NTSC, PAL, Segment, capture, harness, stimuli};

fn references(root: &std::path::Path) -> Vec<Reference> {
    let harness = harness(root).unwrap();
    let cache = root.join(CACHE_DIR);
    let mut out = Vec::new();
    for clock in [PAL, NTSC] {
        for stimulus in stimuli(Model::Mos6581, clock) {
            let c = capture(&harness, &stimulus, &cache).unwrap();
            out.push(Reference {
                output: c.output.iter().map(|&v| f64::from(v)).collect(),
                osc3: c.osc3,
                env3: c.env3,
                stimulus,
            });
        }
    }
    out
}

fn full(s: &Segment) -> bool {
    s.regs[0x06] >> 4 == 0xF
}

fn high(s: &Segment) -> bool {
    s.regs[0x17] >> 4 >= 12 && s.regs[0x18] & 0x70 == 0x10 && full(s)
}

fn report(name: &str, c: &Candidate, refs: &[Reference]) {
    let all = proto_psd(c, refs, |_| true);
    let f = proto_psd(c, refs, full);
    let l = proto_psd(c, refs, |s| !full(s));
    let h = proto_psd(c, refs, high);
    println!("{name:28} all {all:.3}  full {f:.3}  steps {l:.3}  highres {h:.3}");
}

#[test]
#[ignore]
fn proto_segments_by_level() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let refs = references(root);
    let text = std::fs::read_to_string(root.join(xtask::fit::render::FITTED_RS)).unwrap();
    let mut base = Candidate::initial(Model::Mos6581);
    base.params = *Params::of(Model::Mos6581);
    base.comparison_highpass = xtask::fit::render::recorded_highpass(&text).unwrap();
    let rows = xtask::fit::stage::proto_segments(&base, &refs);
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<(u8, u8, u8), Vec<(u16, f64, f64)>> = BTreeMap::new();
    for (sus, mode, res, fc, level, shape) in rows {
        groups.entry((sus, mode, res)).or_default().push((fc, level, shape));
    }
    for ((sus, mode, res), v) in groups {
        if sus == 0xF && ![0, 8, 12, 15].contains(&res) {
            continue;
        }
        let ml = v.iter().map(|x| x.1).sum::<f64>() / v.len() as f64;
        let ms = v.iter().map(|x| x.2).sum::<f64>() / v.len() as f64;
        let detail: Vec<_> = v
            .iter()
            .filter(|x| [64, 256, 1024].contains(&x.0))
            .map(|x| format!("fc{}:{:+.1}/{:.1}", x.0, x.1, x.2))
            .collect();
        println!(
            "sus {sus:X} mode {mode:02X} res {res:2} n {:3}  level {ml:+.2} dB  shape {ms:.2}  {}",
            v.len(),
            detail.join(" ")
        );
    }
}

#[test]
#[ignore]
fn proto_sensitivity() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let refs = references(root);
    let text = std::fs::read_to_string(root.join(xtask::fit::render::FITTED_RS)).unwrap();
    let mut base = Candidate::initial(Model::Mos6581);
    base.params = *Params::of(Model::Mos6581);
    base.comparison_highpass = xtask::fit::render::recorded_highpass(&text).unwrap();
    report("committed", &base, &refs);
    let die = |c: &mut Candidate| match &mut c.params.filter {
        Filter::Die(d) => d as *mut sidra_sid::registry::DieFilter,
        _ => unreachable!(),
    };
    for dv in [-0.3, -0.1, 0.1, 0.3] {
        let mut c = base;
        let d = unsafe { &mut *die(&mut c) };
        for m in d.mixer.value.iter_mut() {
            m.centre += dv;
        }
        report(&format!("mixer centre {dv:+}"), &c, &refs);
    }
    for dv in [-0.3, -0.1, 0.1, 0.3] {
        let mut c = base;
        c.params.voice_volts.value.zero += dv;
        report(&format!("voice zero {dv:+}"), &c, &refs);
    }
    for dv in [-0.2, 0.2] {
        let mut c = base;
        let d = unsafe { &mut *die(&mut c) };
        d.snake_pinch.value += dv;
        report(&format!("snake pinch {dv:+}"), &c, &refs);
    }
    for k in [0.5, 2.0] {
        let mut c = base;
        let d = unsafe { &mut *die(&mut c) };
        d.resistors.value.mode *= k;
        report(&format!("mode resistor x{k}"), &c, &refs);
    }
    let _ = MIXER_REFERENCE;
}

#[test]
#[ignore]
fn proto_dump() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let refs = references(root);
    let text = std::fs::read_to_string(root.join(xtask::fit::render::FITTED_RS)).unwrap();
    let mut base = Candidate::initial(Model::Mos6581);
    base.params = *Params::of(Model::Mos6581);
    base.comparison_highpass = xtask::fit::render::recorded_highpass(&text).unwrap();
    xtask::fit::stage::proto_dump(&base, &refs, "/tmp/p95/seg");
}

#[test]
#[ignore]
fn proto_quantized() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let refs = references(root);
    let text = std::fs::read_to_string(root.join(xtask::fit::render::FITTED_RS)).unwrap();
    let mut c = Candidate::initial(Model::Mos6581);
    c.params = *Params::of(Model::Mos6581);
    c.comparison_highpass = xtask::fit::render::recorded_highpass(&text).unwrap();
    let g = sidra_sid::params::fitted::OUTPUT_GAIN.value;
    use xtask::fit::stage::proto_psd_q as q;
    println!("float  all {:.3} full {:.3} steps {:.3} high {:.3}", proto_psd(&c, &refs, |_| true), proto_psd(&c, &refs, full), proto_psd(&c, &refs, |s| !full(s)), proto_psd(&c, &refs, high));
    println!("round  all {:.3} full {:.3} steps {:.3} high {:.3}", q(&c, &refs, g, |_| true), q(&c, &refs, g, full), q(&c, &refs, g, |s| !full(s)), q(&c, &refs, g, high));
}

#[test]
#[ignore]
fn proto_floor_probe() {
    use xtask::fit::{Command::*, Group, Stimulus};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let ms = |n: u32| Clock(PAL / 1000 * n);
    let mut c = vec![Write(0x18, 0x1F), Write(0x00, 0xFF), Write(0x01, 0xFF), Write(0x05, 0x00), Write(0x06, 0x00), ms(200)];
    let mut names = vec!["settle".to_string()];
    let fc = |v: u16| [Write(0x15, (v & 7) as u8), Write(0x16, (v >> 3) as u8)];
    // silent: no waveform, routed into LP
    for (label, ctrl) in [("silent", 0x00u8), ("noise-ungated", 0x80)] {
        c.push(Write(0x04, ctrl));
        c.push(Write(0x17, 0x01));
        c.extend(fc(256));
        c.push(ms(80));
        names.push(format!("{label}-lp256"));
    }
    for sus in [0u8, 2, 0xF] {
        c.push(Write(0x04, 0x80));
        c.push(ms(50));
        c.push(Write(0x06, sus << 4));
        c.push(Write(0x04, 0x81));
        c.push(ms(100));
        names.push(format!("s{sus:X}-release"));
        names.push(format!("s{sus:X}-settle"));
        for (route, f) in [("lp64", Some(64u16)), ("lp256", Some(256)), ("direct", None)] {
            match f {
                Some(v) => {
                    c.push(Write(0x17, 0x01));
                    c.extend(fc(v));
                }
                None => c.push(Write(0x17, 0x00)),
            }
            c.push(ms(80));
            names.push(format!("s{sus:X}-{route}"));
        }
    }
    let stimulus = Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands: c };
    let cap = capture(&harness(root).unwrap(), &stimulus, &root.join(CACHE_DIR)).unwrap();
    let params = *Params::of(Model::Mos6581);
    let board = Candidate::initial(Model::Mos6581).board;
    let run = xtask::fit::simulate(&params, &board, &stimulus);
    let g = sidra_sid::params::fitted::OUTPUT_GAIN.value;
    assert_eq!(stimulus.segments().len(), names.len());
    for (s, name) in stimulus.segments().iter().zip(&names) {
        let r = s.start + 4096..s.start + s.len;
        let x: Vec<u8> = cap.output[r.clone()].iter().flat_map(|&v| f64::from(v).to_le_bytes()).collect();
        std::fs::write(format!("/tmp/p95/probe-{name}.f64"), x).unwrap();
        let y: Vec<u8> = run.output[r].iter().flat_map(|&v| (v * g).round().to_le_bytes()).collect();
        std::fs::write(format!("/tmp/p95/sidra-{name}.f64"), y).unwrap();
    }
}
