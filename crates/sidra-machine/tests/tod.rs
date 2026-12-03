//! The CIA time-of-day clock, driven through the [`Chip`] interface: the machine pulses the
//! TOD pin with each power-line tick. Behaviour after VICE testprogs `CIA/tod/readme.txt`.

use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::{Chip, Lines};

const TEN: u16 = 0xDC08;
const SEC: u16 = 0xDC09;
const MIN: u16 = 0xDC0A;
const HR: u16 = 0xDC0B;
const ICR: u16 = 0xDC0D;
const CRA: u16 = 0xDC0E;
const CRB: u16 = 0xDC0F;

struct Rig {
    cia: Cia,
    lines: Lines,
    cycle: u64,
}

impl Rig {
    fn new() -> Self {
        Self {
            cia: Cia::new(CiaModel::Mos6526A, Output::Irq),
            lines: Lines::default(),
            cycle: 0,
        }
    }

    fn tick(&mut self, tod: bool) {
        self.cycle += 1;
        self.lines.tod = tod;
        self.cia.tick(self.cycle, &mut self.lines);
    }

    /// `n` power-line ticks, each a one-cycle pulse on the TOD pin followed by a quiet cycle.
    fn power_line(&mut self, n: usize) {
        for _ in 0..n {
            self.tick(true);
            self.tick(false);
        }
    }

    /// Reads hours to tenths, which latches and releases the clock.
    fn time(&mut self) -> [u8; 4] {
        [HR, MIN, SEC, TEN].map(|r| self.cia.read(r))
    }

    /// Writes hours to tenths, which stops the clock and starts it again.
    fn set(&mut self, [hr, min, sec, ten]: [u8; 4]) {
        for (r, v) in [(HR, hr), (MIN, min), (SEC, sec), (TEN, ten)] {
            self.cia.write(r, v);
        }
    }
}

#[test]
fn the_clock_powers_up_stopped_at_one_oclock() {
    let mut rig = Rig::new();

    rig.power_line(100);

    assert_eq!(rig.time(), [0x01, 0x00, 0x00, 0x00]);
}

#[test]
fn writing_tenths_starts_the_clock_and_every_sixth_power_line_tick_counts_at_60_hz() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);

    rig.power_line(5);
    let before = rig.time();
    rig.power_line(1);

    assert_eq!((before, rig.time()), ([1, 0, 0, 0], [1, 0, 0, 1]));
}

#[test]
fn cra_bit_7_counts_every_fifth_tick_at_50_hz() {
    let mut rig = Rig::new();
    rig.cia.write(CRA, 0x80);
    rig.set([0x01, 0x00, 0x00, 0x00]);

    rig.power_line(4);
    let before = rig.time();
    rig.power_line(1);

    assert_eq!((before, rig.time()), ([1, 0, 0, 0], [1, 0, 0, 1]));
}

#[test]
fn a_tenth_counts_on_the_rising_edge_not_the_level() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);

    for _ in 0..12 {
        rig.tick(true);
    }

    assert_eq!(rig.time(), [1, 0, 0, 0]);
}

#[test]
fn the_divider_restarts_after_each_tenth() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);

    rig.power_line(11);
    let before = rig.time();
    rig.power_line(1);

    assert_eq!((before, rig.time()), ([1, 0, 0, 1], [1, 0, 0, 2]));
}

/// VICE `ciacore_inttod`: the divider counts 0–5 and wraps, comparing only on a tick, so
/// switching to 50 Hz with it already past 4 costs a full lap.
#[test]
fn switching_to_50_hz_past_the_match_wraps_the_divider() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);
    rig.power_line(5);
    rig.cia.write(CRA, 0x80);

    rig.power_line(5);
    let before = rig.time();
    rig.power_line(1);

    assert_eq!((before, rig.time()), ([1, 0, 0, 0], [1, 0, 0, 1]));
}

#[test]
fn writing_hours_stops_the_clock() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);

    rig.cia.write(HR, 0x02);
    rig.power_line(12);

    assert_eq!(rig.time(), [2, 0, 0, 0]);
}

#[test]
fn restarting_a_stopped_clock_clears_the_divider() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);
    rig.power_line(3);

    rig.set([0x01, 0x00, 0x00, 0x00]);
    rig.power_line(5);
    let before = rig.time();
    rig.power_line(1);

    assert_eq!((before, rig.time()), ([1, 0, 0, 0], [1, 0, 0, 1]));
}

/// VICE `ciacore_store`: the divider is cleared only when writing tenths restarts a stopped
/// clock; a write while it runs keeps the phase.
#[test]
fn writing_tenths_while_running_keeps_the_divider_phase() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);
    rig.power_line(3);

    rig.cia.write(TEN, 0x05);
    rig.power_line(3);

    assert_eq!(rig.time(), [1, 0, 0, 6]);
}

/// The time after one tenth from `start` (hours to tenths) at 60 Hz.
fn after_a_tenth(start: [u8; 4]) -> [u8; 4] {
    let mut rig = Rig::new();
    rig.set(start);
    rig.power_line(6);
    rig.time()
}

#[test]
fn tenths_carry_through_seconds_minutes_and_hours_in_bcd() {
    assert_eq!(
        after_a_tenth([0x01, 0x00, 0x00, 0x08]),
        [0x01, 0x00, 0x00, 0x09]
    );
    assert_eq!(
        after_a_tenth([0x01, 0x00, 0x09, 0x09]),
        [0x01, 0x00, 0x10, 0x00]
    );
    assert_eq!(
        after_a_tenth([0x01, 0x58, 0x59, 0x09]),
        [0x01, 0x59, 0x00, 0x00]
    );
    assert_eq!(
        after_a_tenth([0x01, 0x09, 0x59, 0x09]),
        [0x01, 0x10, 0x00, 0x00]
    );
    assert_eq!(
        after_a_tenth([0x09, 0x59, 0x59, 0x09]),
        [0x10, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        after_a_tenth([0x81, 0x59, 0x59, 0x09]),
        [0x82, 0x00, 0x00, 0x00]
    );
}

#[test]
fn eleven_to_twelve_flips_pm() {
    assert_eq!(
        after_a_tenth([0x11, 0x59, 0x59, 0x09]),
        [0x92, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        after_a_tenth([0x91, 0x59, 0x59, 0x09]),
        [0x12, 0x00, 0x00, 0x00]
    );
}

#[test]
fn invalid_digits_count_on_within_their_bits() {
    // fix-tsec/fix-sec/fix-min: digits compare by value, so $F wraps to 0 without a carry.
    assert_eq!(
        after_a_tenth([0x01, 0x00, 0x00, 0x0F]),
        [0x01, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        after_a_tenth([0x01, 0x00, 0x7F, 0x09]),
        [0x01, 0x00, 0x70, 0x00]
    );
    assert_eq!(
        after_a_tenth([0x01, 0x7F, 0x59, 0x09]),
        [0x01, 0x70, 0x00, 0x00]
    );
}

#[test]
fn writes_keep_only_the_digit_bits() {
    let mut rig = Rig::new();

    rig.set([0xFF, 0xFF, 0xFF, 0xFF]);

    assert_eq!(rig.time(), [0x9F, 0x7F, 0x7F, 0x0F]);
}

#[test]
fn writing_hour_12_as_time_flips_pm_and_twelve_rolls_to_one() {
    // hour-test.prg: $12 reads back as PM 12, $92 as AM 12.
    assert_eq!(
        after_a_tenth([0x12, 0x00, 0x00, 0x00]),
        [0x92, 0x00, 0x00, 0x01]
    );
    assert_eq!(
        after_a_tenth([0x92, 0x59, 0x59, 0x09]),
        [0x01, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        after_a_tenth([0x12, 0x59, 0x59, 0x09]),
        [0x81, 0x00, 0x00, 0x00]
    );
}

#[test]
fn reading_hours_latches_the_time_until_tenths_are_read() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);

    rig.cia.read(HR);
    rig.power_line(6);
    let latched = [HR, MIN, SEC, TEN].map(|r| rig.cia.read(r));
    let released = rig.cia.read(TEN);

    assert_eq!((latched, released), ([1, 0, 0, 0], 1));
}

#[test]
fn minutes_to_tenths_read_on_the_fly_without_latching() {
    let mut rig = Rig::new();
    rig.set([0x01, 0x00, 0x00, 0x00]);

    rig.cia.read(SEC);
    rig.power_line(6);

    assert_eq!(rig.cia.read(TEN), 1);
}

impl Rig {
    fn set_alarm(&mut self, time: [u8; 4]) {
        self.cia.write(CRB, 0x80);
        self.set(time);
        self.cia.write(CRB, 0x00);
    }

    /// The ICR's alarm flag, read a few cycles after the last access.
    fn alarm(&mut self) -> bool {
        self.tick(false);
        self.tick(false);
        self.cia.read(ICR) & 0x04 != 0
    }
}

#[test]
fn the_alarm_flags_icr_bit_2_when_the_clock_reaches_it() {
    let mut rig = Rig::new();
    rig.set_alarm([0x01, 0x00, 0x00, 0x01]);
    rig.set([0x01, 0x00, 0x00, 0x00]);
    // The alarm's hour alone already matched the power-up time 01:00:00.0.
    let _ = rig.alarm();
    let early = rig.alarm();

    rig.power_line(6);

    assert_eq!((early, rig.alarm()), (false, true));
}

#[test]
fn alarm_writes_neither_stop_nor_start_the_clock() {
    // write-stop.prg
    let mut rig = Rig::new();
    rig.set_alarm([0x02, 0x00, 0x00, 0x00]);
    rig.power_line(6);
    let stopped = rig.time();
    rig.set([0x01, 0x00, 0x00, 0x00]);
    rig.set_alarm([0x02, 0x00, 0x00, 0x00]);
    rig.power_line(6);

    assert_eq!((stopped, rig.time()), ([1, 0, 0, 0], [1, 0, 0, 1]));
}

#[test]
fn alarm_hour_12_is_stored_as_written() {
    let mut rig = Rig::new();
    rig.set_alarm([0x12, 0x00, 0x00, 0x00]);
    rig.set([0x92, 0x00, 0x00, 0x00]);

    // $92 written as time is AM 12 ($12), the alarm's $12 unflipped.
    assert!(rig.alarm());
}

#[test]
fn writing_the_time_byte_by_byte_flags_the_alarm_once_all_match() {
    // hammerfist1.prg: alarm 00:00:00.0, time 09:12:30.3, then zeros from tenths to hours.
    let mut rig = Rig::new();
    rig.set([0x09, 0x12, 0x30, 0x03]);
    let mut flags = vec![rig.alarm()];

    for reg in [TEN, SEC, MIN, HR] {
        rig.cia.write(reg, 0);
        flags.push(rig.alarm());
    }

    assert_eq!(flags, [false, false, false, false, true]);
}

#[test]
fn rewriting_an_unchanged_matching_time_does_not_flag_the_alarm_again() {
    let mut rig = Rig::new();
    rig.set_alarm([0x01, 0x00, 0x00, 0x00]);
    let first = rig.alarm();

    rig.set([0x01, 0x00, 0x00, 0x00]);

    assert_eq!((first, rig.alarm()), (true, false));
}
