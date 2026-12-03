//! The CIA timers, ICR and interrupt output, driven through the [`Chip`] interface the way
//! the machine does: every cycle the chip ticks (φ1), then the CPU may access it (φ2).

use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::{Chip, Lines};

const TAL: u16 = 0xDC04;
const TAH: u16 = 0xDC05;
const TBL: u16 = 0xDC06;
const TBH: u16 = 0xDC07;
const ICR: u16 = 0xDC0D;
const CRA: u16 = 0xDC0E;
const CRB: u16 = 0xDC0F;

/// A CIA with the cycle it is in; accesses made after [`Rig::next`] land in that cycle.
struct Rig {
    cia: Cia,
    lines: Lines,
    cycle: u64,
}

impl Rig {
    fn new(model: CiaModel) -> Self {
        Self::with(model, Output::Irq)
    }

    fn with(model: CiaModel, output: Output) -> Self {
        let mut rig = Self {
            cia: Cia::new(model, output),
            lines: Lines::default(),
            cycle: 0,
        };
        rig.next();
        rig
    }

    /// Starts the next cycle: the chip's φ1 tick.
    fn next(&mut self) {
        self.cycle += 1;
        self.cia.tick(self.cycle, &mut self.lines);
    }

    fn read(&mut self, addr: u16) -> u8 {
        self.cia.read(addr)
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.cia.write(addr, value);
    }

    fn counter_a(&mut self) -> u16 {
        u16::from(self.read(TAL)) | u16::from(self.read(TAH)) << 8
    }

    /// Sets timer A's latch while stopped; the high-byte write loads the counter too.
    fn latch_a(&mut self, value: u16) {
        self.write(TAL, value as u8);
        self.write(TAH, (value >> 8) as u8);
        self.next();
    }

    /// Starts timers A and B in the same cycle with these latches and `mask` enabled.
    fn timers(model: CiaModel, a: u8, b: u8, mask: u8) -> (Self, u64) {
        let mut rig = Self::new(model);
        rig.write(TBL, b);
        rig.write(TBH, 0);
        rig.latch_a(u16::from(a));
        rig.write(ICR, 0x80 | mask);
        rig.write(CRA, 0x01);
        rig.write(CRB, 0x01);
        let start = rig.cycle;
        (rig, start)
    }

    /// The cycles, among the next `n`, in which an ICR read finds `flag` newly set (a read
    /// in every cycle keeps the 6526A's ICR from clearing until two cycles after the first).
    fn flagged(&mut self, flag: u8, n: usize) -> Vec<u64> {
        let mut hits = Vec::new();
        let mut was = false;
        for _ in 0..n {
            self.next();
            let set = self.read(ICR) & flag != 0;
            if set && !was {
                hits.push(self.cycle);
            }
            was = set;
        }
        hits
    }
}

/// S1: a continuous timer underflows every latch + 1 cycles, its first underflow following
/// the start write by latch + 2 cycles (the two-stage count pipeline, libsidplayfp
/// `Timer::clock` COUNT2/COUNT3); a one-shot timer clears its start bit at the underflow and
/// rests on the reloaded latch.
#[test]
fn timer_modes() {
    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(5);
    assert_eq!(rig.counter_a(), 5);

    rig.write(CRA, 0x01);
    let mut counts = Vec::new();
    for _ in 0..4 {
        rig.next();
        counts.push(rig.counter_a());
    }
    assert_eq!(
        counts,
        [5, 5, 4, 3],
        "counting starts in the third cycle after the write"
    );

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(5);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    let hits = rig.flagged(0x01, 20);
    assert_eq!(hits, [7, 13, 19].map(|n| start + n));

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(5);
    rig.write(CRA, 0x09);
    let start = rig.cycle;
    let hits = rig.flagged(0x01, 20);
    assert_eq!(hits, [start + 7]);
    assert_eq!(rig.read(CRA) & 0x01, 0, "one-shot clears START");
    assert_eq!(rig.counter_a(), 5, "and rests on the latch");

    // The one-shot bit reaches the underflow through a two-stage pipeline (libsidplayfp
    // `ONESHOT0`, `ONESHOT`): set or cleared in the cycle before an underflow, both the old
    // and the new mode stop the timer.
    for (mode, switched) in [(0x01, 0x09), (0x09, 0x01)] {
        let mut rig = Rig::new(CiaModel::Mos6526A);
        rig.latch_a(5);
        rig.write(CRA, mode);
        for _ in 0..6 {
            rig.next();
        }
        rig.write(CRA, switched);
        rig.next();
        assert_eq!(rig.read(CRA) & 0x01, 0, "CRA {mode:02X} -> {switched:02X}");
    }
}

/// Lorenz `cia1pb6`/`cia1pb7`: with PBON (control bit 1) set, a timer drives PB6 (A) or PB7
/// (B) whatever the port registers say. In pulse mode the bit is high only in the cycle of
/// an underflow; in toggle mode (bit 2) it flips on each underflow, and starting a stopped
/// timer sets it high.
#[test]
fn timer_outputs_on_pb6_and_pb7() {
    const PRB: u16 = 0xDC01;
    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(5);
    rig.write(CRA, 0x02);
    assert_eq!(
        rig.read(PRB),
        0xBF,
        "a stopped pulse output is low over the pulled-up input"
    );

    rig.write(CRA, 0x03);
    let start = rig.cycle;
    let mut high = Vec::new();
    for _ in 0..20 {
        rig.next();
        if rig.read(PRB) & 0x40 != 0 {
            high.push(rig.cycle - start);
        }
    }
    assert_eq!(high, [7, 13, 19], "pulses in the underflow cycles");

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(5);
    rig.write(CRA, 0x0E);
    assert_eq!(rig.read(PRB) & 0x40, 0, "the toggle starts low");
    rig.write(CRA, 0x0F);
    assert_eq!(rig.read(PRB) & 0x40, 0x40, "starting sets it high");
    for _ in 0..7 {
        rig.next();
    }
    assert_eq!(
        rig.read(PRB) & 0x40,
        0,
        "the one-shot underflow flips it low"
    );
    rig.write(CRA, 0x0E);
    assert_eq!(
        rig.read(PRB) & 0x40,
        0,
        "writing CRA without starting keeps it low"
    );
    rig.write(CRA, 0x0F);
    assert_eq!(rig.read(PRB) & 0x40, 0x40, "starting again sets it high");
    rig.write(CRA, 0x0B);
    assert_eq!(rig.read(PRB) & 0x40, 0x40, "PBON off: back to the port");

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(5);
    rig.write(CRA, 0x07);
    for _ in 0..7 {
        rig.next();
    }
    assert_eq!(
        rig.read(PRB) & 0x40,
        0,
        "a continuous underflow flips it low"
    );
    rig.write(CRA, 0x07);
    assert_eq!(
        rig.read(PRB) & 0x40,
        0,
        "START written to a running timer keeps it low"
    );

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.write(0xDC03, 0xFF);
    rig.write(CRB, 0x07);
    assert_eq!(rig.read(PRB), 0x80, "timer B drives PB7 over an output bit");
}

/// S2: a latch rewritten while counting takes effect at the next reload (Wizball rewrites
/// CIA1's timer A latch four times a frame), unless it lands in the reload cycle itself,
/// which loads it at once; a high-byte write while stopped loads the counter a cycle later.
#[test]
fn latch_writes() {
    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(5);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    for _ in 0..9 {
        rig.next();
    }
    rig.write(TAL, 9);
    rig.write(TAH, 0);
    rig.read(ICR);
    assert_eq!(
        rig.counter_a(),
        4,
        "a rewrite while counting leaves the counter alone"
    );
    rig.next();
    rig.next();
    let hits = rig.flagged(0x01, 24);
    assert_eq!(hits, [13, 23, 33].map(|n| start + n));

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(5);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    for _ in 0..7 {
        rig.next();
    }
    rig.write(TAL, 9);
    assert_eq!(
        rig.counter_a(),
        9,
        "a write in the reload cycle reaches the counter"
    );
    rig.write(TAH, 1);
    assert_eq!(rig.counter_a(), 0x109);
    rig.read(ICR);
    rig.next();
    rig.next();
    let hits = rig.flagged(0x01, 538);
    assert_eq!(hits, [273, 539].map(|n| start + n));

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(0x1234);
    rig.next();
    rig.write(TAH, 0x56);
    assert_eq!(rig.counter_a(), 0x1234);
    rig.next();
    assert_eq!(rig.counter_a(), 0x5634);
}

/// S3: a force-load loads the counter from the latch two cycles after the write
/// (libsidplayfp `LOAD1`, then `LOAD`), the reload costing a decrement as an underflow's
/// does; the strobe bit is not stored.
#[test]
fn force_load() {
    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(20);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    for _ in 0..6 {
        rig.next();
    }
    assert_eq!(rig.counter_a(), 16);
    rig.write(TAL, 9);
    rig.write(CRA, 0x11);
    assert_eq!(rig.read(CRA), 0x01, "the strobe reads back as 0");
    let mut counts = Vec::new();
    for _ in 0..4 {
        rig.next();
        counts.push(rig.counter_a());
    }
    assert_eq!(counts, [15, 9, 9, 8]);
    assert_eq!(rig.flagged(0x01, 10), [start + 18]);
}

/// S4: timer B in CRB mode 10 counts timer A underflows, so it underflows once per
/// latch B + 1 of them; the step reaches B's pipeline in the cycle after A's underflow
/// (libsidplayfp `MOS652X::underflowA`, `Timer::cascade`). Timer B's own φ2 mode is the
/// same pipeline as A's.
#[test]
fn chaining() {
    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(3);
    rig.write(TBL, 2);
    rig.write(TBH, 0);
    rig.next();
    rig.write(CRA, 0x01);
    rig.write(CRB, 0x41);
    let start = rig.cycle;
    let mut a = Vec::new();
    let mut b = Vec::new();
    for _ in 0..30 {
        rig.next();
        let icr = rig.read(ICR);
        if icr & 0x01 != 0 {
            a.push(rig.cycle - start);
        }
        if icr & 0x02 != 0 {
            b.push(rig.cycle - start);
        }
    }
    assert_eq!(a, [5, 9, 13, 17, 21, 25, 29]);
    assert_eq!(b, [14, 26]);
    assert_eq!(rig.read(CRB), 0x41);

    // A step needs B running both at A's underflow and in the next cycle; CNT (mode 01)
    // idles high, so it never counts.
    for (before, after, counts) in [
        (0x40, 0x41, false),
        (0x41, 0x40, false),
        (0x21, 0x21, false),
        (0x41, 0x41, true),
    ] {
        let mut rig = Rig::new(CiaModel::Mos6526A);
        rig.latch_a(3);
        rig.write(TBL, 2);
        rig.write(TBH, 0);
        rig.next();
        rig.write(CRA, 0x01);
        rig.write(CRB, before);
        for _ in 0..5 {
            rig.next();
        }
        rig.write(CRB, after);
        for _ in 0..3 {
            rig.next();
        }
        let b = rig.read(TBL);
        assert_eq!(b == 1, counts, "CRB {before:02X} -> {after:02X}");
    }

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.write(TBL, 4);
    rig.write(TBH, 0);
    rig.next();
    rig.write(CRB, 0x09);
    let start = rig.cycle;
    let mut counts = Vec::new();
    for _ in 0..4 {
        rig.next();
        counts.push(u16::from(rig.read(TBL)) | u16::from(rig.read(TBH)) << 8);
    }
    assert_eq!(counts, [4, 4, 3, 2]);
    assert_eq!(rig.flagged(0x02, 10), [start + 6]);
    assert_eq!(rig.read(CRB), 0x08, "one-shot clears START");
}

/// Runs `rig` up to cycle `start + offset`, collecting the offsets at which the IRQ line is
/// low (asserted) after the tick.
fn irq_until(rig: &mut Rig, start: u64, offset: u64, low: &mut Vec<u64>) {
    while rig.cycle < start + offset {
        rig.next();
        if rig.lines.irq_cia1 {
            low.push(rig.cycle - start);
        }
    }
}

/// S5: the ICR mask is set (bit 7 = 1) or cleared (bit 7 = 0) bit by bit; a source flags
/// whether or not it is masked, but only an enabled one pulls the line, at once from an
/// underflow or in the next cycle from a mask write uncovering a pending flag. Reading the
/// ICR returns the flags with bit 7 for a triggered output, releasing the line in the next
/// cycle and clearing the flags in the one after (libsidplayfp `InterruptSource::clear`). CIA2's output is the NMI line instead.
#[test]
fn icr() {
    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(3);
    rig.write(ICR, 0x81);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    let mut low = Vec::new();
    irq_until(&mut rig, start, 6, &mut low);
    assert_eq!(low, [5, 6]);
    assert_eq!(rig.read(ICR), 0x81);
    irq_until(&mut rig, start, 7, &mut low);
    assert_eq!(low, [5, 6], "released in the next cycle");
    assert_eq!(
        rig.read(ICR),
        0x81,
        "the flags clear two cycles after the read"
    );

    rig.write(ICR, 0x01);
    irq_until(&mut rig, start, 10, &mut low);
    assert_eq!(rig.read(ICR), 0x01, "a masked source still flags");
    irq_until(&mut rig, start, 14, &mut low);
    rig.write(ICR, 0x81);
    irq_until(&mut rig, start, 15, &mut low);
    assert_eq!(
        low,
        [5, 6, 15],
        "uncovering the pending flag pulls the line next cycle"
    );
    assert_eq!(rig.read(ICR), 0x81);

    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(3);
    rig.write(ICR, 0x83);
    rig.write(ICR, 0x02);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    let mut low = Vec::new();
    irq_until(&mut rig, start, 5, &mut low);
    assert_eq!(low, [5], "clearing B's enable leaves A's");

    let mut rig = Rig::with(CiaModel::Mos6526A, Output::Nmi);
    rig.latch_a(3);
    rig.write(ICR, 0x81);
    rig.write(CRA, 0x01);
    for _ in 0..5 {
        rig.next();
    }
    assert!(rig.lines.nmi_cia2 && !rig.lines.irq_cia1);
}

/// The offsets after its start write at which a 3-cycle timer A pulls the line, and after
/// a mask write uncovering its pending flag.
fn first_low(model: CiaModel) -> (u64, u64) {
    let mut rig = Rig::new(model);
    rig.latch_a(3);
    rig.write(ICR, 0x81);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    let mut low = Vec::new();
    irq_until(&mut rig, start, 8, &mut low);
    rig.read(ICR);
    rig.write(ICR, 0x01);
    irq_until(&mut rig, start, 14, &mut low);
    rig.write(ICR, 0x81);
    irq_until(&mut rig, start, 18, &mut low);
    (low[0], low.into_iter().find(|&n| n > 14).unwrap() - 14)
}

/// S6: the old 6526 pulls the line one cycle later than the 6526A (spec §3.3; libsidplayfp
/// `InterruptSource6526::trigger` schedules with a one-cycle delay).
#[test]
fn model_delay() {
    assert_eq!(first_low(CiaModel::Mos6526A), (5, 1));
    assert_eq!(first_low(CiaModel::Mos6526), (6, 2));
}

/// The ports read back their output bits, every input pulled high (no key pressed); the
/// serial port is not modelled, its register reading back what was written.
#[test]
fn unmodelled_registers() {
    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.write(0xDC00, 0x28);
    rig.write(0xDC02, 0x0F);
    rig.write(0xDC01, 0x00);
    rig.write(0xDC0C, 0x34);
    let regs = [0xDC00, 0xDC01, 0xDC02, 0xDC0C].map(|a| rig.read(a));
    assert_eq!(regs, [0xF8, 0xFF, 0x0F, 0x34]);
}

/// S5: the ICR write races (libsidplayfp `InterruptSource::set`/`isTriggered`): a mask write
/// in the cycle after an ICR read does not trigger; one in the cycle after another ICR write
/// that masks the pending flags off cancels the interrupt that write scheduled; and one while
/// an interrupt is already on its way does not delay it.
#[test]
fn icr_write_races() {
    let mut rig = Rig::new(CiaModel::Mos6526A);
    rig.latch_a(3);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    let mut low = Vec::new();
    irq_until(&mut rig, start, 6, &mut low);
    assert_eq!(rig.read(ICR), 0x01);
    irq_until(&mut rig, start, 7, &mut low);
    rig.write(ICR, 0x81);
    irq_until(&mut rig, start, 9, &mut low);
    assert_eq!(
        low,
        [9],
        "ignored after a read, the mask holds for the next underflow"
    );

    let mut rig = Rig::new(CiaModel::Mos6526);
    rig.latch_a(3);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    let mut low = Vec::new();
    irq_until(&mut rig, start, 6, &mut low);
    rig.write(ICR, 0x81);
    irq_until(&mut rig, start, 7, &mut low);
    rig.write(ICR, 0x01);
    irq_until(&mut rig, start, 10, &mut low);
    assert!(
        low.is_empty(),
        "masked off again, the interrupt is cancelled"
    );

    let (mut rig, start) = Rig::timers(CiaModel::Mos6526, 3, 5, 0x00);
    let mut low = Vec::new();
    irq_until(&mut rig, start, 6, &mut low);
    rig.write(ICR, 0x81);
    irq_until(&mut rig, start, 8, &mut low);
    assert_eq!(
        low,
        [8],
        "a masked source firing after the write cancels nothing"
    );

    let mut rig = Rig::new(CiaModel::Mos6526);
    rig.latch_a(3);
    rig.write(ICR, 0x81);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    let mut low = Vec::new();
    irq_until(&mut rig, start, 5, &mut low);
    rig.write(ICR, 0x82);
    irq_until(&mut rig, start, 6, &mut low);
    assert_eq!(low, [6], "the pending interrupt keeps its cycle");
}

/// S5: the ICR read races (libsidplayfp `InterruptSource`, cia-int's "TB bug"): a source
/// firing while a read's clear is pending still flags, but triggers only if it is enabled
/// itself, cannot re-trigger an output already triggered, and on the 6526A interrupts a cycle
/// late when the read came the cycle before; the 6526's read clears the sources at once (bit
/// 7 two cycles later, as on the 6526A), and timer B firing then interrupts but loses its
/// flag.
#[test]
fn icr_read_races() {
    let (mut rig, start) = Rig::timers(CiaModel::Mos6526A, 3, 6, 0x01);
    let mut low = Vec::new();
    irq_until(&mut rig, start, 6, &mut low);
    rig.read(ICR);
    irq_until(&mut rig, start, 9, &mut low);
    assert_eq!(
        low,
        [5, 6, 9],
        "masked B, firing as the clear lands, stays quiet"
    );

    let (mut rig, start) = Rig::timers(CiaModel::Mos6526A, 3, 4, 0x03);
    let mut low = Vec::new();
    irq_until(&mut rig, start, 5, &mut low);
    assert_eq!(rig.read(ICR), 0x81);
    irq_until(&mut rig, start, 8, &mut low);
    assert_eq!(
        low,
        [5],
        "B firing behind the read finds the output triggered"
    );
    assert_eq!(rig.read(ICR), 0x02, "and flags without an interrupt");

    let (mut rig, start) = Rig::timers(CiaModel::Mos6526A, 3, 9, 0x01);
    let mut low = Vec::new();
    irq_until(&mut rig, start, 4, &mut low);
    assert_eq!(rig.read(ICR), 0x00);
    irq_until(&mut rig, start, 6, &mut low);
    assert_eq!(
        low,
        [6],
        "A firing right after a read interrupts a cycle late"
    );
    assert_eq!(rig.read(ICR), 0x81);

    let (mut rig, start) = Rig::timers(CiaModel::Mos6526, 9, 3, 0x02);
    let mut low = Vec::new();
    irq_until(&mut rig, start, 4, &mut low);
    rig.read(ICR);
    irq_until(&mut rig, start, 5, &mut low);
    assert_eq!(rig.read(ICR), 0x00, "B fired right after a read: no flag");

    let (mut rig, start) = Rig::timers(CiaModel::Mos6526, 9, 3, 0x02);
    let mut low = Vec::new();
    irq_until(&mut rig, start, 4, &mut low);
    rig.read(ICR);
    irq_until(&mut rig, start, 7, &mut low);
    assert_eq!(low, [6, 7], "yet it interrupts");
    assert_eq!(rig.read(ICR), 0x80);

    let (mut rig, start) = Rig::timers(CiaModel::Mos6526, 3, 9, 0x01);
    let mut low = Vec::new();
    irq_until(&mut rig, start, 6, &mut low);
    assert_eq!(rig.read(ICR), 0x81);
    rig.next();
    assert_eq!(
        rig.read(ICR),
        0x80,
        "the 6526's read clears the sources at once"
    );
}

/// S5: on the 6526 a read clears the sources at once and only bit 7 later (VICE `ciacore.c`
/// `read_icr`, `cia_run_ifr_cycle`), so back-to-back reads (`inc $dd0d,x`) do not wipe a
/// source firing right after the second one, nor its interrupt (VICE testprog
/// `CIA/dd0dtest` test 10).
#[test]
fn back_to_back_reads_keep_a_later_flag() {
    let mut rig = Rig::new(CiaModel::Mos6526);
    rig.latch_a(9);
    rig.write(ICR, 0x81);
    rig.write(CRA, 0x01);
    let start = rig.cycle;
    let mut low = Vec::new();
    irq_until(&mut rig, start, 9, &mut low);
    rig.read(ICR);
    irq_until(&mut rig, start, 10, &mut low);
    rig.read(ICR);
    irq_until(&mut rig, start, 14, &mut low);
    assert_eq!(
        low,
        [12, 13, 14],
        "the flag right after the reads interrupts"
    );
    assert_eq!(rig.read(ICR), 0x81, "and both its bits stay set");
}
