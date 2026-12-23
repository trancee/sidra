//! PROTOTYPE (issue 110, branch `proto/110-attribution`): scores the compiled 6581 parameters on a
//! low-FC, high-resonance low-pass noise sweep against reSIDfp, and dumps both outputs as f32
//! for `prototype/110-attribution/probe.py`. Run per build with `PROBE_BUILD=<name>`.

use std::io::Write;

use sidra_sid::Model;
use sidra_sid::registry::{self, Params};
use xtask::fit::{Command, Group, PAL, Stimulus, capture, harness, loss, render, simulate, CACHE_DIR};

pub const RESONANCES: [u8; 3] = [15, 12, 8];
pub const CUTOFFS: [u16; 18] = [0, 32, 64, 96, 128, 160, 192, 256, 320, 384, 512, 640, 768, 1024, 1280, 1536, 1792, 2047];
const SEGMENT_MS: u64 = 100;
const TRANSIENT: usize = 4096;

fn stimulus() -> Stimulus {
    let ms = |n: u64| Command::Clock((u64::from(PAL) * n / 1000) as u32);
    let mut commands = vec![ms(1000)];
    for (reg, value) in [(0x05, 0x00), (0x06, 0xF0), (0x00, 0xFF), (0x01, 0xFF), (0x04, 0x81), (0x18, 0x1F)] {
        commands.push(Command::Write(reg, value));
    }
    for res in RESONANCES {
        commands.push(Command::Write(0x17, res << 4 | 0x01));
        for fc in CUTOFFS {
            commands.push(Command::Write(0x15, (fc & 7) as u8));
            commands.push(Command::Write(0x16, (fc >> 3) as u8));
            commands.push(ms(SEGMENT_MS));
        }
    }
    Stimulus { group: Group::Filter, model: Model::Mos6581, clock: PAL, commands }
}

fn dump(path: &std::path::Path, samples: &[f64]) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    for &s in samples {
        f.write_all(&(s as f32).to_le_bytes()).unwrap();
    }
}

#[test]
#[ignore = "prototype probe; needs the fit-oracle harness"]
fn probe() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let build = std::env::var("PROBE_BUILD").unwrap_or_else(|_| "current".into());
    let stimulus = stimulus();
    let reference = capture(&harness(root).unwrap(), &stimulus, &root.join(CACHE_DIR)).unwrap();
    let text = std::fs::read_to_string(root.join("crates/sidra-sid/src/params/fitted.rs")).unwrap();
    let mut board = *registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    board.highpass.value = render::recorded_highpass(&text).unwrap();
    let run = simulate(Params::of(Model::Mos6581), &board, &stimulus);
    let reference: Vec<f64> = reference.output.iter().map(|&v| f64::from(v)).collect();
    let blocks: Vec<_> = stimulus
        .segments()
        .iter()
        .skip(1)
        .map(|s| (&reference[s.start + TRANSIENT..s.start + s.len], &run.output[s.start + TRANSIENT..s.start + s.len]))
        .collect();
    println!("probe {build}: existing log_psd_db {:.3}", loss::log_psd_db(&blocks));
    let out = root.join(".cache/proto110");
    std::fs::create_dir_all(&out).unwrap();
    dump(&out.join("reference.f32"), &reference);
    dump(&out.join(format!("{build}.f32")), &run.output);
}

/// The fit's own filter references, scored per mode × resonance band with the existing loss.
#[test]
#[ignore = "prototype probe; needs the fit-oracle harness"]
fn fit_filter_split() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let build = std::env::var("PROBE_BUILD").unwrap_or_else(|_| "current".into());
    let text = std::fs::read_to_string(root.join("crates/sidra-sid/src/params/fitted.rs")).unwrap();
    let mut board = *registry::Board::of(sidra_sid::BoardKind::for_model(Model::Mos6581));
    board.highpass.value = render::recorded_highpass(&text).unwrap();
    let harness = harness(root).unwrap();
    let mut groups: Vec<(String, Vec<(Vec<f64>, Vec<f64>)>)> = Vec::new();
    for clock in [PAL, xtask::fit::NTSC] {
        let stimulus = xtask::fit::stimuli(Model::Mos6581, clock).into_iter().find(|s| s.group == Group::Filter).unwrap();
        let reference = capture(&harness, &stimulus, &root.join(CACHE_DIR)).unwrap();
        let run = simulate(Params::of(Model::Mos6581), &board, &stimulus);
        for s in stimulus.segments().iter().skip(1).filter(|s| s.len > 2048) {
            let mode = match s.regs[0x18] & 0x70 { 0x10 => "LP", 0x20 => "BP", 0x40 => "HP", _ => "--" };
            let res = s.regs[0x17] >> 4;
            let band = if res >= 12 { "r12-15" } else if res >= 6 { "r6-11" } else { "r0-5" };
            let voices = if s.regs[0x17] & 7 == 7 { "dc" } else { "v1" };
            let key = format!("{mode} {band} {voices}");
            let range = s.start + 2048..s.start + s.len;
            let pair = (reference.output[range.clone()].iter().map(|&v| f64::from(v)).collect(), run.output[range].to_vec());
            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => g.1.push(pair),
                None => groups.push((key, vec![pair])),
            }
        }
    }
    let all: Vec<_> = groups.iter().flat_map(|g| g.1.iter().map(|(r, m)| (&r[..], &m[..]))).collect();
    print!("split {build}: all {:.3}", loss::log_psd_db(&all));
    for (key, pairs) in &groups {
        let blocks: Vec<_> = pairs.iter().map(|(r, m)| (&r[..], &m[..])).collect();
        print!(" | {key} {:.3} (n={})", loss::log_psd_db(&blocks), blocks.len());
    }
    println!();
}
