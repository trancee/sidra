//! Native command-line player and renderer.

mod config;
mod display;
mod info;
mod jukebox;
mod keys;
mod realtime;
mod terminal;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum};
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::dump::{self, Dump};
use sidra_machine::session::{Hardware, LoadError, Overrides, Session};
use sidra_machine::vic::Standard;
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chips, Config, Machine, PowerLine, Roms, Sid, TestOutcome};
use sidra_player::{
    CombinedPreset, Config as PlayerConfig, Dither, FilterPreset, Player, Preset, SongLength,
};
use sidra_sidfile::{SidFile, SidModel, Songlengths};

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
    /// Show a tune's metadata.
    Info {
        /// The PSID or RSID file.
        tune: PathBuf,
        /// Print JSON in the versioned schema of `docs/info_json_schema.md`.
        #[arg(long)]
        json: bool,
        /// The Songlengths.md5 database; then `$SIDRA_SONGLENGTHS`, the config's
        /// `songlengths`, then `DOCUMENTS/Songlengths.md5` in the nearest directory above the
        /// tune that has one.
        #[arg(long, env = "SIDRA_SONGLENGTHS", value_name = "PATH")]
        songlengths: Option<PathBuf>,
    },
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
        /// The System ROM directory; then `$SIDRA_ROMS`, the config's `roms`, then
        /// `files/ROM`.
        #[arg(long, env = "SIDRA_ROMS")]
        roms: Option<PathBuf>,
    },
    /// Play a tune on an audio device, to its song length (until interrupted when unknown).
    Play(PlayArgs),
    /// List the audio output devices `play --device` can name.
    Devices,
    /// Render a tune to a stereo WAV.
    Render(RenderArgs),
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
        /// The System ROM directory; then `$SIDRA_ROMS`, the config's `roms`, then
        /// `files/ROM`.
        #[arg(long, env = "SIDRA_ROMS")]
        roms: Option<PathBuf>,
    },
}

#[derive(clap::Args)]
struct PlayArgs {
    /// The PSID file.
    tune: PathBuf,
    /// The 1-based subtune; the tune's start song by default.
    #[arg(short, long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..))]
    song: Option<u16>,
    /// The output device: its number or exact name from `sidra devices`; the config's
    /// `device`, else the system's default.
    #[arg(long, value_name = "NAME|INDEX")]
    device: Option<String>,
    /// Repeat the subtune instead of moving on to the next.
    #[arg(long = "loop")]
    looping: bool,
    /// Show no header or status line.
    #[arg(long)]
    quiet: bool,
    #[command(flatten)]
    sound: Sound,
}

#[derive(clap::Args)]
struct RenderArgs {
    /// The PSID file.
    tune: PathBuf,
    /// The output file; `-` writes to stdout.
    #[arg(short, required_unless_present = "out_dir", conflicts_with = "out_dir")]
    o: Option<PathBuf>,
    /// The output directory: `<name>.wav`, or `<name>-NN.wav` for each subtune with `-s all`.
    #[arg(long, value_name = "DIR")]
    out_dir: Option<PathBuf>,
    /// The 1-based subtune, or `all`; the tune's start song by default.
    #[arg(short, long, value_name = "N|all", value_parser = subtunes)]
    song: Option<Subtunes>,
    /// Milliseconds of linear fade-out appended after the duration; none by default.
    #[arg(long, value_name = "MS")]
    fade: Option<u32>,
    /// The sample rate in Hz, 8000–96000 (the resampler needs it below a PAL clock / 8); the
    /// config's `rate`, else 48000, by default.
    #[arg(long, value_parser = rate)]
    rate: Option<u32>,
    /// The sample format; s16 is TPDF-dithered.
    #[arg(long, value_enum, default_value_t = Format::S16)]
    format: Format,
    /// Mix down to one channel, (L+R)/2.
    #[arg(long)]
    mono: bool,
    #[command(flatten)]
    sound: Sound,
}

/// The flags `render` and `play` share: what to play and how the machine sounds.
#[derive(clap::Args)]
struct Sound {
    /// Seconds to play; else the tune's song length table, then the Songlengths.md5 database,
    /// then 180 with a warning (`play`: until interrupted).
    #[arg(long, value_parser = length)]
    duration: Option<Duration>,
    /// The Songlengths.md5 database; then `$SIDRA_SONGLENGTHS`, the config's `songlengths`,
    /// then `DOCUMENTS/Songlengths.md5` in the nearest directory above the tune that has one.
    #[arg(long, env = "SIDRA_SONGLENGTHS", value_name = "PATH")]
    songlengths: Option<PathBuf>,
    /// A SID model, repeatable: `6581`, `8580`, or `CHIP=MODEL` for SID #1–#3; the tune's by
    /// default.
    #[arg(long = "model", value_name = "[CHIP=]MODEL", value_parser = |s: &str| per_chip(s, |v| Model::from_str(v, false)))]
    models: Vec<PerChip<Model>>,
    /// The filter preset (dark, default, bright), repeatable and per chip like `--model`; the
    /// config's `filter` by default. Only `default` until the presets are fitted.
    #[arg(long = "filter", value_name = "[CHIP=]PRESET", value_parser = |s: &str| per_chip(s, preset::<FilterPreset>))]
    filters: Vec<PerChip<FilterPreset>>,
    /// The combined-waveform preset (weak, average, strong), repeatable and per chip like
    /// `--model`; the config's `combined` by default. Only `average` until the presets are
    /// fitted.
    #[arg(long = "combined", value_name = "[CHIP=]PRESET", value_parser = |s: &str| per_chip(s, preset::<CombinedPreset>))]
    combined: Vec<PerChip<CombinedPreset>>,
    /// Mute voice N, repeatable: 1–3 on SID #1, 4–6 on SID #2, 7–9 on SID #3. A muted
    /// voice still syncs and ring-modulates.
    #[arg(long = "mute", value_name = "N")]
    mute: Vec<usize>,
    /// The video standard; the tune's by default (PAL if it names none).
    #[arg(long, value_enum)]
    clock: Option<Standard2>,
    /// The System ROM directory; then `$SIDRA_ROMS`, the config's `roms`, then `files/ROM`.
    #[arg(long, env = "SIDRA_ROMS")]
    roms: Option<PathBuf>,
}

/// A setting for one chip (1–3), or for every chip when `chip` is `None`.
#[derive(Clone, Copy)]
struct PerChip<T> {
    chip: Option<u8>,
    value: T,
}

/// `VALUE` or `CHIP=VALUE`, with `CHIP` 1–3.
fn per_chip<T>(
    text: &str,
    parse: impl Fn(&str) -> Result<T, String>,
) -> Result<PerChip<T>, String> {
    let (chip, value) = match text.split_once('=') {
        Some((chip, value)) => match chip.parse::<u8>() {
            Ok(n @ 1..=3) => (Some(n), value),
            _ => return Err(format!("`{chip}` is not a chip from 1 to 3")),
        },
        None => (None, text),
    };
    Ok(PerChip {
        chip,
        value: parse(value)?,
    })
}

/// The preset named `text`.
fn preset<T: Preset>(text: &str) -> Result<T, String> {
    T::from_name(text).ok_or_else(|| {
        let names: Vec<_> = T::ALL.iter().map(|p| p.name()).collect();
        format!("`{text}` is not one of {}", names.join(", "))
    })
}

/// A sample rate within the player's range.
fn rate(text: &str) -> Result<u32, String> {
    let range = PlayerConfig::RATES;
    match text.parse::<u32>() {
        Ok(rate) if range.contains(&rate) => Ok(rate),
        _ => Err(format!(
            "`{text}` is not a rate from {} to {} Hz",
            range.start(),
            range.end()
        )),
    }
}

/// Checks each per-chip `flag` against the tune's `chips` and returns the value for SID #1, the
/// only chip emulated until multi-SID (M8).
fn first_chip<T: Copy>(
    flag: &str,
    settings: &[PerChip<T>],
    chips: usize,
) -> Result<Option<T>, Failure> {
    let mut first = None;
    for setting in settings {
        match setting.chip {
            Some(n) if usize::from(n) > chips => {
                return Err(usage(format!(
                    "--{flag} {n}=…: the tune has chips 1–{chips}"
                )));
            }
            Some(n) if n > 1 => {
                return Err(usage(format!(
                    "--{flag} {n}=…: only SID #1 is emulated until multi-SID"
                )));
            }
            _ => first = Some(setting.value),
        }
    }
    Ok(first)
}

#[derive(Clone, Copy)]
enum Subtunes {
    One(u16),
    All,
}

/// `all` or a subtune number from 1.
fn subtunes(text: &str) -> Result<Subtunes, String> {
    match text {
        "all" => Ok(Subtunes::All),
        _ => match text.parse::<u16>() {
            Ok(n) if n >= 1 => Ok(Subtunes::One(n)),
            _ => Err(format!("`{text}` is not `all` or a subtune number from 1")),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    /// 16-bit integer.
    S16,
    /// 24-bit integer.
    S24,
    /// 32-bit IEEE float.
    F32,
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

fn sid_model(model: Model) -> SidModel {
    match model {
        Model::Mos6581 => SidModel::Mos6581,
        Model::Mos8580 => SidModel::Mos8580,
    }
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

/// A finite, non-negative number of seconds, to the nanosecond.
fn length(text: &str) -> Result<Duration, String> {
    seconds(text).and_then(|s| {
        Duration::try_from_secs_f64(s).map_err(|_| format!("`{text}` seconds is too long"))
    })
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
    let command = Cli::parse().command;
    let settings = match config::load() {
        Ok(settings) => settings,
        Err(message) => {
            eprintln!("sidra: {message}");
            return ExitCode::from(2);
        }
    };
    match command {
        Command::Info {
            tune,
            json,
            songlengths: named,
        } => {
            let report = read(&tune)
                .map_err(Failure::invalid)
                .and_then(|bytes| {
                    SidFile::parse(&bytes)
                        .map_err(|e| Failure::invalid(format!("{}: {e}", tune.display())))
                })
                .and_then(|file| {
                    let database =
                        songlengths(named.as_ref().or(settings.songlengths.as_ref()), &tune)?;
                    let info = info::Info::new(&tune, &file, database.as_ref());
                    Ok(if json { info.json() } else { info.text() })
                });
            match report {
                Ok(text) => write_out(None, text),
                Err(Failure { message, code }) => {
                    eprintln!("sidra: {message}");
                    ExitCode::from(code)
                }
            }
        }
        Command::Test {
            prg,
            limit,
            cia,
            clock,
            roms,
        } => test(&prg, limit, cia, clock, &rom_dir(roms, &settings)),
        Command::Play(args) => match play(&args, &settings) {
            Ok(code) => code,
            Err(Failure { message, code }) => {
                eprintln!("sidra: {message}");
                ExitCode::from(code)
            }
        },
        Command::Devices => match realtime::devices() {
            Ok((_, devices)) => write_out(None, realtime::list(&devices)),
            Err(message) => {
                eprintln!("sidra: {message}");
                ExitCode::from(1)
            }
        },
        Command::Render(args) => match render(&args, &settings) {
            Ok(code) => code,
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
                sid_model: model.map(sid_model),
                ..Overrides::default()
            };
            let roms = rom_dir(roms, &settings);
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

/// The ROM directory: the flag or `$SIDRA_ROMS`, then the config, then `files/ROM`.
fn rom_dir(flag: Option<PathBuf>, settings: &config::Settings) -> PathBuf {
    flag.or_else(|| settings.roms.clone())
        .unwrap_or_else(|| PathBuf::from("files/ROM"))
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

/// Frames rendered per chunk.
const CHUNK: usize = 4096;

fn usage(message: String) -> Failure {
    Failure { message, code: 2 }
}

/// Renders the selected subtunes and writes each WAV to its output.
fn render(args: &RenderArgs, settings: &config::Settings) -> Result<ExitCode, Failure> {
    let path = args.tune.as_path();
    let tune = SidFile::parse(&read(path).map_err(Failure::invalid)?)
        .map_err(|e| Failure::invalid(format!("{}: {e}", path.display())))?;
    let songs = match args.song {
        Some(Subtunes::All) if args.o.is_some() => {
            return Err(usage("-s all needs --out-dir, not -o".into()));
        }
        Some(Subtunes::All) => (1..=tune.songs).collect(),
        Some(Subtunes::One(n)) if n > tune.songs => {
            return Err(usage(format!(
                "-s {n}: the tune has subtunes 1–{}",
                tune.songs
            )));
        }
        Some(Subtunes::One(n)) => vec![n],
        None => vec![tune.start_song],
    };
    let model = chip_model(&args.sound, &tune, settings)?;
    let rate = args
        .rate
        .or(settings.rate)
        .unwrap_or(PlayerConfig::DEFAULT_RATE);
    let roms = load_roms(&rom_dir(args.sound.roms.clone(), settings)).map_err(Failure::invalid)?;
    let database = songlengths(
        args.sound
            .songlengths
            .as_ref()
            .or(settings.songlengths.as_ref()),
        path,
    )?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    for &song in &songs {
        let length = SongLength::resolve(&tune, song, args.sound.duration, database.as_ref())
            .length
            .unwrap_or_else(|| {
                eprintln!(
                    "sidra: {} song {song}: no known length; rendering 3:00",
                    path.display()
                );
                SongLength::RENDER_DEFAULT
            });
        let wav = render_song(args, &tune, roms.clone(), song, model, rate, length)?;
        let target = match (&args.o, &args.out_dir) {
            (Some(o), _) => Some(o.clone()).filter(|o| o.as_os_str() != "-"),
            (None, Some(dir)) if matches!(args.song, Some(Subtunes::All)) => {
                Some(dir.join(format!("{name}-{song:02}.wav")))
            }
            (None, dir) => dir.as_ref().map(|dir| dir.join(format!("{name}.wav"))),
        };
        let code = write_out(target.as_deref(), &wav);
        if code != ExitCode::SUCCESS {
            return Ok(code);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Plays the subtunes from the chosen one to the last (or one forever with `--loop`) on the
/// chosen device, with the keys and display of spec §3.14 on a terminal.
fn play(args: &PlayArgs, settings: &config::Settings) -> Result<ExitCode, Failure> {
    use std::io::IsTerminal;
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Instant;

    let path = args.tune.as_path();
    let tune = SidFile::parse(&read(path).map_err(Failure::invalid)?)
        .map_err(|e| Failure::invalid(format!("{}: {e}", path.display())))?;
    let song = args.song.unwrap_or(tune.start_song);
    if song > tune.songs {
        return Err(usage(format!(
            "-s {song}: the tune has subtunes 1–{}",
            tune.songs
        )));
    }
    let model = chip_model(&args.sound, &tune, settings)?;
    let muted = mutes(&args.sound, &tune)?;
    let roms = load_roms(&rom_dir(args.sound.roms.clone(), settings)).map_err(Failure::invalid)?;
    let database = songlengths(
        args.sound
            .songlengths
            .as_ref()
            .or(settings.songlengths.as_ref()),
        path,
    )?;
    let runtime = |message| Failure { message, code: 1 };
    let (handles, devices) = realtime::devices().map_err(runtime)?;
    let wanted = args.device.as_deref().or(settings.device.as_deref());
    let device = &handles[realtime::select(&devices, wanted).map_err(|message| {
        if wanted.is_some() {
            usage(message)
        } else {
            runtime(message)
        }
    })?];
    let config = realtime::stream_config(device).map_err(runtime)?;
    let rate = config.sample_rate();
    let status = Arc::new(realtime::Status::default());
    let player = Player::new(roms, player_config(&args.sound, model, rate));
    let hardware = Hardware::for_tune(&tune, player_config(&args.sound, model, rate).overrides);
    let loaded = Loaded {
        player,
        tune: tune.clone(),
        duration: args.sound.duration,
        database: database.clone(),
        status: Arc::clone(&status),
    };
    let mut jukebox = jukebox::Jukebox::new(loaded, tune.songs, song, rate, args.looping, &muted)
        .map_err(|e| load_failure(path, e))?;

    let now = Arc::new(Now::default());
    let failure = Arc::new(Mutex::new(None));
    let (commands, received) = mpsc::channel();
    let chips = tune.chips.len();
    let render = {
        let now = Arc::clone(&now);
        let failure = Arc::clone(&failure);
        let (mut busy, mut frames) = (Duration::ZERO, 0u64);
        move |buffer: &mut [f32]| {
            let mut rendered = Ok(());
            while let Ok(command) = received.try_recv() {
                rendered = rendered.and_then(|()| jukebox.apply(command));
            }
            // Speed is playing's: seeks and loads in between are left out.
            let started = Instant::now();
            let song = jukebox.song();
            let rendered = rendered.and_then(|()| jukebox.render(buffer));
            if jukebox.song() == song {
                busy += started.elapsed();
                frames += (buffer.len() / 2) as u64;
            }
            if busy >= Duration::from_millis(500) {
                let speed = frames as f32 / rate as f32 / busy.as_secs_f32();
                now.speed.store(speed.to_bits(), Relaxed);
                (busy, frames) = (Duration::ZERO, 0);
            }
            now.song.store(jukebox.song(), Relaxed);
            now.position.store(jukebox.position(), Relaxed);
            let muted = (0..3 * chips)
                .filter(|&n| jukebox.is_muted(n / 3, n % 3))
                .fold(0, |bits, n| bits | 1 << n);
            now.muted.store(muted, Relaxed);
            rendered.unwrap_or_else(|message| {
                if let Ok(mut failure) = failure.lock() {
                    failure.get_or_insert(message.to_string());
                }
                0
            })
        }
    };

    let raw = if std::io::stdin().is_terminal() {
        Some(terminal::Raw::enter().map_err(|e| runtime(e.to_string()))?)
    } else {
        None
    };
    let shown = display::shown(args.quiet, std::io::stderr().is_terminal());
    let header = display::Header {
        title: tune.name.clone(),
        author: tune.author.clone(),
        released: tune.released.clone(),
        format: format!(
            "{} v{}",
            match tune.format {
                sidra_sidfile::Format::Psid => "PSID",
                sidra_sidfile::Format::Rsid => "RSID",
            },
            tune.version
        ),
        chips: tune
            .chips
            .iter()
            .enumerate()
            .map(|(n, chip)| {
                let model = if n == 0 {
                    hardware.sid_model
                } else {
                    chip.model
                };
                let model = match model {
                    SidModel::Mos8580 => "8580",
                    _ => "6581",
                };
                (model, chip.address)
            })
            .collect(),
        clock: match hardware.standard {
            Standard::Pal => "PAL",
            Standard::Ntsc => "NTSC",
        },
        songs: tune.songs,
    };
    let lengths: Vec<SongLength> = (1..=tune.songs)
        .map(|song| SongLength::resolve(&tune, song, args.sound.duration, database.as_ref()))
        .collect();
    let block_text = |deck: &keys::Deck, with_status: bool| {
        let song = now.song.load(Relaxed).max(1);
        let length = &lengths[usize::from(song) - 1];
        let mut text = display::header(&header, song, length.length, length.source);
        if with_status {
            let muted = now.muted.load(Relaxed);
            text.push_str(&display::status(&display::Status {
                elapsed: Duration::from_secs_f64(
                    now.position.load(Relaxed) as f64 / f64::from(rate),
                ),
                length: length.length,
                speed: f32::from_bits(now.speed.load(Relaxed)),
                muted: (0..chips)
                    .map(|chip| std::array::from_fn(|voice| muted & 1 << (3 * chip + voice) != 0))
                    .collect(),
                looping: deck.looping,
                paused: deck.paused,
                seeking: status.seeking.load(Relaxed),
            }));
            if deck.help {
                text.push('\n');
                text.push_str(display::HELP);
            }
        }
        text
    };
    let mut deck = keys::Deck::new(chips, args.looping);
    let mut block = terminal::Block::default();
    let mut drawn = Instant::now() - Duration::from_secs(1);
    let tick = || {
        if let Some(raw) = &raw {
            for key in raw.keys() {
                match deck.press(key) {
                    Some(keys::Command::Quit) => return false,
                    Some(command) => {
                        let _ = commands.send(command);
                    }
                    None => {}
                }
            }
            status.paused.store(deck.paused, Relaxed);
        }
        if shown && drawn.elapsed() >= Duration::from_millis(100) {
            let _ = block.draw(&block_text(&deck, true));
            drawn = Instant::now();
        }
        true
    };
    let played = realtime::play(device, &config, render, Arc::clone(&status), tick);
    if shown {
        let _ = block.draw(&block_text(&deck, false));
        eprint!("\r\n");
    }
    drop(raw);
    let underruns = played.map_err(runtime)?;
    if let Some(message) = failure.lock().ok().and_then(|mut f| f.take()) {
        return Err(runtime(message));
    }
    if underruns > 0 {
        eprintln!("sidra: {underruns} audio underruns; the emulation fell behind the device");
    }
    Ok(ExitCode::SUCCESS)
}

/// What the emulation thread publishes for the display.
#[derive(Default)]
struct Now {
    song: std::sync::atomic::AtomicU16,
    position: std::sync::atomic::AtomicU64,
    /// Bit `3 * chip + voice` is set for each muted voice.
    muted: std::sync::atomic::AtomicU16,
    /// The latest speed as an `f32`'s bits.
    speed: std::sync::atomic::AtomicU32,
}

/// The jukebox's tune: a player over the tune's subtunes and their lengths, flagging loads and
/// seeks to the audio callback.
struct Loaded {
    player: Player,
    tune: SidFile,
    duration: Option<Duration>,
    database: Option<Songlengths>,
    status: std::sync::Arc<realtime::Status>,
}

impl Loaded {
    fn seeking<T>(&mut self, work: impl FnOnce(&mut Player, &SidFile) -> T) -> T {
        use std::sync::atomic::Ordering::Relaxed;
        self.status.seeking.store(true, Relaxed);
        let result = work(&mut self.player, &self.tune);
        self.status.seeking.store(false, Relaxed);
        result
    }
}

impl jukebox::Tune for Loaded {
    type Error = LoadError;
    fn load(&mut self, song: u16) -> Result<Option<u64>, LoadError> {
        self.seeking(|player, tune| player.load(tune, song))?;
        let length = SongLength::resolve(&self.tune, song, self.duration, self.database.as_ref());
        Ok(length.length.map(|length| self.player.frames(length)))
    }
    fn render(&mut self, out: &mut [f32]) {
        self.player.render(out);
    }
    fn position(&self) -> u64 {
        self.player.position()
    }
    fn seek(&mut self, frame: u64) {
        self.seeking(|player, _| player.seek(frame));
    }
    fn set_muted(&mut self, chip: usize, voice: usize, muted: bool) {
        self.player.set_muted(chip, voice, muted);
    }
}

/// The song length database: `named` (from the flag, environment or config), else
/// `DOCUMENTS/Songlengths.md5` in the nearest directory above `tune` that has one. A named one
/// must exist; either must parse.
fn songlengths(named: Option<&PathBuf>, tune: &Path) -> Result<Option<Songlengths>, Failure> {
    let path = match named {
        Some(path) => path.clone(),
        None => {
            let tune = std::path::absolute(tune).map_err(|e| Failure::invalid(e.to_string()))?;
            let found = tune
                .ancestors()
                .skip(1)
                .map(|dir| dir.join("DOCUMENTS/Songlengths.md5"))
                .find(|path| path.is_file());
            match found {
                Some(path) => path,
                None => return Ok(None),
            }
        }
    };
    let bytes = read(&path).map_err(Failure::invalid)?;
    Songlengths::parse(&bytes)
        .map(Some)
        .map_err(|e| Failure::invalid(format!("{}: {e}", path.display())))
}

/// Checks the per-chip flags against `tune` and returns the SID model override.
fn chip_model(
    sound: &Sound,
    tune: &SidFile,
    settings: &config::Settings,
) -> Result<Option<Model>, Failure> {
    let model = first_chip("model", &sound.models, tune.chips.len())?;
    let filter = first_chip("filter", &sound.filters, tune.chips.len())?.or(settings.filter);
    let combined = first_chip("combined", &sound.combined, tune.chips.len())?.or(settings.combined);
    if sound.filters.iter().any(|p| !p.value.is_fitted())
        || sound.combined.iter().any(|p| !p.value.is_fitted())
        || filter.is_some_and(|p| !p.is_fitted())
        || combined.is_some_and(|p| !p.is_fitted())
    {
        return Err(usage(
            "only the default filter and combined presets exist until they are fitted (M7)".into(),
        ));
    }
    Ok(model)
}

/// The player config for `sound` at `rate`, with the SID `model` override.
fn player_config(sound: &Sound, model: Option<Model>, rate: u32) -> PlayerConfig {
    PlayerConfig {
        rate,
        overrides: Overrides {
            standard: sound.clock.map(standard),
            sid_model: model.map(sid_model),
            ..Overrides::default()
        },
        ..PlayerConfig::default()
    }
}

/// `sound`'s muted voices as (chip, voice) pairs, each checked against `tune`'s chips.
fn mutes(sound: &Sound, tune: &SidFile) -> Result<Vec<(usize, usize)>, Failure> {
    let voices = 3 * tune.chips.len();
    sound
        .mute
        .iter()
        .map(|&n| {
            if (1..=voices).contains(&n) {
                Ok(((n - 1) / 3, (n - 1) % 3))
            } else {
                Err(usage(format!("--mute {n}: the tune has voices 1–{voices}")))
            }
        })
        .collect()
}

/// Why `path`'s tune did not load: invalid input when its driver does not fit, else a runtime
/// failure.
fn load_failure(path: &Path, e: LoadError) -> Failure {
    match e {
        LoadError::Driver(_) => Failure::invalid(format!("{}: {e}", path.display())),
        _ => Failure {
            message: e.to_string(),
            code: 1,
        },
    }
}

/// A player at `rate` with `tune`'s `song` loaded and `sound`'s voices muted.
fn player(
    path: &Path,
    tune: &SidFile,
    sound: &Sound,
    roms: Roms,
    song: u16,
    model: Option<Model>,
    rate: u32,
) -> Result<Player, Failure> {
    let muted = mutes(sound, tune)?;
    let mut player = Player::new(roms, player_config(sound, model, rate));
    player.load(tune, song).map_err(|e| load_failure(path, e))?;
    for (chip, voice) in muted {
        player.set_muted(chip, voice, true);
    }
    Ok(player)
}

/// Renders `tune`'s `song` as a WAV in memory.
fn render_song(
    args: &RenderArgs,
    tune: &SidFile,
    roms: Roms,
    song: u16,
    model: Option<Model>,
    rate: u32,
    length: Duration,
) -> Result<Vec<u8>, Failure> {
    let mono = args.mono;
    let mut player = player(&args.tune, tune, &args.sound, roms, song, model, rate)?;
    let seed = PlayerConfig::default().seed;
    let channels = if mono { 1 } else { 2 };
    let (bits_per_sample, sample_format) = match args.format {
        Format::S16 => (16, hound::SampleFormat::Int),
        Format::S24 => (24, hound::SampleFormat::Int),
        Format::F32 => (32, hound::SampleFormat::Float),
    };
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample,
        sample_format,
    };
    let frames = usize::try_from(player.frames(length)).unwrap_or(usize::MAX);
    let fade = (f64::from(args.fade.unwrap_or(0)) * f64::from(rate) / 1000.0).round() as usize;
    let mut dither = Dither::new(seed);
    let bytes = usize::from(channels) * usize::from(bits_per_sample / 8);
    let mut wav = std::io::Cursor::new(Vec::with_capacity(44 + bytes * (frames + fade)));
    let mut writer = hound::WavWriter::new(&mut wav, spec).map_err(wav_error)?;
    let mut buffer = vec![0.0; 2 * CHUNK];
    let mut done = 0;
    while done < frames + fade {
        let n = (frames + fade - done).min(CHUNK);
        player.render(&mut buffer[..2 * n]);
        for (i, &[l, r]) in (done..).zip(buffer[..2 * n].as_chunks::<2>().0) {
            // Linear from 1 at the end of the duration towards 0 at the end of the fade.
            let gain = match i.checked_sub(frames) {
                Some(into) => (fade - into) as f32 / fade as f32,
                None => 1.0,
            };
            let (l, r) = (l * gain, r * gain);
            match args.format {
                Format::S16 => {
                    let (l, r) = (dither.quantise(l), dither.quantise(r));
                    if mono {
                        write(&mut writer, ((i32::from(l) + i32::from(r)) / 2) as i16)?;
                    } else {
                        write(&mut writer, l)?;
                        write(&mut writer, r)?;
                    }
                }
                Format::S24 if mono => write(&mut writer, s24((l + r) / 2.0))?,
                Format::S24 => {
                    write(&mut writer, s24(l))?;
                    write(&mut writer, s24(r))?;
                }
                Format::F32 if mono => write(&mut writer, (l + r) / 2.0)?,
                Format::F32 => {
                    write(&mut writer, l)?;
                    write(&mut writer, r)?;
                }
            }
        }
        done += n;
    }
    writer.finalize().map_err(wav_error)?;
    Ok(wav.into_inner())
}

/// `x` (full scale ±1.0) rounded to 24 bits and clamped; no dither (spec §3.13 dithers 16-bit
/// output only).
fn s24(x: f32) -> i32 {
    (f64::from(x) * 8_388_608.0)
        .round()
        .clamp(-8_388_608.0, 8_388_607.0) as i32
}

fn write<W, S>(writer: &mut hound::WavWriter<W>, sample: S) -> Result<(), Failure>
where
    W: std::io::Write + std::io::Seek,
    S: hound::Sample,
{
    writer.write_sample(sample).map_err(wav_error)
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
