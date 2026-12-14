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

#[test]
fn rate_and_format_set_the_wav_header_and_out_of_range_values_are_usage_errors() {
    let dir = scratch("render-rate-format");
    let out = dir.join("out.wav");
    for (rate, format, bits, sample_format) in [
        ("44100", "s24", 24, hound::SampleFormat::Int),
        ("8000", "f32", 32, hound::SampleFormat::Float),
        ("96000", "s16", 16, hound::SampleFormat::Int),
    ] {
        let args = ["-o", out.to_str().unwrap(), "--duration", "0.1"];
        let extra = ["--rate", rate, "--format", format];
        succeeded(&render(&dir, "saw.sid", &[&args[..], &extra].concat()));
        let reader = hound::WavReader::open(&out).unwrap();
        let rate: u32 = rate.parse().unwrap();
        assert_eq!(
            (reader.spec(), reader.duration()),
            (
                hound::WavSpec {
                    channels: 2,
                    sample_rate: rate,
                    bits_per_sample: bits,
                    sample_format,
                },
                rate / 10
            ),
            "{format}"
        );
    }
    for extra in [["--rate", "7999"], ["--rate", "96001"], ["--format", "s8"]] {
        let output = render(
            &dir,
            "saw.sid",
            &[&["-o", out.to_str().unwrap()][..], &extra].concat(),
        );
        assert_eq!(output.status.code(), Some(2), "{extra:?}");
    }
}

#[test]
fn s24_and_f32_carry_the_same_signal_as_s16() {
    let dir = scratch("render-format-signal");
    let out = dir.join("out.wav");
    let render_as = |format: &str| {
        let args = [
            "-o",
            out.to_str().unwrap(),
            "--duration",
            "0.05",
            "--format",
            format,
        ];
        succeeded(&render(&dir, "saw.sid", &args));
        let mut reader = hound::WavReader::open(&out).unwrap();
        match format {
            "f32" => reader
                .samples::<f32>()
                .map(|s| f64::from(s.unwrap()))
                .collect::<Vec<_>>(),
            "s24" => reader
                .samples::<i32>()
                .map(|s| f64::from(s.unwrap()) / 8_388_608.0)
                .collect(),
            _ => reader
                .samples::<i32>()
                .map(|s| f64::from(s.unwrap()) / 32_768.0)
                .collect(),
        }
    };
    let (s16, s24, f32) = (render_as("s16"), render_as("s24"), render_as("f32"));
    // f32 keeps the overshoot past full scale that the integer formats clip.
    let in_range = s16.iter().zip(&s24).zip(&f32).map(|((a, b), c)| (a, b, c));
    assert!(f32.iter().any(|x| x.abs() > 1.0));
    for (a, b, c) in in_range.filter(|&(_, _, c)| c.abs() < 0.99) {
        assert!(
            (a - c).abs() < 2.0 / 32_768.0 && (b - c).abs() < 1.0 / 8_388_608.0,
            "{a} {b} {c}"
        );
    }
}

#[test]
fn fade_appends_a_linear_fade_out_after_the_duration_and_is_off_by_default() {
    let dir = scratch("render-fade");
    let out = dir.join("out.wav");
    let rms = |samples: &[i16]| {
        (samples.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
    };
    let render_with = |extra: &[&str]| {
        let args = [
            &["-o", out.to_str().unwrap(), "--duration", "0.2", "--mono"][..],
            extra,
        ]
        .concat();
        succeeded(&render(&dir, "saw.sid", &args));
        wav(&std::fs::read(&out).unwrap()).1
    };
    let plain = render_with(&[]);
    assert_eq!(plain.len(), 9600);
    assert!(rms(&plain[9120..]) > 1000.0);

    let faded = render_with(&["--fade", "100"]);
    assert_eq!(faded.len(), 14_400);
    assert_eq!(faded[..9600], plain[..]);
    // 10 ms windows at the start, middle and end of the fade.
    let (start, middle, end) = (
        rms(&faded[9600..10_080]),
        rms(&faded[11_760..12_240]),
        rms(&faded[13_920..]),
    );
    assert!(
        middle < 0.6 * start && middle > 0.4 * start && end < 0.1 * start,
        "{start} {middle} {end}"
    );

    for bad in [["--fade", "-1"], ["--fade", "x"], ["--duration", "-1"]] {
        let args = [&["-o", out.to_str().unwrap()][..], &bad].concat();
        assert_eq!(
            render(&dir, "saw.sid", &args).status.code(),
            Some(2),
            "{bad:?}"
        );
    }
}

/// A copy of the saw tune with `songs` subtunes.
fn with_songs(dir: &Path, songs: u8) -> &'static str {
    let mut b = std::fs::read(dir.join("saw.sid")).unwrap();
    b[0x0F] = songs;
    std::fs::write(dir.join("songs.sid"), b).unwrap();
    "songs.sid"
}

#[test]
fn out_dir_writes_the_tune_name_and_all_writes_one_numbered_wav_per_subtune() {
    let dir = scratch("render-out-dir");
    let tune = with_songs(&dir, 3);
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let out_dir = ["--out-dir", out.to_str().unwrap(), "--duration", "0.01"];
    succeeded(&render(&dir, tune, &out_dir));
    succeeded(&render(
        &dir,
        tune,
        &[&out_dir[..], &["-s", "all"]].concat(),
    ));
    let mut names: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["songs-01.wav", "songs-02.wav", "songs-03.wav", "songs.wav"]
    );
    for name in names {
        let reader = hound::WavReader::open(out.join(&name)).unwrap();
        assert_eq!(reader.duration(), 480, "{name}");
    }
}

#[test]
fn output_selection_and_subtune_mistakes_are_usage_errors() {
    let dir = scratch("render-output-usage");
    let tune = with_songs(&dir, 3);
    let file = dir.join("out.wav");
    let (o, out_dir) = (
        ["-o", file.to_str().unwrap()],
        ["--out-dir", dir.to_str().unwrap()],
    );
    for args in [
        &[][..],
        &[&o[..], &out_dir].concat(),
        &[&o[..], &["-s", "all"]].concat(),
        &[&o[..], &["-s", "0"]].concat(),
        &[&o[..], &["-s", "4"]].concat(),
        &[&o[..], &["-s", "one"]].concat(),
    ] {
        let output = render(&dir, tune, &[args, &["--duration", "0.01"]].concat());
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
    assert!(!file.exists());
    succeeded(&render(
        &dir,
        tune,
        &[&o[..], &["-s", "3", "--duration", "0.01"]].concat(),
    ));
}

#[test]
fn model_overrides_the_chip_per_chip_and_a_chip_the_tune_lacks_is_a_usage_error() {
    let dir = scratch("render-model");
    let out = dir.join("out.wav");
    let render_with = |model: &str| {
        let args = [
            "-o",
            out.to_str().unwrap(),
            "--duration",
            "0.05",
            "--model",
            model,
        ];
        let output = render(&dir, "saw.sid", &args);
        (
            output.status.code(),
            std::fs::read(&out).unwrap_or_default(),
        )
    };
    let (mos6581, mos8580, chip1) = (
        render_with("6581"),
        render_with("8580"),
        render_with("1=8580"),
    );
    assert_eq!((mos6581.0, mos8580.0, chip1.0), (Some(0), Some(0), Some(0)));
    assert_ne!(mos6581.1, mos8580.1);
    assert_eq!(chip1.1, mos8580.1);
    for model in ["6582", "2=8580", "0=8580", "4=6581", "x=6581"] {
        assert_eq!(render_with(model).0, Some(2), "--model {model}");
    }
}

#[test]
fn filter_and_combined_take_only_the_default_preset_until_the_presets_are_fitted() {
    let dir = scratch("render-presets");
    let out = dir.join("out.wav");
    let render_with = |extra: &[&str]| {
        let args = [
            &["-o", out.to_str().unwrap(), "--duration", "0.05"][..],
            extra,
        ]
        .concat();
        let output = render(&dir, "saw.sid", &args);
        (
            output.status.code(),
            std::fs::read(&out).unwrap_or_default(),
        )
    };
    let plain = render_with(&[]);
    let presets = render_with(&["--filter", "default", "--combined", "1=average"]);
    assert_eq!(presets, plain);
    for extra in [
        ["--filter", "dark"],
        ["--filter", "bright"],
        ["--filter", "2=default"],
        ["--filter", "murky"],
        ["--combined", "weak"],
        ["--combined", "strong"],
        ["--combined", "4=average"],
    ] {
        assert_eq!(render_with(&extra).0, Some(2), "{extra:?}");
    }
    assert_eq!(
        render_with(&["--filter", "dark", "--filter", "default"]).0,
        Some(2)
    );
}
