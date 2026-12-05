//! C64 host machine: bus, PLA, CIAs, VIC-II timing, PSID driver and boot.

#![no_std]

extern crate alloc;

pub mod cia;
pub mod dump;
pub mod psid;
pub mod session;
pub mod vic;

use core::fmt;

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use sidra_cpu::{Bus, Cpu};

/// One of the three C64 ROM images.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rom {
    Basic,
    Kernal,
    Chargen,
}

impl Rom {
    /// The image size in bytes.
    pub const fn size(self) -> usize {
        match self {
            Rom::Basic | Rom::Kernal => 0x2000,
            Rom::Chargen => 0x1000,
        }
    }
}

/// A ROM image whose length is not [`Rom::size`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RomError {
    pub rom: Rom,
    pub len: usize,
}

impl fmt::Display for Rom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Rom::Basic => "BASIC",
            Rom::Kernal => "KERNAL",
            Rom::Chargen => "character",
        })
    }
}

impl fmt::Display for RomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { rom, len } = self;
        write!(f, "the {rom} ROM is {len} bytes, expected {}", rom.size())
    }
}

impl core::error::Error for RomError {}

/// A KERNAL release, told apart by its version byte at `$FF80`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernalRevision {
    /// 901227-01 (`$AA`): no PAL/NTSC detection.
    Rev1,
    /// 901227-02 (`$00`).
    Rev2,
    /// 901227-03 (`$03`), the reference.
    Rev3,
    Unknown(u8),
}

impl fmt::Display for KernalRevision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rev1 => f.write_str("KERNAL rev 1 (901227-01)"),
            Self::Rev2 => f.write_str("KERNAL rev 2 (901227-02)"),
            Self::Rev3 => f.write_str("KERNAL rev 3 (901227-03)"),
            Self::Unknown(version) => {
                write!(f, "unknown KERNAL (version byte ${version:02X} at $FF80)")
            }
        }
    }
}

/// The BASIC, KERNAL and character generator ROMs, validated by size.
#[derive(Clone)]
pub struct Roms {
    basic: Box<[u8]>,
    kernal: Box<[u8]>,
    chargen: Box<[u8]>,
}

impl Roms {
    pub fn new(basic: &[u8], kernal: &[u8], chargen: &[u8]) -> Result<Self, RomError> {
        let image = |rom: Rom, bytes: &[u8]| {
            if bytes.len() == rom.size() {
                Ok(Box::from(bytes))
            } else {
                Err(RomError {
                    rom,
                    len: bytes.len(),
                })
            }
        };
        Ok(Self {
            basic: image(Rom::Basic, basic)?,
            kernal: image(Rom::Kernal, kernal)?,
            chargen: image(Rom::Chargen, chargen)?,
        })
    }

    pub fn kernal_revision(&self) -> KernalRevision {
        match self.kernal[0x1F80] {
            0xAA => KernalRevision::Rev1,
            0x00 => KernalRevision::Rev2,
            0x03 => KernalRevision::Rev3,
            other => KernalRevision::Unknown(other),
        }
    }
}

/// The per-cycle signal lines. Each chip drives its own outputs when it ticks; `true` means
/// asserted (low on the pin), except `ba`, which is `true` while the bus is available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lines {
    pub ba: bool,
    pub irq_vic: bool,
    pub irq_cia1: bool,
    pub nmi_cia2: bool,
    pub restore: bool,
    /// The CIAs' TOD pin: high in the cycle of a power-line tick (see [`Config::power_line`]).
    pub tod: bool,
    /// The byte the VIC-II left on the data bus in φ1, which unmapped I/O reads return.
    pub phi1: u8,
}

impl Default for Lines {
    fn default() -> Self {
        Self {
            ba: true,
            irq_vic: false,
            irq_cia1: false,
            nmi_cia2: false,
            restore: false,
            tod: false,
            phi1: 0xFF,
        }
    }
}

/// A chip clocked every φ2 cycle (the VIC-II and both CIAs), with its register file.
pub trait Chip {
    /// Advances one cycle, updating the lines this chip drives.
    fn tick(&mut self, cycle: u64, lines: &mut Lines);
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, value: u8);

    /// The port A pins as driven, inputs pulled high; CIA2's bits 0–1 select the VIC-II bank.
    fn port_a(&self) -> u8 {
        0xFF
    }
}

/// The 16 KB the VIC-II addresses: RAM in the selected bank, with the character ROM at
/// `$1000–$1FFF` of banks 0 and 2.
#[derive(Clone, Copy)]
pub struct VideoBank<'a> {
    ram: &'a [u8],
    chargen: &'a [u8],
    bank: u8,
}

impl<'a> VideoBank<'a> {
    /// Bank `bank` (0–3, from `$0000` up) of the 64 KB `ram`, with the 4 KB `chargen`.
    pub fn new(ram: &'a [u8], chargen: &'a [u8], bank: u8) -> Self {
        Self { ram, chargen, bank }
    }

    /// The byte at the 14-bit address `addr`.
    pub fn read(&self, addr: u16) -> u8 {
        let addr = usize::from(addr & 0x3FFF);
        if self.bank & 1 == 0 && addr & 0x3000 == 0x1000 {
            self.chargen[addr & 0x0FFF]
        } else {
            self.ram[usize::from(self.bank & 3) << 14 | addr]
        }
    }
}

/// The VIC-II's view of the board: a [`Chip`] that also fetches from video memory.
pub trait Video: Chip {
    /// Advances one cycle like [`Chip::tick`], fetching sprite data through `bank`.
    fn tick_video(&mut self, cycle: u64, lines: &mut Lines, bank: VideoBank<'_>) {
        let _ = bank;
        self.tick(cycle, lines);
    }
}

/// A bank of SIDs clocked lazily: [`Sid::catch_up`] brings every chip to `cycle` before any
/// access. `chip` 0 is the main SID at `$D400`; the rest follow [`Config::extra_sids`].
pub trait Sid {
    fn catch_up(&mut self, cycle: u64);
    fn read(&mut self, chip: u8, reg: u8) -> u8;
    fn write(&mut self, chip: u8, reg: u8, value: u8);
}

/// Watches bus traffic. Both hooks default to nothing, so `()` (or any hook left out) inlines to
/// nothing in the monomorphised machine.
pub trait Observer {
    /// Every SID register write, as `(cycle, chip, reg, value)`.
    fn sid_write(&mut self, _cycle: u64, _chip: u8, _reg: u8, _value: u8) {}

    /// Every I/O access (VIC-II, SID, CIAs), reads included.
    fn io(&mut self, _cycle: u64, _addr: u16, _value: u8, _write: bool) {}
}

impl Observer for () {}

/// The chips on the board, handed to [`Machine::new`].
#[derive(Clone)]
pub struct Chips<V, C1, C2, S> {
    pub vic: V,
    pub cia1: C1,
    pub cia2: C2,
    pub sid: S,
}

/// Machine options fixed at power-on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Maps the debug-cartridge exit register at `$D7FF`.
    pub exit_register: bool,
    /// Base addresses of SIDs after the first, as chips 1, 2, …: `$D420–$D7E0` or
    /// `$DE00–$DFE0` on a 32-byte boundary, as PSID v3+ allows.
    pub extra_sids: Vec<u16>,
    /// Cycles a floating `$01` bit 6 or 7 keeps its charge.
    pub fade_cycles: u64,
    /// The RAM contents at power-on.
    pub ram: RamInit,
    /// Lets [`Machine::cold_boot`] boot KERNAL rev 1 or an unknown KERNAL.
    pub any_kernal: bool,
    /// The power line clocking the CIAs' TOD pin.
    pub power_line: PowerLine,
}

/// The power-line frequency against the system clock: the machine pulses [`Lines::tod`] `hz` times
/// every `clock_hz` cycles, spaced as evenly as whole cycles allow. VICE adds random jitter
/// (`ciacore_inttod`); sidra stays deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerLine {
    pub clock_hz: u32,
    pub hz: u32,
}

impl PowerLine {
    /// A PAL C64 (VICE `C64_PAL_CYCLES_PER_SEC`) on a 50 Hz power line.
    pub const PAL: Self = Self {
        clock_hz: 985_248,
        hz: 50,
    };
    /// An NTSC C64 (VICE `C64_NTSC_CYCLES_PER_SEC`, also the old NTSC's) on a 60 Hz power line.
    pub const NTSC: Self = Self {
        clock_hz: 1_022_730,
        hz: 60,
    };
}

impl Default for Config {
    fn default() -> Self {
        Self {
            exit_register: false,
            extra_sids: Vec::new(),
            fade_cycles: FADE_CYCLES,
            ram: RamInit::default(),
            any_kernal: false,
            power_line: PowerLine::PAL,
        }
    }
}

/// The power-on RAM pattern, after VICE's `ram_init_with_pattern` (`ram.c`). The defaults are
/// x64sc's (`testprogs/c64/raminitpattern`): `00 00 FF FF FF FF 00 00 …`, inverted every 16K.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RamInit {
    /// The first byte of the base pattern.
    pub start_value: u8,
    /// The base pattern inverts every this many bytes; 0 never.
    pub value_invert: u32,
    /// Shifts the base pattern by this many bytes.
    pub value_offset: u32,
    /// The pattern is XORed with `pattern_invert_value` every other this many bytes; 0 never.
    pub pattern_invert: u32,
    pub pattern_invert_value: u8,
    /// With a seed, each bit flips with probability 0.1 % (VICE's `RAMInitRandomChance` 10).
    /// Without one, RAM is the bare pattern.
    pub seed: Option<u64>,
}

impl Default for RamInit {
    fn default() -> Self {
        Self {
            start_value: 0x00,
            value_invert: 4,
            value_offset: 2,
            pattern_invert: 0x4000,
            pattern_invert_value: 0xFF,
            seed: None,
        }
    }
}

impl RamInit {
    fn fill(&self, ram: &mut [u8]) {
        let half = |period: u32, offset: u32| period != 0 && (offset / period) & 1 != 0;
        let mut rng = self.seed.map(SplitMix64);
        for (offset, byte) in (0u32..).zip(ram.iter_mut()) {
            let mut value = self.start_value;
            if half(self.value_invert, offset + self.value_offset) {
                value ^= 0xFF;
            }
            if half(self.pattern_invert, offset) {
                value ^= self.pattern_invert_value;
            }
            if let Some(rng) = &mut rng {
                for bit in 0..8 {
                    if rng.next() % 1000 == 0 {
                        value ^= 1 << bit;
                    }
                }
            }
            *byte = value;
        }
    }
}

/// Sebastiano Vigna's SplitMix64, public domain.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// VICE's `C64_CPU6510_DATA_PORT_FALL_OFF_CYCLES` (`c64.h`), without its random 0–20 % extra.
pub const FADE_CYCLES: u64 = 350_000;

/// A [`Config`] the bus cannot honour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// An extra SID address PSID v3+ does not allow.
    SidAddress(u16),
    /// Two SIDs at one address.
    DuplicateSid(u16),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SidAddress(addr) => write!(f, "a second SID cannot sit at ${addr:04X}"),
            Self::DuplicateSid(addr) => write!(f, "two SIDs at ${addr:04X}"),
        }
    }
}

impl core::error::Error for ConfigError {}

/// Why [`Machine::cold_boot`] failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootError {
    /// The KERNAL had not reached its key-wait loop after this many cycles.
    Timeout(u64),
    /// A KERNAL that is booted only with [`Config::any_kernal`].
    Kernal(KernalRevision),
}

impl fmt::Display for BootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const USE: &str = "use rev 3 (901227-03)";
        match self {
            Self::Timeout(cycles) => {
                write!(f, "the KERNAL did not reach READY. within {cycles} cycles")
            }
            Self::Kernal(revision @ KernalRevision::Unknown(_)) => write!(f, "{revision}; {USE}"),
            Self::Kernal(revision) => write!(f, "{revision} is not booted by default; {USE}"),
        }
    }
}

impl core::error::Error for BootError {}

/// Why a PRG cannot be loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrgError {
    /// Shorter than its two-byte load address.
    NoLoadAddress,
    /// It would end before this address, past `$FFFF`.
    TooLong(usize),
}

impl fmt::Display for PrgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLoadAddress => f.write_str("PRG has no load address"),
            Self::TooLong(end) => write!(f, "PRG runs past $FFFF to ${:05X}", end - 1),
        }
    }
}

impl core::error::Error for PrgError {}

/// How a T1 testprog run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestOutcome {
    /// The program wrote this code to `$D7FF`.
    Exit(u8),
    /// The cycle limit passed first.
    Timeout,
}

/// The first instruction of KERNAL rev 3's wait-for-key loop, where BASIC sits at `READY.`.
pub const IDLE_LOOP: u16 = 0xE5CD;

/// The C64, stepped strictly per φ2 cycle: each cycle the VIC-II, CIA1 and CIA2 tick, then the
/// CPU makes its one bus access. A clone is a snapshot: assigning it back restores the machine
/// exactly.
#[derive(Clone)]
pub struct Machine<V, C1, C2, S, O = ()> {
    pub cpu: Cpu,
    mem: Memory,
    chips: Chips<V, C1, C2, S>,
    observer: O,
    lines: Lines,
    cycle: u64,
    power_line: PowerLine,
    /// Power-line phase: `hz` added per cycle, a TOD pulse each time it passes `clock_hz`.
    power_line_phase: u32,
}

/// Everything behind the bus that is not a chip.
#[derive(Clone)]
struct Memory {
    ram: Box<[u8]>,
    roms: Roms,
    /// `$D800–$DBFF`: 1K × 4 bits; the upper bits of a read are whatever the bus holds.
    colour: Box<[u8]>,
    port: Port,
    banks: Banks,
    sids: SidMap,
    exit_register: bool,
    exit_code: Option<u8>,
    any_kernal: bool,
}

/// Which SID answers each 32-byte slot of `$D400–$D7FF` (slots 0–31) and `$DE00–$DFFF`
/// (slots 32–47). Every `$D4–$D7` slot not claimed by an extra SID mirrors chip 0.
#[derive(Clone)]
struct SidMap([Option<u8>; 48]);

impl SidMap {
    fn new(extra: &[u16]) -> Result<Self, ConfigError> {
        let mut slots = [None; 48];
        slots[..32].fill(Some(0));
        let mut claimed = [false; 48];
        for (chip, &addr) in (1u8..).zip(extra) {
            let slot = Self::slot(addr)
                .filter(|&s| addr & 0x1F == 0 && s != 0)
                .ok_or(ConfigError::SidAddress(addr))?;
            if claimed[slot] {
                return Err(ConfigError::DuplicateSid(addr));
            }
            claimed[slot] = true;
            slots[slot] = Some(chip);
        }
        Ok(Self(slots))
    }

    fn slot(addr: u16) -> Option<usize> {
        match addr {
            0xD400..=0xD7FF => Some(usize::from(addr - 0xD400) >> 5),
            0xDE00..=0xDFFF => Some(32 + (usize::from(addr - 0xDE00) >> 5)),
            _ => None,
        }
    }

    fn chip(&self, addr: u16) -> Option<u8> {
        Self::slot(addr).and_then(|s| self.0[s])
    }
}

/// The 6510 I/O port at `$00` (direction) and `$01` (data), after VICE's `c64pla.c` and
/// `zero_read`/`zero_store` in `c64memsc.c`, with no cassette connected.
#[derive(Clone)]
struct Port {
    dir: u8,
    data: u8,
    /// The level each pin last drove as an output.
    driven: u8,
    /// Bits 6–7 left floating with a charge, which they hold through `deadline[bit - 6]`.
    charge: u8,
    deadline: [u64; 2],
    fade: u64,
}

impl Port {
    /// LORAM, HIRAM, CHAREN and the cassette sense have pull-ups; bits 3, 5, 6 and 7 do not.
    const PULLUP: u8 = 0x17;

    fn new(fade: u64) -> Self {
        Self {
            dir: 0,
            data: 0,
            driven: 0,
            charge: 0,
            deadline: [0; 2],
            fade,
        }
    }

    fn read(&self, cycle: u64) -> u8 {
        let mut value = (self.data | !self.dir) & (self.driven | Self::PULLUP);
        if self.dir & 0x20 == 0 {
            value &= !0x20;
        }
        for (i, bit) in [0x40u8, 0x80].into_iter().enumerate() {
            if self.dir & bit == 0 {
                let held = cycle <= self.deadline[i];
                value = (value & !bit) | if held { self.charge & bit } else { 0 };
            }
        }
        value
    }

    fn write_dir(&mut self, cycle: u64, value: u8) {
        for (i, bit) in [0x40u8, 0x80].into_iter().enumerate() {
            if self.dir & !value & bit != 0 {
                self.charge = (self.charge & !bit) | (self.data & bit);
                self.deadline[i] = cycle + self.fade;
            }
        }
        self.dir = value;
        self.latch();
    }

    fn write_data(&mut self, value: u8) {
        self.data = value;
        self.latch();
    }

    fn latch(&mut self) {
        self.driven = (self.driven & !self.dir) | (self.data & self.dir);
    }

    /// LORAM, HIRAM and CHAREN as the PLA sees them: inputs float high.
    fn lhc(&self) -> u8 {
        (!self.dir | self.data) & 7
    }
}

/// What the PLA maps into the CPU's view for the current `$01`.
#[derive(Clone, Copy)]
struct Banks {
    basic: bool,
    kernal: bool,
    d000: D000,
}

/// What `$D000–$DFFF` shows the CPU.
#[derive(Clone, Copy, PartialEq, Eq)]
enum D000 {
    Ram,
    Io,
    Chargen,
}

impl Banks {
    /// C64PRG10 p. 264 with GAME = EXROM = 1.
    fn new(lhc: u8) -> Self {
        let (loram, hiram, charen) = (lhc & 1 != 0, lhc & 2 != 0, lhc & 4 != 0);
        Self {
            basic: loram && hiram,
            kernal: hiram,
            d000: match (loram || hiram, charen) {
                (false, _) => D000::Ram,
                (true, true) => D000::Io,
                (true, false) => D000::Chargen,
            },
        }
    }
}

impl<V: Video, C1: Chip, C2: Chip, S: Sid, O: Observer> Machine<V, C1, C2, S, O> {
    pub fn new(
        cpu: Cpu,
        roms: Roms,
        config: Config,
        chips: Chips<V, C1, C2, S>,
        observer: O,
    ) -> Result<Self, ConfigError> {
        let sids = SidMap::new(&config.extra_sids)?;
        let port = Port::new(config.fade_cycles);
        let mut ram = vec![0; 0x10000].into_boxed_slice();
        config.ram.fill(&mut ram);
        Ok(Self {
            cpu,
            mem: Memory {
                ram,
                roms,
                colour: vec![0; 0x400].into_boxed_slice(),
                banks: Banks::new(port.lhc()),
                port,
                sids,
                exit_register: config.exit_register,
                any_kernal: config.any_kernal,
                exit_code: None,
            },
            chips,
            observer,
            lines: Lines::default(),
            cycle: 0,
            power_line: config.power_line,
            power_line_phase: 0,
        })
    }

    /// φ2 cycles since power-on.
    pub fn cycle(&self) -> u64 {
        self.cycle
    }

    /// The KERNAL ROM shows at `$E000–$FFFF` (the `$01` port's HIRAM line is high).
    pub fn kernal_mapped(&self) -> bool {
        self.mem.banks.kernal
    }

    /// The 64K of RAM, including what lies under ROM and I/O.
    pub fn ram(&self) -> &[u8] {
        &self.mem.ram
    }

    /// The 64K of RAM, including what lies under ROM and I/O.
    pub fn ram_mut(&mut self) -> &mut [u8] {
        &mut self.mem.ram
    }

    pub fn vic(&self) -> &V {
        &self.chips.vic
    }

    pub fn cia1(&self) -> &C1 {
        &self.chips.cia1
    }

    pub fn cia2(&self) -> &C2 {
        &self.chips.cia2
    }

    pub fn sid(&self) -> &S {
        &self.chips.sid
    }

    /// The SIDs, to drain the audio they rendered up to [`Machine::cycle`].
    pub fn sid_mut(&mut self) -> &mut S {
        &mut self.chips.sid
    }

    pub fn observer(&self) -> &O {
        &self.observer
    }

    /// The last value written to the `$D7FF` exit register, when [`Config::exit_register`]
    /// maps it: `$00` for pass, `$FF` for fail by the debug-cartridge convention.
    pub fn exit_code(&self) -> Option<u8> {
        self.mem.exit_code
    }

    /// Presses or releases the RESTORE key, which drives NMI alongside CIA2.
    pub fn set_restore(&mut self, pressed: bool) {
        self.lines.restore = pressed;
    }

    /// Pulls RESET and runs until the KERNAL reaches its key-wait loop at [`IDLE_LOOP`], with
    /// BASIC showing `READY.`, or `limit` cycles have passed.
    pub fn cold_boot(&mut self, limit: u64) -> Result<(), BootError> {
        match self.mem.roms.kernal_revision() {
            KernalRevision::Rev2 | KernalRevision::Rev3 => {}
            _ if self.mem.any_kernal => {}
            other => return Err(BootError::Kernal(other)),
        }
        self.cpu.reset();
        match self.run_until(limit, |m| m.cpu.regs.pc == IDLE_LOOP) {
            true => Ok(()),
            false => Err(BootError::Timeout(limit)),
        }
    }

    /// Runs until `stop` returns true at an instruction boundary (the machine as the next
    /// opcode fetch sees it) or `limit` cycles have passed; true when `stop` ended the run.
    pub fn run_until(&mut self, limit: u64, mut stop: impl FnMut(&Self) -> bool) -> bool {
        let end = self.cycle + limit;
        let mut stopped = false;
        while self.cycle < end && !stopped {
            // A fetch stalled by RDY stays at the boundary; `stop` sees it once.
            let fetching = self.cpu.at_boundary();
            self.tick();
            stopped = !fetching && self.cpu.at_boundary() && stop(self);
        }
        self.chips.sid.catch_up(self.cycle);
        stopped
    }

    /// Loads `prg` at its load address and types `RUN`, leaving what VICE's autostart (inject
    /// into RAM) leaves: BASIC's variable, array and free-space pointers (`$2D`, `$2F`, `$31`)
    /// point past the program, and `RUN` and RETURN wait in the keyboard buffer (`$0277`,
    /// count in `$C6`). Call it at `READY.`, after [`Machine::cold_boot`].
    pub fn autostart(&mut self, prg: &[u8]) -> Result<(), PrgError> {
        let [lo, hi, body @ ..] = prg else {
            return Err(PrgError::NoLoadAddress);
        };
        let start = usize::from(u16::from_le_bytes([*lo, *hi]));
        let end = start + body.len();
        if end > 0x10000 {
            return Err(PrgError::TooLong(end));
        }
        let ram = self.ram_mut();
        ram[start..end].copy_from_slice(body);
        // A program ending at $FFFF leaves the pointers at $0000, as the KERNAL's load does.
        let pointer_value = (end as u16).to_le_bytes();
        for pointer in [0x2D, 0x2F, 0x31] {
            ram[pointer..pointer + 2].copy_from_slice(&pointer_value);
        }
        ram[0x0277..0x027B].copy_from_slice(b"RUN\r");
        ram[0xC6] = 4;
        Ok(())
    }

    /// Runs until the program writes the `$D7FF` exit register (see [`Config::exit_register`])
    /// or `limit` cycles have passed.
    pub fn run_test(&mut self, limit: u64) -> TestOutcome {
        self.run_until(limit, |m| m.exit_code().is_some());
        self.exit_code()
            .map_or(TestOutcome::Timeout, TestOutcome::Exit)
    }

    /// Runs `cycles` φ2 cycles.
    pub fn run(&mut self, cycles: u64) {
        for _ in 0..cycles {
            self.tick();
        }
        self.chips.sid.catch_up(self.cycle);
    }

    fn tick(&mut self) {
        let cycle = self.cycle;
        self.power_line_phase += self.power_line.hz;
        self.lines.tod = self.power_line_phase >= self.power_line.clock_hz;
        if self.lines.tod {
            self.power_line_phase -= self.power_line.clock_hz;
        }
        let bank = VideoBank::new(
            &self.mem.ram,
            &self.mem.roms.chargen,
            !self.chips.cia2.port_a() & 3,
        );
        self.chips.vic.tick_video(cycle, &mut self.lines, bank);
        self.chips.cia1.tick(cycle, &mut self.lines);
        self.chips.cia2.tick(cycle, &mut self.lines);
        self.cpu.step(&mut Wires {
            mem: &mut self.mem,
            chips: &mut self.chips,
            observer: &mut self.observer,
            lines: self.lines,
            cycle,
        });
        self.cycle += 1;
    }
}

/// The CPU's view of the machine for one cycle.
struct Wires<'a, V, C1, C2, S, O> {
    mem: &'a mut Memory,
    chips: &'a mut Chips<V, C1, C2, S>,
    observer: &'a mut O,
    lines: Lines,
    cycle: u64,
}

impl<V: Video, C1: Chip, C2: Chip, S: Sid, O: Observer> Wires<'_, V, C1, C2, S, O> {
    fn io_read(&mut self, addr: u16) -> u8 {
        let value = match addr >> 8 {
            0xD0..=0xD3 => self.chips.vic.read(addr),
            0xDC => self.chips.cia1.read(addr),
            0xDD => self.chips.cia2.read(addr),
            0xD8..=0xDB => {
                return self.lines.phi1 & 0xF0 | self.mem.colour[addr as usize & 0x3FF];
            }
            // $D4–$D7, $DE and $DF.
            _ => match self.mem.sids.chip(addr) {
                Some(chip) => {
                    self.chips.sid.catch_up(self.cycle);
                    self.chips.sid.read(chip, addr as u8 & 0x1F)
                }
                None => return self.lines.phi1,
            },
        };
        self.observer.io(self.cycle, addr, value, false);
        value
    }

    fn io_write(&mut self, addr: u16, value: u8) {
        if addr == 0xD7FF && self.mem.exit_register {
            self.mem.exit_code = Some(value);
            return;
        }
        match addr >> 8 {
            0xD0..=0xD3 => self.chips.vic.write(addr, value),
            0xDC => self.chips.cia1.write(addr, value),
            0xDD => self.chips.cia2.write(addr, value),
            0xD8..=0xDB => return self.mem.colour[addr as usize & 0x3FF] = value & 0x0F,
            _ => match self.mem.sids.chip(addr) {
                Some(chip) => {
                    let reg = addr as u8 & 0x1F;
                    self.chips.sid.catch_up(self.cycle);
                    self.chips.sid.write(chip, reg, value);
                    self.observer.sid_write(self.cycle, chip, reg, value);
                }
                None => return,
            },
        }
        self.observer.io(self.cycle, addr, value, true);
    }
}

impl<V: Video, C1: Chip, C2: Chip, S: Sid, O: Observer> Bus for Wires<'_, V, C1, C2, S, O> {
    fn read(&mut self, addr: u16) -> u8 {
        let mem = &*self.mem;
        let banks = mem.banks;
        match addr >> 12 {
            0x0 if addr == 0 => mem.port.dir,
            0x0 if addr == 1 => mem.port.read(self.cycle),
            0xA | 0xB if banks.basic => mem.roms.basic[addr as usize & 0x1FFF],
            0xD if banks.d000 == D000::Io => self.io_read(addr),
            0xD if banks.d000 == D000::Chargen => mem.roms.chargen[addr as usize & 0x0FFF],
            0xE | 0xF if banks.kernal => mem.roms.kernal[addr as usize & 0x1FFF],
            _ => mem.ram[addr as usize],
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0 | 1 => {
                let port = &mut self.mem.port;
                if addr == 0 {
                    port.write_dir(self.cycle, value);
                } else {
                    port.write_data(value);
                }
                self.mem.banks = Banks::new(port.lhc());
            }
            0xD000..=0xDFFF if self.mem.banks.d000 == D000::Io => self.io_write(addr, value),
            _ => self.mem.ram[addr as usize] = value,
        }
    }

    fn rdy(&self) -> bool {
        self.lines.ba
    }

    fn irq(&self) -> bool {
        self.lines.irq_vic || self.lines.irq_cia1
    }

    fn nmi(&self) -> bool {
        self.lines.nmi_cia2 || self.lines.restore
    }
}
