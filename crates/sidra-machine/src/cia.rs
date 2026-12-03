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
//! The interrupt logic rebuilds libsidplayfp's `InterruptSource` (`interrupt.cpp`,
//! `mos652x.cpp`) as a few events queued in half cycles: an ICR read releases the output at
//! the next φ1 but clears the flags only two cycles later (the 6526 drops the sources at
//! once), and a source or mask write racing a read in the cycle after it is delayed,
//! suppressed or loses its flag per model. VICE testprog `interrupts/cia-int` (hardware
//! tables for both models, IRQ and NMI) is the arbiter.
//!
//! M2's T1 testprogs (VICE `CIA/*`, Lorenz) pin these latencies. The parallel ports read
//! back their output bits, with every input pulled high (no keys), except PB6 and PB7, which
//! timers A and B drive when their control registers select it.
//!
//! The serial port follows libsidplayfp `src/c64/CIA/SerialPort.cpp` in output mode, as pinned
//! by VICE testprogs `CIA/shiftregister`: timer A's underflows toggle CNT two cycles later
//! (an underflow while a toggle is still pending is lost), the fifteenth toggle interrupts
//! two cycles on, and a switch to input cuts the byte short, finishing it when output resumes
//! if CNT was low within the last two cycles or about to toggle. `cia-sdr-icr-test2` adds
//! what neither reference models: a byte cut once under way also interrupts at once. Input
//! mode is not modelled, since CNT and SP idle high with the user port unconnected; SDR
//! reads back what was written.
//!
//! The time-of-day clock follows VICE `core/ciacore.c` (`ciacore_inttod`) and libsidplayfp
//! `src/c64/CIA/tod.cpp`, as pinned by VICE testprogs `CIA/tod` (`readme.txt`). It counts
//! rising edges on the TOD pin ([`Lines::tod`]): a divider steps once per power-line tick and,
//! on the tick after it reaches 4 (50 Hz, CRA bit 7 set) or 5 (60 Hz), clears and advances
//! the BCD tenths.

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
    /// The toggle-mode output: set when the timer starts, flipped by each underflow.
    toggle: bool,
    /// The pulse-mode output: high in the cycle of an underflow.
    pulse: bool,
}

impl Timer {
    const fn new() -> Self {
        Self {
            counter: 0xFFFF,
            latch: 0xFFFF,
            state: 0,
            toggle: false,
            pulse: false,
        }
    }

    fn control(&mut self, cr: u8) {
        self.toggle |= cr & 0x01 != 0 && !self.started();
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
        self.pulse = underflow;
        self.toggle ^= underflow;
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

    /// The PB6/PB7 output for control register `cr`: bit 2 selects toggle over pulse mode.
    fn output(&self, cr: u8) -> bool {
        match cr & 0x04 {
            0 => self.pulse,
            _ => self.toggle,
        }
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

/// The time-of-day clock: tenths, seconds, minutes and hours (bit 7 PM), each digit a binary
/// counter.
#[derive(Clone, Copy)]
struct Tod {
    clock: [u8; 4],
    /// What reads return: a copy of `clock`, held from a read of hours to one of tenths.
    latch: [u8; 4],
    latched: bool,
    /// Write-only; at power-up 00:00:00.0 (powerup.prg).
    alarm: [u8; 4],
    /// Power-line ticks since the last tenth, 0 to 5.
    divider: u8,
    stopped: bool,
    /// The previous TOD pin level, to see rising edges.
    pin: bool,
}

impl Tod {
    const fn new() -> Self {
        Self {
            // VICE and libsidplayfp: 01:00:00.0, "the most common value".
            clock: [0, 0, 0, 1],
            latch: [0, 0, 0, 1],
            latched: false,
            alarm: [0; 4],
            divider: 0,
            stopped: true,
            pin: false,
        }
    }

    /// One cycle with the TOD pin at `pin` and CRA `cra`; true when the time changed to the
    /// alarm time.
    fn clock(&mut self, pin: bool, cra: u8) -> bool {
        let edge = pin && !self.pin;
        self.pin = pin;
        if !edge || self.stopped {
            return false;
        }
        let matched = self.divider == if cra & 0x80 != 0 { 4 } else { 5 };
        if !matched {
            self.divider = (self.divider + 1) % 6;
            return false;
        }
        self.divider = 0;
        self.advance();
        self.clock == self.alarm
    }

    /// Adds a tenth. Each digit is a binary counter compared by value, so an invalid digit
    /// counts on within its bits (`fix-*.prg`); hours run 1 to 12, PM flipping on reaching 12.
    fn advance(&mut self) {
        let [ten, sec, min, hr] = self.clock;
        let mut ts = (ten + 1) & 0x0F;
        let (mut sl, mut sh) = (sec & 0x0F, sec >> 4 & 0x07);
        let (mut ml, mut mh) = (min & 0x0F, min >> 4 & 0x07);
        let (mut hl, mut hh, mut pm) = (hr & 0x0F, hr >> 4 & 0x01, hr & 0x80);
        if ts == 10 {
            ts = 0;
            sl = (sl + 1) & 0x0F;
            if sl == 10 {
                sl = 0;
                sh = (sh + 1) & 0x07;
                if sh == 6 {
                    sh = 0;
                    ml = (ml + 1) & 0x0F;
                    if ml == 10 {
                        ml = 0;
                        mh = (mh + 1) & 0x07;
                        if mh == 6 {
                            mh = 0;
                            if (hh, hl) == (1, 2) || (hh, hl) == (0, 9) {
                                hl = hh;
                                hh ^= 1;
                            } else {
                                hl = (hl + 1) & 0x0F;
                                if (hh, hl) == (1, 2) {
                                    pm ^= 0x80;
                                }
                            }
                        }
                    }
                }
            }
        }
        self.clock = [ts, sl | sh << 4, ml | mh << 4, hl | hh << 4 | pm];
    }

    fn read(&mut self, reg: usize) -> u8 {
        if !self.latched {
            self.latch = self.clock;
        }
        match reg {
            0 => self.latched = false,
            3 => self.latched = true,
            _ => {}
        }
        self.latch[reg]
    }

    /// Writes the time, or the alarm when CRB bit 7 is set in `crb`; true when the write
    /// changed a register and the time now matches the alarm (hammerfist1.prg).
    fn write(&mut self, reg: usize, value: u8, crb: u8) -> bool {
        let alarm = crb & 0x80 != 0;
        let value = match reg {
            0 => value & 0x0F,
            1 | 2 => value & 0x7F,
            // Writing hour 12 as time flips PM (hour-test.prg).
            _ if !alarm && value & 0x1F == 0x12 => (value & 0x9F) ^ 0x80,
            _ => value & 0x9F,
        };
        let target = if alarm {
            &mut self.alarm
        } else {
            // The clock stops on writing hours and restarts, its divider cleared, on writing
            // tenths (write-stop.prg, hzsync0/1.prg).
            match reg {
                0 if self.stopped => {
                    self.divider = 0;
                    self.stopped = false;
                }
                3 => self.stopped = true,
                _ => {}
            }
            &mut self.clock
        };
        let changed = target[reg] != value;
        target[reg] = value;
        changed && self.clock == self.alarm
    }
}

/// The serial port in output mode: timer A's underflows toggle CNT two cycles later, sixteen
/// toggles shifting out a byte.
#[derive(Clone)]
struct Serial {
    /// CNT toggles left in the byte being shifted out.
    count: u8,
    /// A byte waits in the shift register, and another behind it.
    loaded: bool,
    pending: bool,
    /// The CNT line, and its level in past cycles (bit `n` is `n + 1` cycles ago, as of
    /// the latest tick).
    cnt: bool,
    history: u8,
    /// The byte cut short by a switch to input interrupts when output resumes.
    force_finish: bool,
}

impl Serial {
    const fn new() -> Self {
        Self {
            count: 0,
            loaded: false,
            pending: false,
            cnt: true,
            history: 0,
            force_finish: false,
        }
    }
}

/// One CIA. It implements [`Chip`]: `tick` clocks the timers and drives the interrupt line
/// chosen by [`Output`]; `read`/`write` decode the register from the address's low nibble.
#[derive(Clone)]
pub struct Cia {
    model: CiaModel,
    output: Output,
    regs: [u8; 16],
    a: Timer,
    b: Timer,
    tod: Tod,
    serial: Serial,
    /// Interrupt data: the sources that fired, bit 7 once the output was triggered.
    idr: u8,
    /// The interrupt data an ICR read latches into `idr` two cycles later.
    idr_next: u8,
    /// The sources enabled to trigger the output.
    mask: u8,
    /// Pending interrupt-logic events by kind: the half cycle due (φ1 of cycle `n` is
    /// `2n`, its φ2 `2n + 1`) and a sequence number keeping same-time events in order.
    events: [Option<(u64, u64)>; 8],
    seq: u64,
    /// The output is low.
    asserted: bool,
    /// The cycles of the latest ICR read and write.
    last_read: u64,
    last_write: u64,
    /// The current half cycle.
    now: u64,
}

#[derive(Clone, Copy)]
enum Event {
    /// The triggered output goes low unless already triggered.
    Interrupt,
    /// An ICR read's clear takes effect.
    UpdateIdr,
    /// The output goes low.
    SetIrq,
    /// The output goes high.
    ClearIrq,
    /// An SDR write reaches the shift register.
    StartSdr,
    /// CNT toggles.
    FlipCnt,
    /// An underflow too soon after the last does nothing.
    FlipFake,
    /// The serial port interrupts.
    SpInterrupt,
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
            tod: Tod::new(),
            serial: Serial::new(),
            idr: 0,
            idr_next: 0,
            mask: 0,
            events: [None; 8],
            seq: 0,
            asserted: false,
            last_read: 0,
            last_write: 0,
            now: 0,
        }
    }

    const fn cycle(&self) -> u64 {
        self.now >> 1
    }

    /// The ICR was read in the previous cycle.
    const fn ack0(&self) -> bool {
        self.cycle() == self.last_read + 1
    }

    /// The ICR was written in the previous cycle.
    const fn write0(&self) -> bool {
        self.cycle() == self.last_write + 1
    }

    /// Queues `event` for the φ1 `cycles` cycles after the next one available, after any
    /// event already due then.
    fn schedule(&mut self, event: Event, cycles: u64) {
        let at = ((self.now + 1) & !1) + 2 * cycles;
        self.seq += 1;
        self.events[event as usize] = Some((at, self.seq));
    }

    const fn pending(&self, event: Event) -> bool {
        self.events[event as usize].is_some()
    }

    /// The earliest event due by now.
    fn due(&self) -> Option<Event> {
        [
            Event::Interrupt,
            Event::UpdateIdr,
            Event::SetIrq,
            Event::ClearIrq,
            Event::StartSdr,
            Event::FlipCnt,
            Event::FlipFake,
            Event::SpInterrupt,
        ]
        .into_iter()
        .filter_map(|e| self.events[e as usize].map(|slot| (slot, e)))
        .filter(|&((at, _), _)| at <= self.now)
        .min_by_key(|&(slot, _)| slot)
        .map(|(_, e)| e)
    }

    /// Flags `sources` and triggers the output if an enabled source is set; a mask-only
    /// trigger right after an ICR write cancels a pending one.
    fn trigger(&mut self, sources: u8) {
        self.idr |= sources;
        self.idr_next |= sources;
        let enabled = if sources == 0 { self.idr } else { sources } & self.mask != 0;
        if enabled {
            if !self.pending(Event::Interrupt) {
                let delay = match self.model {
                    CiaModel::Mos6526 => 1,
                    CiaModel::Mos6526A => 0,
                };
                self.schedule(Event::Interrupt, delay);
            }
        } else if sources == 0 && self.write0() {
            self.events[Event::Interrupt as usize] = None;
        }
        // An old CIA's timer B running out in the cycle after an ICR read still interrupts
        // but loses its flag.
        if self.model == CiaModel::Mos6526 && sources == 2 && self.ack0() {
            self.idr &= !2;
            self.idr_next &= !2;
        }
    }

    fn fire(&mut self, event: Event) {
        match event {
            Event::Interrupt => {
                if self.idr & 0x80 == 0 {
                    self.idr |= 0x80;
                    match self.model {
                        CiaModel::Mos6526A => {
                            self.idr_next |= 0x80;
                            if self.ack0() {
                                self.schedule(Event::SetIrq, 1);
                            }
                        }
                        CiaModel::Mos6526 if !self.ack0() => self.idr_next |= 0x80,
                        CiaModel::Mos6526 => {}
                    }
                    self.fire(Event::SetIrq);
                }
            }
            Event::UpdateIdr => {
                // The 6526's read already cleared the sources; its delayed clear only takes
                // bit 7, and a bit 7 set in this cycle wins (VICE `ciacore.c`
                // `cia_run_ifr_cycle`: ACK0 before D7SET0).
                self.idr = match self.model {
                    CiaModel::Mos6526A => self.idr_next,
                    CiaModel::Mos6526 => self.idr & 0x7F | self.idr_next & 0x80,
                };
                if self.ack0() {
                    self.schedule(Event::UpdateIdr, 1);
                    self.idr_next = 0;
                }
            }
            Event::SetIrq => self.asserted |= !self.ack0(),
            Event::ClearIrq => self.asserted = false,
            Event::StartSdr => {
                let serial = &mut self.serial;
                if serial.loaded {
                    serial.pending = true;
                } else {
                    serial.loaded = true;
                }
            }
            Event::FlipCnt => {
                self.serial.cnt ^= true;
                self.serial.count -= 1;
                if self.serial.count == 1 {
                    self.schedule(Event::SpInterrupt, 2);
                    self.serial.loaded = self.serial.pending;
                    self.serial.pending = false;
                }
            }
            Event::FlipFake => {}
            Event::SpInterrupt => self.trigger(8),
        }
    }

    /// CRA switched the serial port to input (`true`) or output, abandoning the byte.
    fn switch_direction(&mut self, input: bool) {
        let serial = &mut self.serial;
        if input {
            // CNT low in either cycle before this one, or a flip due in the next, cuts the
            // byte short: it finishes when output resumes.
            let history = serial.history << 1 | u8::from(serial.cnt);
            let flip_next =
                self.events[Event::FlipCnt as usize].is_some_and(|(at, _)| at == self.now + 2);
            serial.force_finish = history & 6 != 6 || serial.count != 2 && flip_next;
            // Beyond libsidplayfp and VICE: a byte under way (CNT low three cycles since the
            // first flip, or stalled by back-to-back underflows) also interrupts at once, as
            // VICE testprog `cia-sdr-icr-test2` (`generate-test2.c`) records.
            let under_way = (2..=14).contains(&serial.count)
                || serial.count == 15 && history & 7 == 0
                || self.pending(Event::FlipFake);
            if under_way {
                self.now = 2 * self.cycle() + 1;
                self.trigger(8);
            }
        } else if serial.force_finish {
            serial.force_finish = false;
            self.schedule(Event::SpInterrupt, 2);
        }
        let serial = &mut self.serial;
        serial.cnt = true;
        serial.count = 0;
        serial.loaded = false;
        serial.pending = false;
        self.events[Event::FlipCnt as usize] = None;
        self.events[Event::FlipFake as usize] = None;
    }

    /// Timer A underflowed with the serial port in output mode.
    fn shift(&mut self) {
        if self.serial.loaded && self.serial.count == 0 {
            self.serial.count = 16;
        }
        if self.serial.count != 0 {
            if self.pending(Event::FlipCnt) || self.pending(Event::FlipFake) {
                self.schedule(Event::FlipFake, 2);
            } else {
                self.schedule(Event::FlipCnt, 2);
            }
        }
    }
}

impl Chip for Cia {
    fn tick(&mut self, cycle: u64, lines: &mut Lines) {
        self.now = 2 * cycle;
        self.serial.history = self.serial.history << 1 | u8::from(self.serial.cnt);
        let a = self.a.clock();
        let b = self.b.clock();
        let alarm = self.tod.clock(lines.tod, self.regs[0xE]);
        if a {
            self.trigger(1);
        }
        if b {
            self.trigger(2);
        }
        if alarm {
            self.trigger(4);
        }
        if a {
            // CRB mode 1x counts A's underflows (CNT, which mode 11 also needs, idles high);
            // the step lands after B's own clock, as a φ2 event would.
            if self.regs[0xF] & 0x40 != 0 && self.b.started() {
                self.b.state |= bit::STEP;
            }
        }
        while let Some(event) = self.due() {
            self.events[event as usize] = None;
            self.fire(event);
        }
        // libsidplayfp's serial-port events were queued before timer A's clock event, so a
        // flip due now lands before this underflow's.
        if a && self.regs[0xE] & 0x40 != 0 {
            self.shift();
        }
        match self.output {
            Output::Irq => lines.irq_cia1 = self.asserted,
            Output::Nmi => lines.nmi_cia2 = self.asserted,
        }
    }

    fn port_a(&self) -> u8 {
        self.regs[0] | !self.regs[2]
    }

    fn read(&mut self, addr: u16) -> u8 {
        let reg = usize::from(addr & 0x0F);
        match reg {
            0x0 => self.port_a(),
            0x1 => {
                let mut pb = self.regs[1] | !self.regs[3];
                for (timer, cr, pin) in [
                    (&self.a, self.regs[0xE], 0x40),
                    (&self.b, self.regs[0xF], 0x80),
                ] {
                    if cr & 0x02 != 0 {
                        pb = pb & !pin | if timer.output(cr) { pin } else { 0 };
                    }
                }
                pb
            }
            0x4 => self.a.counter as u8,
            0x5 => (self.a.counter >> 8) as u8,
            0x6 => self.b.counter as u8,
            0x7 => (self.b.counter >> 8) as u8,
            0x8..=0xB => self.tod.read(reg - 0x8),
            0xD => {
                self.now = 2 * self.cycle() + 1;
                self.last_read = self.cycle();
                self.schedule(Event::ClearIrq, 0);
                if !self.pending(Event::UpdateIdr) {
                    self.schedule(Event::UpdateIdr, 1);
                    self.idr_next = 0;
                }
                let idr = self.idr;
                if self.model == CiaModel::Mos6526 {
                    self.idr &= 0x80;
                }
                idr
            }
            0xE => self.regs[reg] & 0xEE | self.a.started() as u8,
            0xF => self.regs[reg] & 0xEE | self.b.started() as u8,
            _ => self.regs[reg],
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        let reg = usize::from(addr & 0x0F);
        let old = self.regs[reg];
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
                self.now = 2 * self.cycle() + 1;
                if !self.ack0() {
                    self.trigger(0);
                }
                self.last_write = self.cycle();
            }
            0x6 => self.b.latch_lo(value),
            0x7 => self.b.latch_hi(value),
            0xC => {
                // The byte reaches the shift register at φ2, after the next cycle's
                // underflow.
                self.schedule(Event::StartSdr, 1);
                let start = &mut self.events[Event::StartSdr as usize];
                *start = start.map(|(at, seq)| (at + 1, seq));
            }
            0x8..=0xB => {
                if self.tod.write(reg - 0x8, value, self.regs[0xF]) {
                    self.now = 2 * self.cycle() + 1;
                    self.trigger(4);
                }
            }
            0xE => {
                self.a.control(value);
                if (old ^ value) & 0x40 != 0 {
                    self.switch_direction(value & 0x40 == 0);
                }
            }
            // Input select bit 6 (A's underflows) also takes B off φ2.
            0xF => self.b.control(value | (value & 0x40) >> 1),
            _ => {}
        }
    }
}
