//! Native command-line player and renderer.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::dump::{self, Dump};
use sidra_machine::session::{Hardware, LoadError, Overrides, Session};
use sidra_machine::vic::Standard;
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chips, Config, Machine, PowerLine, Roms, Sid, TestOutcome};
use sidra_player::{Config as PlayerConfig, Player};
use sidra_sidfile::{SidFile, SidModel};

/// Enough for the KERNAL's RAM test and BASIC's banner (about 2.5M cycles on PAL).
const BOOT_LIMIT: u64 = 5_000_000;

/// Exit code for input that cannot be used: a tune, PRG or ROM (spec §3.14).
const INVALID_INPUT: u8 = 3;

#[derive(Parser)]
#[command(name = "sidra", version, about = "C64 SID player and emulator")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a testprog: exit 0 when it writes 0 to $D7FF, 1 for any other value, 4 at the
    /// cycle limit.
    Test {
        /// The PRG, autostarted after a cold boot.
        prg: PathBuf,
        /// Cycles before giving up.
        #[arg(long, default_value_t = 100_000_000)]
        limit: u64,
        /// Both CIAs' model.
        #[arg(long, value_enum, default_value_t = CiaArg::Old)]
        cia: CiaArg,
        /// The video standard and VIC-II.
        #[arg(long, value_enum, default_value_t = Clock::Pal)]
        clock: Clock,
        /// The System ROM directory.
        #[arg(long, env = "SIDRA_ROMS", default_value = "files/ROM")]
        roms: PathBuf,
    },
    /// Render a tune to a 16-bit stereo WAV at 48 kHz.
    Render {
        /// The PSID file.
        tune: PathBuf,
        /// The output file; `-` writes to stdout.
        #[arg(short)]
        o: PathBuf,
        /// The 1-based subtune; the tune's start song by default.
        #[arg(short, long)]
        song: Option<u16>,
        /// Seconds of audio.
        #[arg(long, default_value = "180", value_parser = seconds)]
        duration: f64,
        /// Mix down to one channel, (L+R)/2.
        #[arg(long)]
        mono: bool,
        /// Mute voice N, repeatable: 1–3 on SID #1, 4–6 on SID #2, 7–9 on SID #3. A muted
        /// voice still syncs and ring-modulates.
        #[arg(long = "mute", value_name = "N")]
        mute: Vec<usize>,
        /// The video standard; the tune's by default (PAL if it names none).
        #[arg(long, value_enum)]
        clock: Option<Standard2>,
        /// The System ROM directory.
        #[arg(long, env = "SIDRA_ROMS", default_value = "files/ROM")]
        roms: PathBuf,
    },
    /// Write a tune's SID-write stream: `sidra-dump 1`, then `<cycle> <chip> <register>
    /// <value>` per write, with cycles counted from the load.
    Dump {
        /// The PSID file.
        tune: PathBuf,
        /// The 1-based subtune; the tune's start song by default.
        #[arg(short, long)]
        song: Option<u16>,
        /// The video standard; the tune's by default (PAL if it names none).
        #[arg(long, value_enum)]
        clock: Option<Standard2>,
        /// SID #1's model, which also picks the CIA; the tune's by default (6581 if it names
        /// none).
        #[arg(long, value_enum)]
        model: Option<Model>,
        /// Seconds of emulated time.
        #[arg(long, default_value = "60", value_parser = seconds)]
        duration: f64,
        /// The output file; stdout by default.
        #[arg(short)]
        o: Option<PathBuf>,
        /// VICE's `-sounddev dump` format: `<delta> <register> <value>`, no chip column.
        #[arg(long)]
        vice_compat: bool,
        /// The System ROM directory.
        #[arg(long, env = "SIDRA_ROMS", default_value = "files/ROM")]
        roms: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Standard2 {
    /// PAL-B.
    Pal,
    /// NTSC-M.
    Ntsc,
}

#[derive(Clone, Copy, ValueEnum)]
enum Model {
    #[value(name = "6581")]
    Mos6581,
    #[value(name = "8580")]
    Mos8580,
}

fn standard(clock: Standard2) -> Standard {
    match clock {
        Standard2::Pal => Standard::Pal,
        Standard2::Ntsc => Standard::Ntsc,
    }
}

/// A finite, non-negative number of seconds.
fn seconds(text: &str) -> Result<f64, String> {
    match text.parse::<f64>() {
        Ok(s) if s.is_finite() && s >= 0.0 => Ok(s),
        _ => Err(format!("`{text}` is not a non-negative number of seconds")),
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum CiaArg {
    /// 6526.
    Old,
    /// 6526A (8521).
    New,
}

#[derive(Clone, Copy, ValueEnum)]
enum Clock {
    /// PAL-B, 6569.
    Pal,
    /// NTSC-M, 6567R8.
    Ntsc,
    /// Early NTSC-M, 6567R56A.
    NtscOld,
}

/// Testprogs and dumps use no SID output.
#[derive(Clone)]
struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Test {
            prg,
            limit,
            cia,
            clock,
            roms,
        } => test(&prg, limit, cia, clock, &roms),
        Command::Render {
            tune,
            o,
            song,
            duration,
            mono,
            mute,
            clock,
            roms,
        } => match run_render(
            &tune,
            song,
            duration,
            mono,
            &mute,
            clock.map(standard),
            &roms,
        ) {
            Ok(wav) => write_out(Some(o.as_path()).filter(|o| o.as_os_str() != "-"), &wav),
            Err(Failure { message, code }) => {
                eprintln!("sidra: {message}");
                ExitCode::from(code)
            }
        },
        Command::Dump {
            tune,
            song,
            clock,
            model,
            duration,
            o,
            vice_compat,
            roms,
        } => {
            let overrides = Overrides {
                standard: clock.map(standard),
                sid_model: model.map(|m| match m {
                    Model::Mos6581 => SidModel::Mos6581,
                    Model::Mos8580 => SidModel::Mos8580,
                }),
                ..Overrides::default()
            };
            match run_dump(&tune, song, overrides, duration, vice_compat, &roms) {
                Ok(text) => write_out(o.as_deref(), &text),
                Err(Failure { message, code }) => {
                    eprintln!("sidra: {message}");
                    ExitCode::from(code)
                }
            }
        }
    }
}

/// An error message and its exit code.
struct Failure {
    message: String,
    code: u8,
}

impl Failure {
    fn invalid(message: String) -> Self {
        Self {
            message,
            code: INVALID_INPUT,
        }
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn load_roms(dir: &Path) -> Result<Roms, String> {
    Roms::new(
        &read(&dir.join("basic.901226-01.bin"))?,
        &read(&dir.join("kernal.901227-03.bin"))?,
        &read(&dir.join("characters.901225-01.bin"))?,
    )
    .map_err(|e| e.to_string())
}

fn run_dump(
    path: &Path,
    song: Option<u16>,
    overrides: Overrides,
    seconds: f64,
    vice_compat: bool,
    roms: &Path,
) -> Result<String, Failure> {
    let tune = SidFile::parse(&read(path).map_err(Failure::invalid)?)
        .map_err(|e| Failure::invalid(format!("{}: {e}", path.display())))?;
    let roms = load_roms(roms).map_err(Failure::invalid)?;
    let hardware = Hardware::for_tune(&tune, overrides);
    let clock_hz = match hardware.standard {
        Standard::Pal => PowerLine::PAL.clock_hz,
        Standard::Ntsc => PowerLine::NTSC.clock_hz,
    };
    let song = song.unwrap_or(tune.start_song);
    let config = Config::default();
    let mut session = Session::new(roms, config, hardware, NoSid, Dump::default(), &tune, song)
        .map_err(|e| match e {
            LoadError::Driver(_) => Failure::invalid(format!("{}: {e}", path.display())),
            _ => Failure {
                message: e.to_string(),
                code: 1,
            },
        })?;
    let length = (seconds * f64::from(clock_hz)).round() as u64;
    let start = session.machine().cycle();
    session.machine_mut().run(length);
    let records: Vec<_> = session
        .machine()
        .observer()
        .0
        .iter()
        .filter(|r| r.cycle >= start)
        .map(|r| dump::Record {
            cycle: r.cycle - start,
            ..*r
        })
        .collect();
    let mut text = String::new();
    let written = if vice_compat {
        dump::write_vice(&records, &mut text)
    } else {
        dump::write(&records, &mut text)
    };
    written.expect("writing to a String cannot fail");
    Ok(text)
}

/// Output sample rate of `render` until `--rate` (M6).
const RATE: u32 = 48_000;

/// Frames rendered per chunk.
const CHUNK: usize = 4096;

/// Renders `seconds` of `path`'s `song` as a 16-bit WAV, stereo or `mono`, with the 1-based
/// voices in `mute` muted, on the `standard` if given.
fn run_render(
    path: &Path,
    song: Option<u16>,
    seconds: f64,
    mono: bool,
    mute: &[usize],
    standard: Option<Standard>,
    roms: &Path,
) -> Result<Vec<u8>, Failure> {
    let tune = SidFile::parse(&read(path).map_err(Failure::invalid)?)
        .map_err(|e| Failure::invalid(format!("{}: {e}", path.display())))?;
    let roms = load_roms(roms).map_err(Failure::invalid)?;
    let config = PlayerConfig {
        overrides: Overrides {
            standard,
            ..Overrides::default()
        },
        ..PlayerConfig::default()
    };
    let mut player = Player::new(roms, config);
    player
        .load(&tune, song.unwrap_or(tune.start_song))
        .map_err(|e| match e {
            LoadError::Driver(_) => Failure::invalid(format!("{}: {e}", path.display())),
            _ => Failure {
                message: e.to_string(),
                code: 1,
            },
        })?;
    let voices = 3 * tune.chips.len();
    for &n in mute {
        if !(1..=voices).contains(&n) {
            return Err(Failure {
                message: format!("--mute {n}: the tune has voices 1–{voices}"),
                code: 2,
            });
        }
        player.set_muted((n - 1) / 3, (n - 1) % 3, true);
    }
    let channels = if mono { 1 } else { 2 };
    let spec = hound::WavSpec {
        channels,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let frames = (seconds * f64::from(RATE)).round() as usize;
    let mut wav = std::io::Cursor::new(Vec::with_capacity(44 + 4 * frames));
    let mut writer = hound::WavWriter::new(&mut wav, spec).map_err(wav_error)?;
    let mut buffer = vec![0; 2 * CHUNK];
    let mut left = frames;
    while left > 0 {
        let n = left.min(CHUNK);
        player.render_s16(&mut buffer[..2 * n]);
        let mut samples = writer.get_i16_writer(u32::from(channels) * n as u32);
        for &[l, r] in buffer[..2 * n].as_chunks::<2>().0 {
            if mono {
                samples.write_sample(((i32::from(l) + i32::from(r)) / 2) as i16);
            } else {
                samples.write_sample(l);
                samples.write_sample(r);
            }
        }
        samples.flush().map_err(wav_error)?;
        left -= n;
    }
    writer.finalize().map_err(wav_error)?;
    Ok(wav.into_inner())
}

fn wav_error(e: hound::Error) -> Failure {
    Failure {
        message: format!("writing the WAV: {e}"),
        code: 1,
    }
}

fn write_out(path: Option<&Path>, bytes: impl AsRef<[u8]>) -> ExitCode {
    let bytes = bytes.as_ref();
    let written = match path {
        Some(path) => std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display())),
        None => std::io::Write::write_all(&mut std::io::stdout(), bytes)
            .map_err(|e| format!("stdout: {e}")),
    };
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sidra: {e}");
            ExitCode::from(1)
        }
    }
}

fn test(prg: &Path, limit: u64, cia: CiaArg, clock: Clock, roms: &Path) -> ExitCode {
    match run_test(prg, limit, cia, clock, roms) {
        Ok(TestOutcome::Exit(0)) => {
            println!("pass");
            ExitCode::SUCCESS
        }
        Ok(TestOutcome::Exit(code)) => {
            println!("fail (${code:02X})");
            ExitCode::from(1)
        }
        Ok(TestOutcome::Timeout) => {
            println!("timeout after {limit} cycles");
            ExitCode::from(4)
        }
        Err(e) => {
            eprintln!("sidra: {e}");
            ExitCode::from(INVALID_INPUT)
        }
    }
}

fn run_test(
    prg: &Path,
    limit: u64,
    cia: CiaArg,
    clock: Clock,
    roms: &Path,
) -> Result<TestOutcome, String> {
    let prg = read(prg)?;
    let roms = load_roms(roms)?;
    let model = match cia {
        CiaArg::Old => CiaModel::Mos6526,
        CiaArg::New => CiaModel::Mos6526A,
    };
    let (revision, power_line) = match clock {
        Clock::Pal => (Revision::Mos6569, PowerLine::PAL),
        Clock::Ntsc => (Revision::Mos6567R8, PowerLine::NTSC),
        Clock::NtscOld => (Revision::Mos6567R56A, PowerLine::NTSC),
    };
    let chips = Chips {
        vic: Vic::new(revision),
        cia1: Cia::new(model, Output::Irq),
        cia2: Cia::new(model, Output::Nmi),
        sid: NoSid,
    };
    let config = Config {
        exit_register: true,
        power_line,
        ..Config::default()
    };
    let mut c64 = Machine::new(Cpu::new(Regs::default()), roms, config, chips, ())
        .map_err(|e| format!("{e:?}"))?;
    c64.cold_boot(BOOT_LIMIT).map_err(|e| e.to_string())?;
    c64.autostart(&prg).map_err(|e| e.to_string())?;
    Ok(c64.run_test(limit))
}
