//! The CIA serial port in output mode, driven through the [`Chip`] interface: timer A's
//! underflows clock CNT, and the serial-port interrupt (ICR bit 3) follows the eighth bit.
//! Timing after libsidplayfp `SerialPort.cpp`, as pinned by VICE testprogs
//! `CIA/shiftregister` (VICE bug 1219).

use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::{Chip, Lines};

const TAL: u16 = 0xDC04;
const TAH: u16 = 0xDC05;
const SDR: u16 = 0xDC0C;
const ICR: u16 = 0xDC0D;
const CRA: u16 = 0xDC0E;

/// Timer A in continuous mode with the serial port set to output.
const OUT_START: u8 = 0x41;

struct Rig {
    cia: Cia,
    lines: Lines,
    cycle: u64,
}

impl Rig {
    /// A stopped CIA with timer A's latch loaded and `mask` enabled.
    fn new(model: CiaModel, latch: u16, mask: u8) -> Self {
        let mut rig = Self {
            cia: Cia::new(model, Output::Irq),
            lines: Lines::default(),
            cycle: 0,
        };
        rig.next();
        rig.cia.write(TAL, latch as u8);
        rig.cia.write(TAH, (latch >> 8) as u8);
        rig.cia.write(ICR, 0x80 | mask);
        rig.next();
        rig
    }

    fn next(&mut self) {
        self.cycle += 1;
        self.cia.tick(self.cycle, &mut self.lines);
    }

    /// The cycles, among the next `n`, in which the output goes low; each is acknowledged
    /// by an ICR read in the same cycle.
    fn lows(&mut self, n: usize) -> Vec<u64> {
        let mut lows = Vec::new();
        for _ in 0..n {
            self.next();
            if self.lines.irq_cia1 {
                lows.push(self.cycle);
                self.cia.read(ICR);
            }
        }
        lows
    }
}

/// Starts timer A in output mode and returns the cycles, relative to the start write, in
/// which the output goes low over the next `n`.
fn start(mut rig: Rig, n: usize) -> Vec<u64> {
    rig.cia.write(CRA, OUT_START);
    let at = rig.cycle;
    rig.lows(n).into_iter().map(|c| c - at).collect()
}

#[test]
fn a_byte_shifts_out_in_sixteen_underflows_then_interrupts() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let ta = start(Rig::new(model, 3, 0x01), 100);
        let mut rig = Rig::new(model, 3, 0x08);
        rig.cia.write(CRA, 0x40);
        rig.next();
        rig.cia.write(SDR, 0xA5);
        rig.next();
        rig.next();

        let sp = start(rig, 100);

        // libsidplayfp: CNT flips two cycles after each underflow; the interrupt comes two
        // cycles after the fifteenth flip.
        assert_eq!(sp, vec![ta[14] + 4], "{model:?}");
    }
}

/// libsidplayfp's flip, scheduled before the timer's own event, lands ahead of the next
/// underflow in the same cycle, so a latch of 1 still shifts a bit every underflow.
#[test]
fn underflows_two_cycles_apart_still_shift_every_underflow() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let ta = start(Rig::new(model, 1, 0x01), 100);
        let mut rig = Rig::new(model, 1, 0x08);
        rig.cia.write(CRA, 0x40);
        rig.next();
        rig.cia.write(SDR, 0xA5);
        rig.next();
        rig.next();

        let sp = start(rig, 100);

        assert_eq!(sp, vec![ta[14] + 4], "{model:?}");
    }
}

/// A byte written while another shifts waits behind it and follows straight on.
#[test]
fn a_second_byte_follows_the_first_without_a_gap() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let ta = start(Rig::new(model, 3, 0x01), 200);
        let mut rig = Rig::new(model, 3, 0x08);
        rig.cia.write(CRA, 0x40);
        rig.next();
        rig.cia.write(SDR, 0xA5);
        rig.next();
        rig.next();
        rig.cia.write(SDR, 0x5A);
        rig.next();
        rig.next();

        let sp = start(rig, 200);

        assert_eq!(sp, vec![ta[14] + 4, ta[30] + 4], "{model:?}");
    }
}

/// In input mode the port listens on CNT: a byte written to SDR is not shifted out.
#[test]
fn a_byte_written_in_input_mode_stays_put() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let mut rig = Rig::new(model, 3, 0x08);
        rig.cia.write(CRA, 0x01);
        rig.next();
        rig.cia.write(SDR, 0xA5);

        assert_eq!(rig.lows(200), [], "{model:?}");
    }
}

/// The cycle after the output goes low on this model: the 6526 lags a cycle.
const fn delay(model: CiaModel) -> u64 {
    match model {
        CiaModel::Mos6526 => 1,
        CiaModel::Mos6526A => 0,
    }
}

/// Starts shifting a byte out with this latch; returns the rig and the cycles CNT flips in
/// (two cycles after each underflow, taken from the 6526A's timer A interrupts).
fn shifting(model: CiaModel, latch: u16) -> (Rig, Vec<u64>) {
    let ta = start(Rig::new(CiaModel::Mos6526A, latch, 0x01), 400);
    let mut rig = Rig::new(model, latch, 0x08);
    rig.cia.write(CRA, 0x40);
    rig.next();
    rig.cia.write(SDR, 0xA5);
    rig.next();
    rig.next();
    rig.cia.write(CRA, OUT_START);
    let at = rig.cycle;
    (rig, ta.into_iter().map(|u| at + u + 2).collect())
}

/// Switches the serial port to input (stopping timer A) in `cycle` and back to output ten
/// cycles later; returns the cycles after each switch in which the output goes low.
fn cut_at(mut rig: Rig, cycle: u64) -> (Vec<u64>, Vec<u64>) {
    while rig.cycle < cycle {
        rig.next();
    }
    rig.cia.write(CRA, 0x00);
    let at = rig.cycle;
    let stop = rig.lows(10).into_iter().map(|c| c - at).collect();
    rig.cia.write(CRA, 0x40);
    let at = rig.cycle;
    (stop, rig.lows(20).into_iter().map(|c| c - at).collect())
}

/// libsidplayfp `switchSerialDirection`: CNT low in either of the two previous cycles
/// forces the byte to finish, interrupting two cycles after output resumes. CNT rises
/// again at the second flip.
#[test]
fn a_byte_cut_while_cnt_was_recently_low_finishes_when_output_resumes() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[0] + 1).1, [2 + delay(model)], "{model:?}");
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[1] + 1).1, [2 + delay(model)], "{model:?}");
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[1] + 2).1, [], "{model:?}");
    }
}

/// With CNT high long enough, a flip due in the next cycle still forces the finish.
#[test]
fn a_byte_cut_just_before_a_flip_finishes_when_output_resumes() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[2] - 1).1, [2 + delay(model)], "{model:?}");
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[2] - 2).1, [], "{model:?}");
    }
}

/// libsidplayfp `flipFake`: underflows in consecutive cycles toggle CNT once, then keep
/// replacing a dummy flip, so the byte never finishes but CNT stays low.
#[test]
fn back_to_back_underflows_toggle_cnt_once_and_stall() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let (mut rig, _) = shifting(model, 0);
        assert_eq!(rig.lows(200), [], "{model:?}");
        let cycle = rig.cycle + 1;
        assert_eq!(cut_at(rig, cycle).1, [2 + delay(model)], "{model:?}");
    }
}

/// The dummy flip expires once the underflows stop, so a slower timer finishes the byte.
#[test]
fn a_stalled_byte_finishes_once_the_underflows_slow_down() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let (mut rig, _) = shifting(model, 0);
        rig.lows(50);
        rig.cia.write(CRA, 0x40);
        rig.next();
        rig.cia.write(TAL, 7);
        rig.cia.write(TAH, 0);
        rig.next();
        rig.next();
        rig.cia.write(CRA, OUT_START);

        assert_eq!(rig.lows(400).len(), 1, "{model:?}");
    }
}

/// libsidplayfp `startSdr`: an SDR write reaches the shift register at φ2 of the next cycle,
/// after that cycle's underflow, so the byte waits for the following one.
#[test]
fn a_byte_written_the_cycle_before_an_underflow_waits_for_the_next() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let sp = |lead: u64| {
            let ta = start(Rig::new(CiaModel::Mos6526A, 2, 0x01), 40);
            let mut rig = Rig::new(model, 2, 0x08);
            rig.cia.write(CRA, OUT_START);
            let underflow = rig.cycle + ta[3];
            while rig.cycle < underflow - lead {
                rig.next();
            }
            rig.cia.write(SDR, 0xA5);
            rig.lows(200)
        };
        assert_eq!(sp(1)[0] - sp(2)[0], 3, "{model:?}");
    }
}

/// VICE testprog `cia-sdr-icr-test2` (reference `generate-test2.c`): switching to input
/// once the byte is under way flags the serial port at once: from three cycles after the
/// first flip, and while back-to-back underflows stall it.
#[test]
fn a_byte_cut_once_under_way_interrupts_at_once() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let now = [1 + delay(model)];
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[0] - 1).0, [], "{model:?}");
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[0] + 1).0, [], "{model:?}");
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[0] + 2).0, now, "{model:?}");
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[1]).0, now, "{model:?}");
        let (rig, flips) = shifting(model, 7);
        assert_eq!(cut_at(rig, flips[13]).0, now, "{model:?}");
        let (mut rig, _) = shifting(model, 0);
        rig.lows(50);
        let cycle = rig.cycle + 1;
        assert_eq!(cut_at(rig, cycle).0, now, "{model:?}");
    }
}

/// After the fifteenth flip the byte has already interrupted, and a cut adds nothing.
#[test]
fn a_byte_cut_after_its_interrupt_does_not_interrupt_again() {
    for model in [CiaModel::Mos6526, CiaModel::Mos6526A] {
        let (mut rig, flips) = shifting(model, 7);
        let done = flips[14] + 2 + delay(model);
        while rig.cycle < done - 1 {
            rig.next();
        }
        assert_eq!(rig.lows(1), [done], "{model:?}");
        assert_eq!(cut_at(rig, done + 1).0, [], "{model:?}");
    }
}
