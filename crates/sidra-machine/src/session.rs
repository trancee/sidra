//! Loading a tune into a machine booted once, and switching subtunes (spec §3.3–§3.5).

use core::fmt;

use sidra_cpu::{Cpu, Regs};
use sidra_sidfile::{SidFile, SidModel, VideoStandard};

use crate::cia::{Cia, CiaModel, Output};
use crate::psid::{DriverError, Psid};
use crate::vic::{Revision, Standard, Vic};
use crate::{BootError, Chips, Config, ConfigError, Machine, Observer, PowerLine, Roms, Sid};

/// Enough for the KERNAL's RAM test and BASIC's banner (about 2.5M cycles on PAL).
const BOOT_LIMIT: u64 = 5_000_000;

/// Chip choices the user made, which win over the tune's defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    /// SID #1's model.
    pub sid_model: Option<SidModel>,
    /// Both CIAs' model.
    pub cia: Option<CiaModel>,
    pub standard: Option<Standard>,
    pub vic: Option<Revision>,
}

/// The chips a tune runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hardware {
    /// SID #1's effective model: [`SidModel::Mos6581`] or [`SidModel::Mos8580`].
    pub sid_model: SidModel,
    pub cia: CiaModel,
    pub standard: Standard,
    pub vic: Revision,
}

impl Hardware {
    /// The chips for `tune`: SID #1 from the header (6581 when unknown or either), the CIA
    /// that shipped with that SID (6526 with a 6581, 6526A with an 8580), PAL unless the tune
    /// is NTSC-only, and the standard's usual VIC-II. Each override wins over its default.
    pub fn for_tune(tune: &SidFile, overrides: Overrides) -> Self {
        let sid_model = match overrides.sid_model.unwrap_or(tune.chips[0].model) {
            SidModel::Mos8580 => SidModel::Mos8580,
            _ => SidModel::Mos6581,
        };
        let cia = overrides.cia.unwrap_or(match sid_model {
            SidModel::Mos8580 => CiaModel::Mos6526A,
            _ => CiaModel::Mos6526,
        });
        let standard = overrides.standard.unwrap_or(match tune.video_standard {
            VideoStandard::Ntsc => Standard::Ntsc,
            _ => Standard::Pal,
        });
        let vic = overrides.vic.unwrap_or(Revision::from(standard));
        Self {
            sid_model,
            cia,
            standard,
            vic,
        }
    }
}

/// Why a tune could not be loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LoadError {
    Config(ConfigError),
    Boot(BootError),
    Driver(DriverError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(e) => write!(f, "{e}"),
            Self::Boot(e) => write!(f, "{e}"),
            Self::Driver(e) => write!(f, "{e}"),
        }
    }
}

impl core::error::Error for LoadError {}

/// A PSID tune loaded into a machine that was cold-booted once for it. Every subtune starts
/// from the snapshot taken at `READY.`, so it plays exactly as after a fresh load.
#[derive(Clone)]
pub struct Session<S, O = ()> {
    booted: Machine<Vic, Cia, Cia, S, O>,
    machine: Machine<Vic, Cia, Cia, S, O>,
    tune: SidFile,
    standard: Standard,
    psid: Psid,
}

impl<S: Sid + Clone, O: Observer + Clone> Session<S, O> {
    /// Builds the machine from `hardware`, boots it to `READY.`, and starts `tune`'s 1-based
    /// `song`. The clock follows `hardware.standard`, whatever `config.power_line` says.
    pub fn new(
        roms: Roms,
        config: Config,
        hardware: Hardware,
        sid: S,
        observer: O,
        tune: &SidFile,
        song: u16,
    ) -> Result<Self, LoadError> {
        let config = Config {
            power_line: match hardware.standard {
                Standard::Pal => PowerLine::PAL,
                Standard::Ntsc => PowerLine::NTSC,
            },
            ..config
        };
        let chips = Chips {
            vic: Vic::new(hardware.vic),
            cia1: Cia::new(hardware.cia, Output::Irq),
            cia2: Cia::new(hardware.cia, Output::Nmi),
            sid,
        };
        let cpu = Cpu::new(Regs::default());
        let mut booted =
            Machine::new(cpu, roms, config, chips, observer).map_err(LoadError::Config)?;
        booted.cold_boot(BOOT_LIMIT).map_err(LoadError::Boot)?;
        let mut machine = booted.clone();
        let psid = machine
            .start_psid(tune, song, hardware.standard)
            .map_err(LoadError::Driver)?;
        Ok(Self {
            booted,
            machine,
            tune: tune.clone(),
            standard: hardware.standard,
            psid,
        })
    }

    /// Restarts from the post-boot snapshot with the 1-based `song`. A refused song leaves the
    /// current one playing.
    pub fn select(&mut self, song: u16) -> Result<(), DriverError> {
        let mut machine = self.booted.clone();
        self.psid = machine.start_psid(&self.tune, song, self.standard)?;
        self.machine = machine;
        Ok(())
    }

    pub fn machine(&self) -> &Machine<Vic, Cia, Cia, S, O> {
        &self.machine
    }

    pub fn machine_mut(&mut self) -> &mut Machine<Vic, Cia, Cia, S, O> {
        &mut self.machine
    }

    /// The driver running the current subtune.
    pub fn psid(&self) -> &Psid {
        &self.psid
    }
}
