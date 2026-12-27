//! PROTOTYPE (issue 113 B), throwaway: replays a VICE-format dump (`<delta cycles> <reg> <value>`)
//! into sidra's chip, board and resampler, cycle for cycle, and writes a 48 kHz mono s16 WAV.
//! Run: DUMP=<file> OUT=<wav> cargo test --release -p xtask --test proto113 -- --ignored --nocapture

use sidra_machine::Sid as _;
use sidra_player::SidBank;
use sidra_sid::Model;

fn clock() -> u32 {
    std::env::var("CLOCK").map_or(985_248, |s| s.parse().unwrap())
}

#[test]
#[ignore]
fn proto113_replay() {
    let dump = std::fs::read_to_string(std::env::var("DUMP").unwrap()).unwrap();
    let out = std::env::var("OUT").unwrap();
    let seconds: u64 = std::env::var("SECONDS").map_or(60, |s| s.parse().unwrap());
    let mut bank = SidBank::new(&[Model::Mos6581]);
    bank.start_audio(clock(), 48_000);
    for v in std::env::var("MUTE").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
        bank.set_muted(0, v.parse().unwrap(), true);
    }
    let trace = std::env::var("TRACE").is_ok();
    let mut lines = Vec::new();
    let mut samples: Vec<i16> = Vec::new();
    let mut frames = vec![0.0f32; 1 << 16];
    let mut dither = sidra_player::Dither::new(0);
    let mut drain = |bank: &mut SidBank, samples: &mut Vec<i16>| loop {
        let n = bank.take_frames(&mut frames);
        samples.extend(frames[..2 * n].iter().step_by(2).map(|&x| dither.quantise(x)));
        if n == 0 {
            break;
        }
    };
    let mut cycle = 0u64;
    let end = seconds * u64::from(clock());
    for line in dump.lines() {
        let f: Vec<u64> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
        cycle += f[0];
        if cycle >= end {
            break;
        }
        bank.catch_up(cycle);
        if trace && f[1] < 7 {
            lines.push(format!("{cycle} {} {} wave={} env={}", f[1], f[2], bank.chip(0).waveform(0), bank.chip(0).envelope(0)));
        }
        bank.write(0, f[1] as u8, f[2] as u8);
        drain(&mut bank, &mut samples);
    }
    bank.catch_up(end);
    drain(&mut bank, &mut samples);
    let mut wav = Vec::new();
    let data = (samples.len() * 2) as u32;
    wav.extend(b"RIFF");
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(48_000u32.to_le_bytes());
    wav.extend(96_000u32.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    for s in samples {
        wav.extend(s.to_le_bytes());
    }
    std::fs::write(&out, wav).unwrap();
    if trace {
        std::fs::write(format!("{out}.trace"), lines.join("\n")).unwrap();
    }
}
