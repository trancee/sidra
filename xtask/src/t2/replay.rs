//! T2's vsid replay (spec §4.3): sidra's chip driven by a VICE-format write stream instead of
//! sidra's machine, for subtunes whose only difference from vsid is §3.1 driver timing.

use sidra_machine::session::{Hardware, Overrides, Session};
use sidra_machine::vic::Standard;
use sidra_machine::{Config as MachineConfig, PowerLine, Roms, Sid as _};
use sidra_player::{Config, Dither, SidBank};
use sidra_sid::Model;
use sidra_sidfile::{SidFile, SidModel};

/// The output rate of the T2 renders.
const RATE: u32 = 48_000;

/// `dump` (`<delta cycles> <register> <value>` lines, from the start of `tune`'s 1-based `song`)
/// replayed into the chip of sidra's machine for that song, as the 48 kHz mono 16-bit WAV that
/// `sidra render --clock pal --mono --rate 48000` writes, [`super::SECONDS`] long, with the
/// 1-based voices `mute` muted. The chip is taken from the machine where the song starts, so
/// its state since power-on is the machine's.
pub fn render(
    roms: &Roms,
    tune: &SidFile,
    song: u16,
    dump: &str,
    mute: &[usize],
) -> Result<Vec<u8>, String> {
    let overrides = Overrides {
        standard: Some(Standard::Pal),
        ..Overrides::default()
    };
    let hardware = Hardware::for_tune(tune, overrides);
    let model = match hardware.sid_model {
        SidModel::Mos8580 => Model::Mos8580,
        _ => Model::Mos6581,
    };
    let session = Session::new(
        roms.clone(),
        MachineConfig::default(),
        hardware,
        SidBank::new(&[model]),
        (),
        tune,
        song,
    )
    .map_err(|e| e.to_string())?;
    let start = session.machine().cycle();
    let mut bank = session.machine().sid().clone();
    let clock = PowerLine::PAL.clock_hz;
    bank.start_audio(clock, RATE);
    for &voice in mute {
        bank.set_muted(0, voice - 1, true);
    }
    let cycles = super::SECONDS * u64::from(clock);
    let mut cycle = 0;
    for (i, line) in dump.lines().enumerate() {
        let field = |text: Option<&str>| {
            text.and_then(|t| t.parse::<u64>().ok())
                .ok_or_else(|| format!("dump line {}: {line:?}", i + 1))
        };
        let mut fields = line.split_whitespace();
        let (delta, register, value) = (
            field(fields.next())?,
            field(fields.next())?,
            field(fields.next())?,
        );
        cycle += delta;
        if cycle >= cycles {
            break;
        }
        bank.catch_up(start + cycle);
        bank.write(0, register as u8, value as u8);
    }
    // Whole cycles, then the nearest sample, as `Player::frames`.
    let frames = (2 * cycles * u64::from(RATE) + u64::from(clock)) / (2 * u64::from(clock));
    let frames = usize::try_from(frames).map_err(|e| e.to_string())?;
    // A tenth of a second past the last frame covers the resampler's delay.
    bank.catch_up(start + cycles + u64::from(clock) / 10);
    let mut stereo = vec![0.0; 2 * frames];
    let taken = bank.take_frames(&mut stereo);
    if taken < frames {
        return Err(format!("replay rendered {taken} of {frames} frames"));
    }
    let mut dither = Dither::new(Config::default().seed);
    let mut wav = header(frames);
    for &[left, right] in stereo.as_chunks::<2>().0 {
        let (left, right) = (dither.quantise(left), dither.quantise(right));
        wav.extend((((i32::from(left) + i32::from(right)) / 2) as i16).to_le_bytes());
    }
    Ok(wav)
}

/// The 44-byte header of a mono 16-bit PCM WAV of `frames` frames at [`RATE`].
fn header(frames: usize) -> Vec<u8> {
    let data = (2 * frames) as u32;
    let mut wav = Vec::with_capacity(44 + 2 * frames);
    wav.extend(b"RIFF");
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((2 * RATE).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    wav
}

/// Writes vsid's write stream of `tune`'s 1-based `song` to `file` with the settings of the
/// vsid reference (`render-vice.sh`: forced PAL, seed 1, 60 s plus a frame), using the `vsid`
/// binary and the ROMs in `root/files/ROM`.
pub(crate) fn vsid_dump(
    root: &std::path::Path,
    vsid: &std::path::Path,
    tune: &std::path::Path,
    song: &str,
    file: &std::path::Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    // One PAL frame (312 lines of 63 cycles) past the duration, as `render-vice.sh`.
    let limit = super::SECONDS * u64::from(PowerLine::PAL.clock_hz) + 312 * 63;
    let part = file.with_extension("part");
    let _ = std::fs::remove_file(&part);
    let rom = |name: &str| root.join("files/ROM").join(name);
    let mut command = std::process::Command::new(vsid);
    command
        .args(["-default", "-console", "-seed", "1", "-pal", "-keepenv"])
        .arg("-kernal")
        .arg(rom("kernal.901227-03.bin"))
        .arg("-basic")
        .arg(rom("basic.901226-01.bin"))
        .arg("-chargen")
        .arg(rom("characters.901225-01.bin"))
        .args(["-warp", "-tune", song])
        .args(["-limitcycles", &limit.to_string()])
        .args(["-sounddev", "dump", "-soundarg"])
        .arg(&part)
        .arg(tune)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    // vsid exits with 1 when -limitcycles stops it, so only the dump tells whether it ran.
    let ran = crate::spread::run_cancellable(&mut command, cancel);
    if ran.as_ref().is_err_and(|e| e == "cancelled") {
        let _ = std::fs::remove_file(&part);
        return ran;
    }
    if !part.is_file() {
        return Err(format!("{command:?}: wrote no dump"));
    }
    std::fs::rename(&part, file).map_err(|e| format!("{}: {e}", file.display()))
}
