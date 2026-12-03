//! The MOS 6526/6526A (8521) Complex Interface Adapter: timers A and B, the interrupt control
//! register and the IRQ/NMI output.
//!
//! The timer pipeline follows the behaviour documented by VICE `core/ciatimer.h` and
//! libsidplayfp `src/c64/CIA/timer.cpp` (both GPL; consulted as references, no code taken).
//! Each timer carries a state word whose delayed bits move one stage per cycle, so the
//! effects of a control-register write land in later cycles exactly as on the chip:
//!
//! - counting needs φ2 input for two cycles (`COUNT2`, then `COUNT3`), so the counter first
//!   decrements in the third cycle after a start write;
//! - a counter that reaches zero underflows, reloads from the latch in the same cycle and
//!   skips the next decrement, giving a period of latch + 1;
//! - a force-load (or a latch high-byte write while stopped) loads the counter two cycles
//!   (`LOAD1`, then `LOAD`) after the write.
//!
//! M2's T1 testprogs (VICE `CIA/*`, Lorenz) pin these latencies. The parallel ports, TOD
//! clock and serial port are not modelled: ports read as inputs pulled high and the other
//! registers simply store what is written.

use crate::{Chip, Lines};

/// The chip revision, which decides when the interrupt output follows an interrupt source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CiaModel {
    /// The old 6526: the output goes low one cycle after the source fires.
    Mos6526,
    /// The 6526A/8521: the output goes low in the cycle the source fires.
    Mos6526A,
}

/// The machine line the interrupt output drives: CIA1's IRQ or CIA2's NMI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Irq,
    Nmi,
}

mod bit {
    pub const START: u32 = 0x01;
    pub const STEP: u32 = 0x04;
    pub const ONESHOT: u32 = 0x08;
    pub const FORCE_LOAD: u32 = 0x10;
    /// Counting φ2: the inverse of the control register's input-select bit 5.
    pub const PHI2: u32 = 0x20;
    /// The control-register bits the state word holds.
    pub const CR: u32 = START | ONESHOT | FORCE_LOAD | PHI2;
    pub const COUNT2: u32 = 0x100;
    pub const COUNT3: u32 = 0x200;
    pub const ONESHOT0: u32 = ONESHOT << 8;
    pub const ONESHOT1: u32 = ONESHOT << 16;
    pub const LOAD1: u32 = FORCE_LOAD << 8;
    pub const LOAD: u32 = FORCE_LOAD << 16;
}

#[derive(Clone, Copy)]
struct Timer {
    counter: u16,
    latch: u16,
    state: u32,
}

impl Timer {
    const fn new() -> Self {
        Self {
            counter: 0xFFFF,
            latch: 0xFFFF,
            state: 0,
        }
    }

    fn control(&mut self, cr: u8) {
        self.state = self.state & !bit::CR | (u32::from(cr) & bit::CR) ^ bit::PHI2;
    }

    fn started(&self) -> bool {
        self.state & bit::START != 0
    }

    /// One φ1 cycle; true on an underflow.
    fn clock(&mut self) -> bool {
        let s = self.state;
        if s & bit::COUNT3 != 0 {
            self.counter = self.counter.wrapping_sub(1);
        }
        let mut next = s & (bit::START | bit::ONESHOT | bit::PHI2);
        if s & (bit::START | bit::PHI2) == bit::START | bit::PHI2 {
            next |= bit::COUNT2;
        }
        if s & bit::COUNT2 != 0 || s & (bit::STEP | bit::START) == bit::STEP | bit::START {
            next |= bit::COUNT3;
        }
        next |= (s & (bit::FORCE_LOAD | bit::ONESHOT | bit::LOAD1 | bit::ONESHOT0)) << 8;
        self.state = next;

        let underflow = self.counter == 0 && next & bit::COUNT3 != 0;
        if underflow {
            self.state |= bit::LOAD;
            if self.state & (bit::ONESHOT1 | bit::ONESHOT0) != 0 {
                self.state &= !(bit::START | bit::COUNT2);
            }
        }
        if self.state & bit::LOAD != 0 {
            self.counter = self.latch;
            self.state &= !bit::COUNT3;
        }
        underflow
    }

    fn latch_lo(&mut self, value: u8) {
        self.latch = self.latch & 0xFF00 | u16::from(value);
        if self.state & bit::LOAD != 0 {
            self.counter = self.latch;
        }
    }

    fn latch_hi(&mut self, value: u8) {
        self.latch = self.latch & 0x00FF | u16::from(value) << 8;
        if self.state & bit::LOAD != 0 {
            self.counter = self.latch;
        } else if !self.started() {
            self.state |= bit::LOAD1;
        }
    }
}

/// One CIA. It implements [`Chip`]: `tick` clocks the timers and drives the interrupt line
/// chosen by [`Output`]; `read`/`write` decode the register from the address's low nibble.
pub struct Cia {
    model: CiaModel,
    output: Output,
    regs: [u8; 16],
    a: Timer,
    b: Timer,
    /// Interrupt data: the sources that fired, bit 7 once the output was triggered.
    idr: u8,
    /// The sources enabled to trigger the output.
    mask: u8,
    /// The cycle in which a triggered output goes low.
    due: Option<u64>,
    /// The output is low.
    asserted: bool,
    /// The cycle of the latest tick, in which register accesses land.
    cycle: u64,
}

impl Cia {
    #[must_use]
    pub const fn new(model: CiaModel, output: Output) -> Self {
        Self {
            model,
            output,
            regs: [0; 16],
            a: Timer::new(),
            b: Timer::new(),
            idr: 0,
            mask: 0,
            due: None,
            asserted: false,
            cycle: 0,
        }
    }

    /// Flags `sources` and triggers the output if an enabled source is set, `from` being
    /// the first cycle it can go low in.
    fn trigger(&mut self, sources: u8, from: u64) {
        self.idr |= sources;
        if self.idr & self.mask != 0 && self.due.is_none() {
            let delay = match self.model {
                CiaModel::Mos6526 => 1,
                CiaModel::Mos6526A => 0,
            };
            self.due = Some(from + delay);
        }
    }
}

impl Chip for Cia {
    fn tick(&mut self, cycle: u64, lines: &mut Lines) {
        self.cycle = cycle;
        let a = self.a.clock();
        let b = self.b.clock();
        self.trigger(u8::from(a) | u8::from(b) << 1, cycle);
        if a {
            // CRB mode 1x counts A's underflows (CNT, which mode 11 also needs, idles high);
            // the step lands after B's own clock, as a φ2 event would.
            if self.regs[0xF] & 0x40 != 0 && self.b.started() {
                self.b.state |= bit::STEP;
            }
        }
        if self.due.is_some_and(|due| due <= cycle) {
            self.due = None;
            self.idr |= 0x80;
            self.asserted = true;
        }
        match self.output {
            Output::Irq => lines.irq_cia1 = self.asserted,
            Output::Nmi => lines.nmi_cia2 = self.asserted,
        }
    }

    fn read(&mut self, addr: u16) -> u8 {
        let reg = usize::from(addr & 0x0F);
        match reg {
            0x0 | 0x1 => 0xFF,
            0x4 => self.a.counter as u8,
            0x5 => (self.a.counter >> 8) as u8,
            0x6 => self.b.counter as u8,
            0x7 => (self.b.counter >> 8) as u8,
            0xD => {
                self.asserted = false;
                core::mem::take(&mut self.idr)
            }
            0xE => self.regs[reg] & 0xEE | self.a.started() as u8,
            0xF => self.regs[reg] & 0xEE | self.b.started() as u8,
            _ => self.regs[reg],
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        let reg = usize::from(addr & 0x0F);
        self.regs[reg] = value;
        match reg {
            0x4 => self.a.latch_lo(value),
            0x5 => self.a.latch_hi(value),
            0xD => {
                if value & 0x80 != 0 {
                    self.mask |= value & 0x1F;
                } else {
                    self.mask &= !value;
                }
                self.trigger(0, self.cycle + 1);
            }
            0x6 => self.b.latch_lo(value),
            0x7 => self.b.latch_hi(value),
            0xE => self.a.control(value),
            // Input select bit 6 (A's underflows) also takes B off φ2.
            0xF => self.b.control(value | (value & 0x40) >> 1),
            _ => {}
        }
    }
}
