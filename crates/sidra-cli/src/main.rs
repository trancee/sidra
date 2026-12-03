//! Native command-line player and renderer.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chips, Config, Machine, PowerLine, Roms, Sid, TestOutcome};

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

/// Testprogs use no SID output.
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
    let read = |path: &Path| std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()));
    let prg = read(prg)?;
    let roms = Roms::new(
        &read(&roms.join("basic.901226-01.bin"))?,
        &read(&roms.join("kernal.901227-03.bin"))?,
        &read(&roms.join("characters.901225-01.bin"))?,
    )
    .map_err(|e| e.to_string())?;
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
