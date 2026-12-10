//! `sidra render TUNE -o FILE` (spec §3.13, §3.14): a 16-bit stereo WAV at 48 kHz with
//! seeded TPDF dither. The ROMs are synthetic: a rev 3 KERNAL whose RESET sets the stack and
//! ports and lands on the key-wait loop, with the IRQ entry the PSID driver uses.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A fresh scratch directory holding synthetic ROMs under the standard names and a PSID whose
/// init starts a sustained saw on voice 1 at full volume.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut kernal = vec![0; 0x2000];
    let mut put = |at: usize, bytes: &[u8]| kernal[at..at + bytes.len()].copy_from_slice(bytes);
    put(0x1F80, &[0x03]); // KERNAL revision 3
    put(0x05CD, &[0x4C, 0xCD, 0xE5]); // $E5CD: JMP $E5CD, the key-wait loop
    // $FCE2: LDX #$FF; TXS; LDA #$37; STA $01; LDA #$2F; STA $00; JMP $E5CD
    put(
        0x1CE2,
        &[
            0xA2, 0xFF, 0x9A, 0xA9, 0x37, 0x85, 0x01, 0xA9, 0x2F, 0x85, 0x00, 0x4C, 0xCD, 0xE5,
        ],
    );
    put(0x1E43, &[0x6C, 0x18, 0x03]); // NMI: JMP ($0318)
    put(0x1F48, &[0x48, 0x8A, 0x48, 0x98, 0x48, 0x6C, 0x14, 0x03]); // IRQ: push A, X, Y; JMP ($0314)
    put(0x1FFA, &[0x43, 0xFE, 0xE2, 0xFC, 0x48, 0xFF]);
    std::fs::write(dir.join("basic.901226-01.bin"), [0; 0x2000]).unwrap();
    std::fs::write(dir.join("kernal.901227-03.bin"), kernal).unwrap();
    std::fs::write(dir.join("characters.901225-01.bin"), [0; 0x1000]).unwrap();
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, 2),
        (0x06, 0x7C),
        (0x08, 0),
        (0x0A, 0x1000),
        (0x0C, 0x1014),
        (0x0E, 1),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b.extend([0x00, 0x10]); // load address
    for (reg, value) in [(0x18, 0x0F), (0x06, 0xF0), (0x01, 0x10), (0x04, 0x21)] {
        b.extend([0xA9, value, 0x8D, reg, 0xD4]); // LDA #value; STA $D4reg
    }
    b.extend([0x60, 0x60]); // init's RTS, then play: RTS
    std::fs::write(dir.join("saw.sid"), b).unwrap();
    dir
}

fn render(dir: &Path, tune: &str, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sidra"))
        .args(["render", dir.join(tune).to_str().unwrap(), "--roms"])
        .arg(dir)
        .args(extra)
        .env_remove("SIDRA_ROMS")
        .output()
        .unwrap()
}

fn succeeded(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The WAV's spec and samples.
fn wav(bytes: &[u8]) -> (hound::WavSpec, Vec<i16>) {
    let mut reader = hound::WavReader::new(Cursor::new(bytes)).unwrap();
    let samples = reader.samples::<i16>().map(Result::unwrap).collect();
    (reader.spec(), samples)
}

#[test]
fn render_writes_a_16_bit_stereo_48_khz_wav_of_the_duration_rounded_to_a_frame() {
    let dir = scratch("render-wav");
    let out = dir.join("out.wav");
    let output = render(
        &dir,
        "saw.sid",
        &["-o", out.to_str().unwrap(), "--duration", "0.100011"],
    );
    succeeded(&output);
    let (spec, samples) = wav(&std::fs::read(&out).unwrap());
    assert_eq!(
        spec,
        hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        }
    );
    assert_eq!(samples.len(), 2 * 4801);
    let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
    assert!(peak > 1000, "peak {peak}");
}

#[test]
fn a_zero_duration_writes_a_wav_with_no_frames() {
    let dir = scratch("render-empty");
    let out = dir.join("out.wav");
    succeeded(&render(
        &dir,
        "saw.sid",
        &["-o", out.to_str().unwrap(), "--duration", "0"],
    ));
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(bytes.len(), 44);
    assert_eq!(wav(&bytes).1, []);
}

#[test]
fn renders_are_byte_identical_and_dash_writes_the_same_wav_to_stdout() {
    let dir = scratch("render-stdout");
    let out = dir.join("out.wav");
    succeeded(&render(
        &dir,
        "saw.sid",
        &["-o", out.to_str().unwrap(), "--duration", "0.05"],
    ));
    let output = render(&dir, "saw.sid", &["-o", "-", "--duration", "0.05"]);
    succeeded(&output);
    assert_eq!(output.stdout, std::fs::read(&out).unwrap());
}

#[test]
fn an_invalid_tune_or_missing_roms_exit_with_invalid_input() {
    let dir = scratch("render-invalid");
    std::fs::write(dir.join("bad.sid"), b"PSID").unwrap();
    let out = dir.join("out.wav");
    let output = render(&dir, "bad.sid", &["-o", out.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(3));
    std::fs::remove_file(dir.join("kernal.901227-03.bin")).unwrap();
    let output = render(&dir, "saw.sid", &["-o", out.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(3));
    assert!(!out.exists());
}

#[test]
#[ignore = "renders 3 minutes of audio (run with --release)"]
fn render_defaults_to_three_minutes() {
    let dir = scratch("render-default");
    let out = dir.join("out.wav");
    succeeded(&render(&dir, "saw.sid", &["-o", out.to_str().unwrap()]));
    let (_, samples) = wav(&std::fs::read(&out).unwrap());
    assert_eq!(samples.len(), 2 * 180 * 48_000);
}

#[test]
fn mono_writes_one_channel_and_mute_silences_a_voice() {
    let dir = scratch("render-mono-mute");
    let rms = |samples: &[i16]| {
        let tail = &samples[samples.len() / 2..];
        (tail.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / tail.len() as f64).sqrt()
    };
    for (extra, loud) in [(&[][..], true), (&["--mute", "1"][..], false)] {
        let out = dir.join("out.wav");
        let args = [
            &["-o", out.to_str().unwrap(), "--duration", "0.1", "--mono"],
            extra,
        ]
        .concat();
        succeeded(&render(&dir, "saw.sid", &args));

        let (spec, samples) = wav(&std::fs::read(&out).unwrap());
        assert_eq!((spec.channels, samples.len()), (1, 4800));
        // The saw is near full scale; a muted voice leaves only the dither.
        assert_eq!(
            rms(&samples) > 1000.0,
            loud,
            "{extra:?}: rms {}",
            rms(&samples)
        );
    }
}

#[test]
fn muting_a_voice_the_tune_lacks_is_a_usage_error() {
    let dir = scratch("render-mute-range");
    let out = dir.join("out.wav");
    for voice in ["0", "4"] {
        let output = render(
            &dir,
            "saw.sid",
            &["-o", out.to_str().unwrap(), "--mute", voice],
        );
        assert_eq!(output.status.code(), Some(2), "--mute {voice}");
    }
}

#[test]
fn clock_picks_the_video_standard_and_so_the_pitch() {
    let dir = scratch("render-clock");
    // The saw's frequency register is $1000, so it runs at 4096 · clock / 2^24 Hz: 240.5 Hz on
    // PAL (985 248 Hz) and 249.7 Hz on NTSC (1 022 727 Hz). The header names no clock.
    let pitch = |extra: &[&str]| {
        let out = dir.join("out.wav");
        let args = [
            &["-o", out.to_str().unwrap(), "--duration", "1", "--mono"][..],
            extra,
        ]
        .concat();
        succeeded(&render(&dir, "saw.sid", &args));
        let (_, samples) = wav(&std::fs::read(&out).unwrap());
        // The saw ramps up through zero once per period.
        let rises = samples.windows(2).filter(|w| w[0] < 0 && w[1] >= 0);
        rises.count()
    };
    let near = |n: usize, hz: usize| n.abs_diff(hz) <= 2;
    let (default, pal, ntsc) = (
        pitch(&[]),
        pitch(&["--clock", "pal"]),
        pitch(&["--clock", "ntsc"]),
    );
    assert!(
        near(default, 240) && near(pal, 240) && near(ntsc, 250),
        "{default} {pal} {ntsc}"
    );
    let out = dir.join("out.wav");
    let output = render(
        &dir,
        "saw.sid",
        &["-o", out.to_str().unwrap(), "--clock", "secam"],
    );
    assert_eq!(output.status.code(), Some(2));
}
