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

/// The driver's page for `tune`, and whether it had to fall back to page `$04`. A clean tune
/// gets the highest page in `$04–$CF` outside its image and the BASIC ROM.
fn place(tune: &SidFile) -> (u8, Vec<Warning>) {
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
}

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
const CLI: u8 = 0x58;
const INC: u8 = 0xEE;
const JMP: u8 = 0x4C;
const JSR: u8 = 0x20;
const LDA: u8 = 0xAD;
const LDA_IMM: u8 = 0xA9;
const LDA_ZP: u8 = 0xA5;
const LDX_IMM: u8 = 0xA2;
const LDX_ZP: u8 = 0xA6;
const LDY_IMM: u8 = 0xA0;
const PHA: u8 = 0x48;
const PLA: u8 = 0x68;
const RTI: u8 = 0x40;
const SEI: u8 = 0x78;
const STA: u8 = 0x8D;
const STA_ZP: u8 = 0x85;
const STX_ZP: u8 = 0x86;
const TAX: u8 = 0xAA;
const TAY: u8 = 0xA8;
const TXA: u8 = 0x8A;
const TYA: u8 = 0x98;

/// Acknowledges and enables the play interrupt: CIA1 timer A or the VIC-II raster compare.
fn arm(asm: &mut Asm, cia: bool) {
    if cia {
        asm.abs(LDA, CIA1_ICR);
        asm.lda_imm(0x81);
        asm.abs(STA, CIA1_ICR);
    } else {
        asm.lda_imm(0x01);
        asm.abs(STA, VIC_IRQ);
        asm.abs(STA, VIC_IRQ_ENABLE);
    }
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
        let load = usize::from(tune.load_address);
        self.mem.ram[load..load + tune.payload.len()].copy_from_slice(&tune.payload);
        let (page, warnings) = place(tune);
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
            // The IRQ handler: from RAM `$FFFE`, push A, X and Y as the KERNAL's `$FF48` does,
            // then fall into the `$0314` entry.
            let raw_irq = asm.here();
            asm.op(PHA, &[]);
            asm.op(TXA, &[]);
            asm.op(PHA, &[]);
            asm.op(TYA, &[]);
            asm.op(PHA, &[]);
            let irq = asm.here();
            asm.op(LDA_ZP, &[0x01]);
            asm.op(PHA, &[]);
            asm.lda_imm(0x37);
            asm.op(STA_ZP, &[0x01]);
            if cia {
                asm.abs(LDA, CIA1_ICR);
            } else {
                asm.lda_imm(0x01);
                asm.abs(STA, VIC_IRQ);
            }
            asm.lda_imm(bank(play));
            asm.op(STA_ZP, &[0x01]);
            asm.abs(JSR, play);
            asm.op(PLA, &[]);
            asm.op(STA_ZP, &[0x01]);
            asm.op(PLA, &[]);
            asm.op(TAY, &[]);
            asm.op(PLA, &[]);
            asm.op(TAX, &[]);
            asm.op(PLA, &[]);
            asm.op(RTI, &[]);
            (irq, raw_irq)
        });

        // RESTORE and CIA2 NMIs return at once, through either vector.
        let nmi = asm.here();
        asm.op(RTI, &[]);

        let entry = asm.here();
        asm.op(SEI, &[]);
        asm.lda_imm(0x7F);
        asm.abs(STA, CIA1_ICR);
        asm.abs(LDA, CIA1_ICR);
        let [lo, hi] = latch.to_le_bytes();
        asm.lda_imm(lo);
        asm.abs(STA, CIA1_TA);
        asm.lda_imm(hi);
        asm.abs(STA, CIA1_TA + 1);
        asm.lda_imm(0x11);
        asm.abs(STA, CIA1_CRA);
        asm.lda_imm(0xFF);
        for latch in [
            CIA1_TB,
            CIA1_TB + 1,
            CIA2_TA,
            CIA2_TA + 1,
            CIA2_TB,
            CIA2_TB + 1,
        ] {
            asm.abs(STA, latch);
        }
        asm.lda_imm(0x10);
        for control in [CIA1_CRB, CIA2_CRA, CIA2_CRB] {
            asm.abs(STA, control);
        }
        asm.lda_imm(match standard {
            Standard::Pal => 1,
            Standard::Ntsc => 0,
        });
        asm.abs(STA, PAL_FLAG);
        asm.abs(LDA, VIC_CONTROL);
        asm.op(AND_IMM, &[0x7F]);
        asm.abs(STA, VIC_CONTROL);
        asm.lda_imm(0x00);
        asm.abs(STA, VIC_RASTER);
        // A tune without play drives its own handler, which needs its interrupts from the start.
        if vectors.is_none() {
            arm(&mut asm, cia);
        }
        asm.lda_imm(bank(init));
        asm.op(STA_ZP, &[0x01]);
        asm.lda_imm((song - 1) as u8);
        asm.op(LDX_IMM, &[0]);
        asm.op(LDY_IMM, &[0]);
        asm.abs(JSR, init);
        let returned = asm.here() + 1;
        asm.abs(INC, 0);
        // Arm the play interrupt with I/O mapped, leaving `$01` as init left it.
        if vectors.is_some() {
            asm.op(LDX_ZP, &[0x01]);
            asm.lda_imm(0x37);
            asm.op(STA_ZP, &[0x01]);
            arm(&mut asm, cia);
            asm.op(STX_ZP, &[0x01]);
        }
        asm.op(CLI, &[]);
        let idle = asm.here();
        asm.abs(JMP, idle);
        let marker = asm.here();

        let at = usize::from(returned - asm.base);
        asm.code[at..at + 2].copy_from_slice(&marker.to_le_bytes());
        asm.op(0, &[]);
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
