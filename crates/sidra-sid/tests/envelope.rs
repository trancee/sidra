//! The ADSR envelope generator (spec §3.9), seen through ENV3 and `envelope`.

use sidra_sid::registry::{MOS8580, Param, Params};
use sidra_sid::{Model, Sid};

const V3: u8 = 14;
const CONTROL: u8 = 4;
const AD: u8 = 5;
const SR: u8 = 6;
const ENV3: u8 = 0x1C;

const GATE: u8 = 0x01;

/// Cycles per counter step for rate nibbles $0–$F (spec §3.9).
const PERIODS: [u32; 16] = [
    9, 32, 63, 95, 149, 220, 267, 313, 392, 977, 1954, 3126, 3907, 11720, 19532, 31251,
];

fn gated(ad: u8, sr: u8) -> Sid {
    let mut sid = Sid::new(Model::Mos8580);
    sid.write(V3 + AD, ad);
    sid.write(V3 + SR, sr);
    sid.write(V3 + CONTROL, GATE);
    sid
}

/// The step lands two cycles after the prescaler match (fitted to VICE testprogs r46460
/// SID/env_test).
#[test]
fn each_attack_rate_steps_the_counter_once_per_period_two_cycles_late() {
    for (rate, &period) in PERIODS.iter().enumerate() {
        let mut sid = gated((rate as u8) << 4, 0x00);
        sid.clock(period + 1);
        assert_eq!(sid.read(ENV3), 0, "rate {rate:X}");
        sid.clock(1);
        assert_eq!(sid.read(ENV3), 1, "rate {rate:X}");
        assert_eq!(sid.envelope(2), 1, "rate {rate:X}");
    }
}

#[test]
fn without_an_attack_step_delay_the_step_lands_on_the_match() {
    let params = Params {
        attack_step_delay: Param {
            value: 0,
            ..MOS8580.attack_step_delay
        },
        ..MOS8580
    };
    let mut sid = Sid::with_params(Model::Mos8580, &params);
    sid.write(V3 + CONTROL, GATE);
    sid.clock(8);
    assert_eq!(sid.envelope(2), 0);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 1);
}

/// Clocks one cycle at a time, returning each new counter value and the cycles it took.
fn steps(sid: &mut Sid, count: usize) -> Vec<(u8, u32)> {
    let (mut out, mut last, mut cycles) = (Vec::new(), sid.envelope(2), 0);
    while out.len() < count {
        sid.clock(1);
        cycles += 1;
        assert!(cycles <= 31251 * 30, "counter stuck at {last:#04x}");
        if sid.envelope(2) != last {
            last = sid.envelope(2);
            out.push((last, cycles));
            cycles = 0;
        }
    }
    out
}

/// The exponential divider after decaying from `from`, which set it at the last breakpoint.
fn divider(from: u8) -> u32 {
    match from {
        0x5E..=0xFF => 1,
        0x37..=0x5D => 2,
        0x1B..=0x36 => 4,
        0x0F..=0x1A => 8,
        0x07..=0x0E => 16,
        _ => 30,
    }
}

#[test]
fn attack_is_linear_and_decay_is_exponential_down_to_a_frozen_zero() {
    let mut sid = gated(0x00, 0x00);
    // Attack steps land two cycles after their match, so the first takes 11 cycles and the
    // first decay step, back on the match, follows the last attack step after 7.
    let attack = steps(&mut sid, 0xFF);
    assert!(
        attack
            .iter()
            .zip(1..=0xFF)
            .all(|(&step, value)| step == (value, if value == 1 { 11 } else { 9 }))
    );
    let decay = steps(&mut sid, 0xFF);
    for (&(value, cycles), from) in decay.iter().zip((1..=0xFF).rev()) {
        let late = if from == 0xFF { 2 } else { 0 };
        assert_eq!(
            (value, cycles),
            (from - 1, 9 * divider(from) - late),
            "from {from:#04x}"
        );
    }
    sid.clock(0x10000);
    assert_eq!(sid.envelope(2), 0);
}

/// Writes voice 3's control register.
fn gate(sid: &mut Sid, on: bool) {
    sid.write(V3 + CONTROL, u8::from(on) * GATE);
}

#[test]
fn the_exponential_divider_stays_latched_from_the_last_breakpoint() {
    let mut sid = gated(0x00, 0x00);
    sid.clock(9 * 0x60 + 2);
    assert_eq!(sid.envelope(2), 0x60);
    gate(&mut sid, false);
    // Two cycles past the match, so the second match after it steps.
    assert_eq!(steps(&mut sid, 1), [(0x5F, 16)]);
}

#[test]
fn a_rate_change_does_not_reset_the_prescaler() {
    let mut sid = gated(0xF0, 0x00);
    sid.clock(1000);
    sid.write(V3 + AD, 0x00);
    sid.clock(32775 + 2 - 1000);
    assert_eq!(sid.envelope(2), 0);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 1);

    let mut sid = gated(0xF0, 0x00);
    sid.clock(5);
    sid.write(V3 + AD, 0x00);
    sid.clock(3 + 2);
    assert_eq!(sid.envelope(2), 0);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 1);
}

/// The sustain comparator tests equality, so a level raised above the counter never matches.
#[test]
fn decay_holds_at_the_sustain_nibble_in_both_halves_and_never_counts_back_up() {
    let mut sid = gated(0x00, 0xA0);
    sid.clock(0x10000);
    assert_eq!(sid.envelope(2), 0xAA);
    sid.write(V3 + SR, 0x50);
    sid.clock(0x10000);
    assert_eq!(sid.envelope(2), 0x55);
    sid.write(V3 + SR, 0x90);
    sid.clock(0x10000);
    assert_eq!(sid.envelope(2), 0);
}

#[test]
fn the_first_cycle_after_gate_on_runs_at_the_old_rate_and_direction() {
    let mut sid = gated(0x00, 0xF0);
    sid.clock(2295 + 2);
    assert_eq!(sid.envelope(2), 0xFF);
    gate(&mut sid, false);
    sid.clock(36 - 2);
    assert_eq!(sid.envelope(2), 0xFB);
    sid.clock(8);
    sid.write(V3 + AD, 0x10);
    gate(&mut sid, true);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 0xFA);
    sid.clock(31 + 2);
    assert_eq!(sid.envelope(2), 0xFA);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 0xFB);
}

#[test]
fn a_short_gate_pulse_at_zero_wraps_the_counter_to_ff() {
    let mut sid = Sid::new(Model::Mos8580);
    gate(&mut sid, true);
    sid.clock(2);
    gate(&mut sid, false);
    sid.clock(6);
    assert_eq!(sid.envelope(2), 0);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 0xFF);
}

#[test]
fn the_counter_stays_frozen_at_zero_without_a_gate() {
    let mut sid = Sid::new(Model::Mos8580);
    sid.clock(0x10000);
    assert_eq!(sid.read(ENV3), 0);
}

/// For two cycles after gate on the prescaler still compares against the old rate, but the
/// step already goes up and thaws a frozen zero (fitted to VICE testprogs r46460
/// SID/env_test, env_test_ra_ff00).
#[test]
fn a_release_match_in_the_two_cycles_after_gate_on_already_steps_up() {
    let mut sid = Sid::new(Model::Mos8580);
    sid.write(V3 + AD, 0xF0);
    // Release rate $0 matches on cycle 8; gate on lands on cycle 7.
    sid.clock(7);
    gate(&mut sid, true);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 0);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 1);
    sid.clock(1000);
    assert_eq!(sid.envelope(2), 1);
}

/// The third cycle after gate on compares against the decay period: an attack match due then
/// is missed and the prescaler runs a full wrap (fitted to VICE testprogs r46460 SID/env_test,
/// env_test_ra_0100).
#[test]
fn the_third_cycle_after_gate_on_compares_against_the_decay_rate() {
    let mut sid = Sid::new(Model::Mos8580);
    sid.write(V3 + AD, 0x01);
    // Gate on lands on cycle 6, so the match on cycle 8 meets the decay period of 32.
    sid.clock(6);
    gate(&mut sid, true);
    sid.clock(100);
    assert_eq!(sid.envelope(2), 0);
    sid.clock(2 + 32767 + 2 - 100);
    assert_eq!(sid.envelope(2), 0);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 1);

    // One cycle earlier the match lands in the attack period and steps two cycles later.
    let mut sid = Sid::new(Model::Mos8580);
    sid.write(V3 + AD, 0x01);
    sid.clock(5);
    gate(&mut sid, true);
    sid.clock(3 + 2);
    assert_eq!(sid.envelope(2), 0);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 1);
}

/// The attack step takes its direction at the prescaler match, so a gate off between the match
/// and the step still counts up (fitted to VICE testprogs r46460 SID/env_test, env_test_ar_1).
#[test]
fn a_gate_off_after_the_attack_match_still_steps_up() {
    let mut sid = gated(0x00, 0x00);
    sid.clock(11);
    assert_eq!(sid.envelope(2), 1);
    // The second match lands on cycle 18 and its step on cycle 20; gate off lands on cycle 18.
    sid.clock(6);
    gate(&mut sid, false);
    sid.clock(2);
    assert_eq!(sid.envelope(2), 1);
    sid.clock(1);
    assert_eq!(sid.envelope(2), 2);
}
