//! The PSID driver (§3.7): about a page of our own 6502 code (ADR 0001: no VICE driver bytes)
//! that calls the tune's init routine and then its play routine on every interrupt.

use alloc::vec::Vec;

use alloc::vec;
use core::fmt;
use sidra_sidfile::{Format, Relocation, SidFile, Speed, VideoStandard};

use crate::vic::Standard;
use crate::{Chip, Machine, Observer, PowerLine, Sid, Video};

/// A PSID tune started by [`Machine::start_psid`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Psid {
    page: u8,
    warnings: Vec<Warning>,
    /// The driver byte that turns non-zero when init returns.
    returned: u16,
    started: u64,
    second: u32,
}

impl Psid {
    /// The page the driver occupies.
    pub fn page(&self) -> u8 {
        self.page
    }

    /// Whether init has run for a second of emulated time without returning: the tune is
    /// probably not a PSID, or it needs something the driver does not provide.
    pub fn init_overdue<V: Video, C1: Chip, C2: Chip, S: Sid, O: Observer>(
        &self,
        machine: &Machine<V, C1, C2, S, O>,
    ) -> bool {
        machine.mem.ram[usize::from(self.returned)] == 0
            && machine.cycle - self.started >= u64::from(self.second)
    }

    /// What may go wrong with this tune that the driver could not prevent.
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Something the driver could not rule out when starting a tune.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Warning {
    /// No page was free for the driver (the header says so, or the image covers `$0400–$CFFF`),
    /// so it went to page `$04`, where the tune may overwrite it.
    NoFreePage,
}

/// The driver's page for `tune`, and whether it had to fall back to page `$04`, known without
/// booting. A clean tune gets the highest page in `$04–$CF` outside its image and the BASIC ROM.
pub fn driver_page(tune: &SidFile) -> (u8, Vec<Warning>) {
    let start = u32::from(tune.load_address);
    let end = start + tune.payload.len() as u32;
    let free = |page: &u8| {
        let base = u32::from(*page) << 8;
        !(0xA0..=0xBF).contains(page) && (base + 0x100 <= start || base >= end)
    };
    match tune.relocation {
        Relocation::Pages { start, .. } => (start, Vec::new()),
        Relocation::Clean => match (0x04..=0xCF).rev().find(free) {
            Some(page) => (page, Vec::new()),
            None => (0x04, vec![Warning::NoFreePage]),
        },
        Relocation::NoFreePage => (0x04, vec![Warning::NoFreePage]),
    }
}

/// Why a tune cannot be started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DriverError {
    /// RSID tunes run on the real KERNAL's environment, not the driver's.
    Rsid,
    /// The 1-based song is 0 or beyond the tune's song count.
    NoSuchSong(u16),
}

impl fmt::Display for DriverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rsid => f.write_str("an RSID tune cannot run under the PSID driver"),
            Self::NoSuchSong(song) => write!(f, "the tune has no song {song}"),
        }
    }
}

impl core::error::Error for DriverError {}

/// The `$01` value for calling `addr`: the ROMs and I/O stay mapped unless they cover it.
fn bank(addr: u16) -> u8 {
    match addr {
        ..0xA000 => 0x37,
        0xA000..0xD000 => 0x36,
        0xD000..0xE000 => 0x34,
        0xE000.. => 0x35,
    }
}

/// 6502 code assembled at a fixed address.
struct Asm {
    base: u16,
    code: Vec<u8>,
}

impl Asm {
    fn here(&self) -> u16 {
        self.base + self.code.len() as u16
    }

    fn op(&mut self, opcode: u8, operand: &[u8]) {
        self.code.push(opcode);
        self.code.extend_from_slice(operand);
    }

    fn abs(&mut self, opcode: u8, addr: u16) {
        self.op(opcode, &addr.to_le_bytes());
    }

    fn lda_imm(&mut self, value: u8) {
        self.op(LDA_IMM, &[value]);
    }

    /// Code that takes exactly `cycles` cycles (not 1) and changes only Y and the flags.
    fn pad(&mut self, mut cycles: u32) {
        while cycles >= 12 {
            // LDY #n, then n rounds of DEY and BNE, the last not taken: 5n + 1 cycles.
            let rest = match (cycles - 1) % 5 {
                1 => 6,
                rest => rest,
            };
            let rounds = ((cycles - 1 - rest) / 5).min(255);
            self.op(LDY_IMM, &[rounds as u8]);
            self.op(DEY, &[]);
            self.op(BNE, &[0xFD]);
            cycles -= 5 * rounds + 1;
        }
        if cycles % 2 == 1 {
            self.op(BIT_ZP, &[0x02]);
            cycles -= 3;
        }
        for _ in 0..cycles / 2 {
            self.op(NOP, &[]);
        }
    }

    fn branch(&mut self, opcode: u8, target: u16) {
        let offset = target.wrapping_sub(self.here() + 2) as u8;
        self.op(opcode, &[offset]);
    }

    /// Waits for the raster to reach [`SYNC_LINE`] and then refines the wait to the cycle, so
    /// that the code after it starts a fixed number of cycles (the return value) after the first
    /// cycle in which `$D012` reads [`SYNC_LINE`]. Changes X, Y and the flags. The lines it uses
    /// lie in the top border, where the VIC-II takes no cycles.
    fn sync(&mut self, line: u32) -> u32 {
        // Wait for the bottom lines (256 up), then for line 0, so line 2 is next.
        let bottom = self.here();
        self.abs(BIT, VIC_CONTROL);
        self.branch(BPL, bottom);
        let top = self.here();
        self.abs(BIT, VIC_CONTROL);
        self.branch(BMI, top);
        // A 7-cycle poll: the read that first sees the line comes 0 to 6 cycles into it.
        self.op(LDX_IMM, &[SYNC_LINE]);
        let poll = self.here();
        self.abs(CPX, VIC_RASTER);
        self.branch(BNE, poll);
        // Each step reads the raster where the next line starts for the late cases and delays
        // the early ones by `catch_up`: 0-6, then 3-6, then 5-6, then 6.
        let mut since = 3;
        for (lines, late, catch_up) in [(1, 4, 3), (2, 5, 2), (3, 6, 1)] {
            self.op(INX, &[]);
            let wait = lines * line - late - since - 5;
            self.pad(wait);
            self.abs(CPX, VIC_RASTER);
            let skip = Asm {
                base: 0,
                code: Vec::new(),
            };
            let mut skip = skip;
            skip.pad(catch_up + 1);
            self.op(BEQ, &[skip.code.len() as u8]);
            self.code.extend(skip.code);
            since += 9 + wait;
        }
        6 + since
    }
}

/// The raster line the driver syncs to before calling init.
const SYNC_LINE: u8 = 2;

/// How many cycles after the start of [`SYNC_LINE`] vsid's driver fetches init's first opcode
/// for `song` (measured with VICE 3.10). It walks the speed word one bit per song up to 32,
/// taking longer on whole bytes and on a CIA song; a tune without play skips the walk. Init
/// starts earlier the more banking init's and play's memory configurations need.
fn vsid_init_cycle(standard: Standard, song: u16, speed: Speed, init: u16, play: u16) -> u32 {
    let cost = |addr| match bank(addr) {
        0x37 => 0,
        0x36 => 1,
        0x34 => 6,
        _ => 12,
    };
    let (lag, early) = if play == 0 {
        (0, 60)
    } else {
        let shifts = u32::from(song.min(32)) - 1;
        (
            10 * shifts
                + 3 * (shifts / 8)
                + 4 * u32::from(speed == Speed::Cia)
                + u32::from(song > 32),
            cost(play) + u32::from(bank(init) == 0x37 && bank(play) != 0x37),
        )
    };
    let start = match standard {
        // Line 9, cycle 1.
        Standard::Pal => 7 * 63 + 1,
        // Line 8, cycle 46.
        Standard::Ntsc => 6 * 65 + 46,
    };
    start + lag - early - cost(init)
}

/// Cycles from the RAM IRQ entry to `JSR play`, from play's return to the end of the
/// acknowledgement, and from play's return to the end of the `RTI`: vsid's timing for its idle
/// loop's interrupts, measured with VICE 3.10. vsid acknowledges only after play, so an
/// interrupt that comes due before then is lost, and one play that enables interrupts gets.
const TO_PLAY: u32 = 46;
const AFTER_PLAY: u32 = 40;
/// On the KERNAL's path, through `$0314`, vsid takes this many cycles more to reach play, and
/// one fewer from play's return to the `RTI`.
const KERNAL_PATH: u32 = 7;

fn acked_after_play(cia: bool) -> u32 {
    if cia { 15 } else { 14 }
}
/// Cycles between starting CIA1 timer A and acknowledging the interrupt, which put the timer's
/// phase against init where vsid's is.
const TIMER_LEAD: u32 = 44;

const PAL_FLAG: u16 = 0x02A6;
const CIA1_TA: u16 = 0xDC04;
const CIA1_TB: u16 = 0xDC06;
const CIA1_CRB: u16 = 0xDC0F;
const CIA2_TA: u16 = 0xDD04;
const CIA2_TB: u16 = 0xDD06;
const CIA2_CRA: u16 = 0xDD0E;
const CIA2_CRB: u16 = 0xDD0F;
const CIA1_ICR: u16 = 0xDC0D;
const CIA1_CRA: u16 = 0xDC0E;
const VIC_CONTROL: u16 = 0xD011;
const VIC_RASTER: u16 = 0xD012;
const VIC_IRQ: u16 = 0xD019;
const VIC_IRQ_ENABLE: u16 = 0xD01A;

const AND_IMM: u8 = 0x29;
const BEQ: u8 = 0xF0;
const BIT: u8 = 0x2C;
const BIT_ZP: u8 = 0x24;
const BMI: u8 = 0x30;
const BNE: u8 = 0xD0;
const BPL: u8 = 0x10;
const CPX: u8 = 0xEC;
const DEY: u8 = 0x88;
const INX: u8 = 0xE8;
const NOP: u8 = 0xEA;
const CLI: u8 = 0x58;
const INC: u8 = 0xEE;
const JMP: u8 = 0x4C;
const JSR: u8 = 0x20;
const LDA: u8 = 0xAD;
const LDA_IMM: u8 = 0xA9;
const LDA_ZP: u8 = 0xA5;
const LDX_IMM: u8 = 0xA2;
const LDY_IMM: u8 = 0xA0;
const PHA: u8 = 0x48;
const PLA: u8 = 0x68;
const RTI: u8 = 0x40;
const SEI: u8 = 0x78;
const STA: u8 = 0x8D;
const STA_ZP: u8 = 0x85;
const TAX: u8 = 0xAA;
const TSX: u8 = 0xBA;
const TXS: u8 = 0x9A;
const TAY: u8 = 0xA8;
const TXA: u8 = 0x8A;
const TYA: u8 = 0x98;

/// Enables the play interrupt, CIA1 timer A or the VIC-II raster compare, before init as HVSC's
/// initial environment has it; the interrupt flag still holds it off.
fn enable(asm: &mut Asm, cia: bool) {
    if cia {
        asm.lda_imm(0x81);
        asm.abs(STA, CIA1_ICR);
    } else {
        asm.lda_imm(0x01);
        asm.abs(STA, VIC_IRQ_ENABLE);
    }
}

/// Acknowledges the play interrupt in `ack_cycles(cia)` cycles; it clobbers A.
fn ack(asm: &mut Asm, cia: bool) {
    if cia {
        asm.abs(LDA, CIA1_ICR);
    } else {
        asm.lda_imm(0x01);
        asm.abs(STA, VIC_IRQ);
    }
}

fn ack_cycles(cia: bool) -> u32 {
    if cia { 4 } else { 6 }
}

/// Saves `$01`, banks in and calls play, then restores `$01` and acknowledges, at
/// `acked_after_play(cia)` cycles after play returns. Whatever came due during play is dropped.
fn call_play(asm: &mut Asm, play: u16, cia: bool, ack_early: u32) {
    asm.op(LDA_ZP, &[0x01]);
    asm.op(PHA, &[]);
    asm.lda_imm(bank(play));
    asm.op(STA_ZP, &[0x01]);
    asm.abs(JSR, play);
    asm.op(PLA, &[]);
    asm.abs(STA, 0x0001);
    asm.pad(acked_after_play(cia) - 8 - ack_cycles(cia) - ack_early);
    ack(asm, cia);
}

impl<V: Video, C1: Chip, C2: Chip, S: Sid, O: Observer> Machine<V, C1, C2, S, O> {
    /// Loads `tune`, installs the driver and points the CPU at it, which calls init for the
    /// 1-based `song` and then play on every interrupt. Call it at an instruction boundary on a
    /// booted machine (at `READY.`, after [`Machine::cold_boot`]).
    pub fn start_psid(
        &mut self,
        tune: &SidFile,
        song: u16,
        standard: Standard,
    ) -> Result<Psid, DriverError> {
        let (Format::Psid, Some(init)) = (tune.format, tune.init_address) else {
            return Err(DriverError::Rsid);
        };
        if !(1..=tune.songs).contains(&song) {
            return Err(DriverError::NoSuchSong(song));
        }
        // RAM as vsid leaves it for init: zeros below `$0800`, then `$FF` in the low half of
        // every page and `$00` in the high half, whatever the boot wrote. The KERNAL's IRQ,
        // BRK and NMI vectors stay, for a tune without play.
        for (addr, byte) in (0..).zip(self.mem.ram.iter_mut()) {
            if addr < 2 || (0x0314..0x031A).contains(&addr) {
                continue;
            }
            *byte = if addr < 0x0800 || addr & 0x80 != 0 {
                0x00
            } else {
                0xFF
            };
        }
        let load = usize::from(tune.load_address);
        self.mem.ram[load..load + tune.payload.len()].copy_from_slice(&tune.payload);
        let (page, warnings) = driver_page(tune);
        let mut asm = Asm {
            base: u16::from(page) << 8,
            code: Vec::new(),
        };
        let play = tune.play_address;
        // A VBI tune made for the other standard keeps its own rate, from the CIA instead.
        let (cia, latch) = match (tune.speed(song), tune.video_standard, standard) {
            (Speed::Vbi, VideoStandard::Ntsc, Standard::Pal) => (true, 0x3FFB_u16),
            (Speed::Vbi, VideoStandard::Pal, Standard::Ntsc) => (true, 0x5021),
            (speed, _, Standard::Pal) => (speed == Speed::Cia, 0x4025),
            (speed, _, Standard::Ntsc) => (speed == Speed::Cia, 0x4295),
        };

        let vectors = (play != 0).then(|| {
            // The IRQ handler. From RAM `$FFFE`, where the idle loop takes interrupts with the
            // KERNAL banked out: push A, X and Y and leave the stack pointer in X, as the
            // KERNAL's `$FF48` does, then wait so play is called when vsid calls it.
            let raw_irq = asm.here();
            asm.op(PHA, &[]);
            asm.op(TXA, &[]);
            asm.op(PHA, &[]);
            asm.op(TYA, &[]);
            asm.op(PHA, &[]);
            asm.op(TSX, &[]);
            // Less the pushes and TSX here and the `$01` save and bank below.
            asm.pad(TO_PLAY - 15 - 6 - 5);
            call_play(&mut asm, play, cia, 0);
            // The time after play sets the idle loop's phase against the next interrupt.
            let after = AFTER_PLAY - acked_after_play(cia) - 22;
            asm.pad(after);
            let pull = asm.here();
            asm.op(PLA, &[]);
            asm.op(TAY, &[]);
            asm.op(PLA, &[]);
            asm.op(TAX, &[]);
            asm.op(PLA, &[]);
            asm.op(RTI, &[]);
            // From the KERNAL's `$FF48`, by `$0314`, one cycle shorter after play.
            let kernal_irq = asm.here();
            asm.pad(KERNAL_PATH);
            let early = 4_u32.saturating_sub(after);
            call_play(&mut asm, play, cia, early);
            asm.pad(after + early - 4);
            asm.abs(JMP, pull);
            (kernal_irq, raw_irq)
        });

        // RESTORE and CIA2 NMIs return at once, through either vector.
        let nmi = asm.here();
        asm.op(RTI, &[]);

        let entry = asm.here();
        asm.op(SEI, &[]);
        asm.op(LDX_IMM, &[0xFF]);
        asm.op(TXS, &[]);
        asm.lda_imm(0x7F);
        asm.abs(STA, CIA1_ICR);
        asm.abs(LDA, CIA1_ICR);
        let [lo, hi] = latch.to_le_bytes();
        asm.lda_imm(lo);
        asm.abs(STA, CIA1_TA);
        asm.lda_imm(hi);
        asm.abs(STA, CIA1_TA + 1);
        asm.lda_imm(0x10);
        asm.abs(STA, CIA1_CRA);
        asm.abs(LDA, VIC_CONTROL);
        asm.op(AND_IMM, &[0x7F]);
        asm.abs(STA, VIC_CONTROL);
        asm.lda_imm(0x00);
        asm.abs(STA, VIC_RASTER);
        enable(&mut asm, cia);
        // Call init where vsid's driver does in the frame (T0, §4.1). Timer A starts and the
        // interrupt is acknowledged a fixed time before: the start, the acknowledgement, the bank
        // switch and the register set-up take `lead` cycles up to init's first fetch.
        let synced = asm.sync(match standard {
            Standard::Pal => 63,
            Standard::Ntsc => 65,
        });
        let lead = 6 + TIMER_LEAD + ack_cycles(cia) + 17;
        asm.pad(vsid_init_cycle(standard, song, tune.speed(song), init, play) - synced - lead);
        asm.lda_imm(0x11);
        asm.abs(STA, CIA1_CRA);
        asm.pad(TIMER_LEAD);
        ack(&mut asm, cia);
        asm.lda_imm(bank(init));
        asm.op(STA_ZP, &[0x01]);
        asm.lda_imm((song - 1) as u8);
        asm.op(LDX_IMM, &[0]);
        asm.op(LDY_IMM, &[0]);
        asm.abs(JSR, init);
        // Where vsid takes these cycles, with no write; init's return is marked below.
        asm.pad(6);
        // Idle with the KERNAL banked out and I/O in, as play's interrupt then takes as long as
        // under vsid. A tune without play keeps `$01` as init left it.
        if vectors.is_some() {
            asm.lda_imm(0x35);
            asm.op(STA_ZP, &[0x01]);
            asm.op(NOP, &[]);
        }
        asm.op(CLI, &[]);
        // An interrupt that came due during init is taken after this, and the idle loop's
        // phase against the next one is vsid's.
        if vectors.is_some() {
            asm.op(NOP, &[]);
        }
        // Mark init's return only now: vsid writes nothing between init's return and that
        // interrupt, and a write can pass a badline's BA where a read stalls. Six cycles keep
        // the idle loop's phase.
        let returned = asm.here() + 1;
        asm.abs(INC, 0);
        let idle = asm.here();
        asm.abs(JMP, idle);
        let marker = asm.here();

        let at = usize::from(returned - asm.base);
        asm.code[at..at + 2].copy_from_slice(&marker.to_le_bytes());
        asm.op(0, &[]);
        // The timers play does not use, stopped at `$FFFF`, and the PAL flag: set up before the
        // driver runs, as nothing times them.
        self.chips.cia1.write(CIA1_TB, 0xFF);
        self.chips.cia1.write(CIA1_TB + 1, 0xFF);
        self.chips.cia1.write(CIA1_CRB, 0x10);
        for (latch, control) in [(CIA2_TA, CIA2_CRA), (CIA2_TB, CIA2_CRB)] {
            self.chips.cia2.write(latch, 0xFF);
            self.chips.cia2.write(latch + 1, 0xFF);
            self.chips.cia2.write(control, 0x10);
        }
        self.mem.ram[usize::from(PAL_FLAG)] = match standard {
            Standard::Pal => 1,
            Standard::Ntsc => 0,
        };
        assert!(asm.code.len() <= 0x100, "the driver must fit its page");
        let base = usize::from(asm.base);
        self.mem.ram[base..base + asm.code.len()].copy_from_slice(&asm.code);
        let mut install = |vector: usize, target: u16| {
            self.mem.ram[vector..vector + 2].copy_from_slice(&target.to_le_bytes());
        };
        install(0x0318, nmi);
        install(0xFFFA, nmi);
        if let Some((irq, raw_irq)) = vectors {
            install(0x0314, irq);
            install(0xFFFE, raw_irq);
        }
        self.cpu.regs.pc = entry;
        Ok(Psid {
            page,
            warnings,
            returned: marker,
            started: self.cycle,
            second: match standard {
                Standard::Pal => PowerLine::PAL.clock_hz,
                Standard::Ntsc => PowerLine::NTSC.clock_hz,
            },
        })
    }
}
