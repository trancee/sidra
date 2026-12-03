//! T1: CPU suites run in-process against `sidra-cpu`, and the Lorenz suite against
//! `sidra-machine` (spec §4).

pub mod dormann;
pub mod lorenz;
pub mod nestest;
pub mod vice;

use std::path::Path;

use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chips, Config, Machine, PowerLine, Roms, Sid};

/// The T1 programs read no SID register.
#[derive(Clone)]
pub struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

pub type C64 = Machine<Vic, Cia, Cia, NoSid>;

/// Enough for the KERNAL's RAM test and BASIC's banner (about 2.5M cycles on PAL).
const BOOT_LIMIT: u64 = 5_000_000;

/// A C64 with both CIAs of model `cia`, VIC-II `vic` and the `$D7FF` exit register,
/// cold-booted to `READY.` with the ROMs in `dir`.
pub fn boot(dir: &Path, cia: CiaModel, vic: Revision) -> Result<C64, String> {
    let read = |name: &str| {
        std::fs::read(dir.join(name)).map_err(|e| format!("{}: {e}", dir.join(name).display()))
    };
    let roms = Roms::new(
        &read("basic.901226-01.bin")?,
        &read("kernal.901227-03.bin")?,
        &read("characters.901225-01.bin")?,
    )
    .map_err(|e| e.to_string())?;
    let chips = Chips {
        vic: Vic::new(vic),
        cia1: Cia::new(cia, Output::Irq),
        cia2: Cia::new(cia, Output::Nmi),
        sid: NoSid,
    };
    let config = Config {
        exit_register: true,
        power_line: match vic {
            Revision::Mos6569 => PowerLine::PAL,
            Revision::Mos6567R8 | Revision::Mos6567R56A => PowerLine::NTSC,
        },
        ..Config::default()
    };
    let mut c64 = Machine::new(Cpu::new(Regs::default()), roms, config, chips, ())
        .map_err(|e| format!("{e:?}"))?;
    c64.cold_boot(BOOT_LIMIT).map_err(|e| e.to_string())?;
    Ok(c64)
}

/// Runs every in-scope Dormann suite from `verification/suites.toml`, nestest and the Lorenz
/// suite, and reports one line per suite or program, excluded ones included. The flag is false when any suite failed.
pub fn run(root: &Path) -> Result<(Vec<String>, bool), String> {
    let suites = crate::read_toml(&root.join("verification/suites.toml"))?;
    let dormann = suites
        .get("dormann")
        .and_then(|d| d.as_table())
        .ok_or("suites.toml: missing [dormann]")?;
    let dir = root.join(
        dormann
            .get("path")
            .and_then(|p| p.as_str())
            .ok_or("suites.toml: missing dormann.path")?,
    );
    let empty = toml::Table::new();
    let nmos = dormann
        .get("nmos_traps")
        .and_then(|n| n.as_table())
        .unwrap_or(&empty);
    let mut lines = Vec::new();
    let mut ok = true;
    for name in dormann
        .get("in_scope")
        .and_then(|s| s.as_array())
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str())
    {
        let traps: Vec<u16> = nmos
            .get(name)
            .and_then(|t| t.as_array())
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_integer().and_then(|t| u16::try_from(t).ok()))
            .collect();
        let result = dormann::check(&dir, name, &traps).unwrap_or_else(|err| {
            ok = false;
            err
        });
        lines.push(format!("verify t1: dormann {name}: {result}"));
    }
    for (name, reason) in dormann
        .get("excluded")
        .and_then(|e| e.as_table())
        .into_iter()
        .flatten()
    {
        let reason = reason.as_str().unwrap_or_default();
        lines.push(format!("verify t1: dormann {name}: excluded ({reason})"));
    }
    let nestest = nestest::check(root).unwrap_or_else(|e| {
        ok = false;
        e
    });
    lines.push(format!("verify t1: nestest: {nestest}"));
    let (lorenz, passed) =
        lorenz::check(root).unwrap_or_else(|e| (vec![format!("verify t1: lorenz: {e}")], false));
    lines.extend(lorenz);
    let (vice, vice_passed) =
        vice::check(root).unwrap_or_else(|e| (vec![format!("verify t1: vice: {e}")], false));
    lines.extend(vice);
    Ok((lines, ok && passed && vice_passed))
}
