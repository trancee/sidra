//! Combined waveforms and waveform 0 (spec §3.9), with injected parameters.

use sidra_sid::registry::{Combined, MOS8580, Param, Params, Pulldown};
use sidra_sid::{Model, Sid};

const V3: u8 = 14;
const FREQ_HI: u8 = 1;
const CONTROL: u8 = 4;

const TEST: u8 = 0x08;
const TRI: u8 = 0x10;
const SAW: u8 = 0x20;
const PULSE: u8 = 0x40;

/// `sid` with all three accumulators zeroed by a one-cycle test pulse; they power on at $555555.
fn zeroed(mut sid: Sid) -> Sid {
    for voice in [0, 7, 14] {
        sid.write(voice + CONTROL, TEST);
    }
    sid.clock(1);
    for voice in [0, 7, 14] {
        sid.write(voice + CONTROL, 0);
    }
    sid
}

/// Every 1-bit next to a 0 drops; bits further away don't feel it.
const ADJACENT: Pulldown = Pulldown {
    above: NEXT,
    below: NEXT,
    threshold: 1.0,
    slope: 0.0,
};

/// A pull of 1 from the next bit only.
const NEXT: [f64; 11] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

fn saw_f0f(control: u8) -> u16 {
    let params = Params {
        combined: Combined {
            pulse_saw: Param {
                value: ADJACENT,
                ..MOS8580.combined.pulse_saw
            },
            ..MOS8580.combined
        },
        ..MOS8580
    };
    let mut sid = zeroed(Sid::with_params(Model::Mos8580, &params));
    // PW 0 keeps the pulse high, so pulse+saw ANDs to the saw.
    sid.write(V3 + FREQ_HI, 0x10);
    sid.write(V3 + CONTROL, control);
    sid.clock(0xF0F);
    sid.waveform(2)
}

#[test]
fn a_zero_bit_pulls_its_neighbours_low_in_a_combination() {
    assert_eq!(saw_f0f(PULSE | SAW), 0xE07);
}

#[test]
fn a_single_waveform_is_not_pulled_down() {
    assert_eq!(saw_f0f(SAW), 0xF0F);
}

/// The 6581's saw+triangle keeps bit 4 alone of a run of ones from bit 3 to bit 7: the zeros
/// above a bit pull harder than those below. Here a 0-bit `d` above weighs `½^(d−1)` and one
/// below `¼·½^(d−1)`, so the pulls on bits 3–7 are 0.555, 0.453, 0.578, 0.99 and over 1.
#[test]
fn zeros_above_a_bit_can_pull_harder_than_zeros_below() {
    let halving = |strength: f64| core::array::from_fn(|d| strength / f64::from(1 << d));
    let pulldown = Pulldown {
        above: halving(1.0),
        below: halving(0.25),
        threshold: 0.5,
        slope: 0.0,
    };
    assert_eq!(pulldown.apply(0x0F8), 0x010);
}

/// A 1-bit's threshold falls with its index: bits 0 and 8, each under a 0-bit, feel the same pull
/// of 1, but bit 8's threshold is 3 − 8·¼ = 1, so only bit 0 (threshold 3) holds.
#[test]
fn a_higher_bit_can_drop_under_the_same_pull_that_a_lower_bit_holds() {
    let mut above = [0.0; 11];
    above[0] = 1.0;
    let pulldown = Pulldown {
        above,
        below: [0.0; 11],
        threshold: 3.0,
        slope: -0.25,
    };
    assert_eq!(pulldown.apply(0x101), 0x001);
}

/// Only a 0-bit three places above pulls: of bits 4–7 under zeros at 8–11, bits 5–7 drop and
/// bit 4, whose bit 7 is set, holds.
#[test]
fn a_farther_zero_can_pull_where_a_nearer_one_does_not() {
    let mut above = [0.0; 11];
    above[2] = 1.0;
    let pulldown = Pulldown {
        above,
        below: [0.0; 11],
        threshold: 0.5,
        slope: 0.0,
    };
    assert_eq!(pulldown.apply(0x0F0), 0x010);
}

#[test]
fn waveform_0_holds_the_last_output_until_it_fades() {
    let params = Params {
        waveform0_fade: Param {
            value: 0x100,
            ..MOS8580.waveform0_fade
        },
        ..MOS8580
    };
    let mut sid = zeroed(Sid::with_params(Model::Mos8580, &params));
    sid.write(V3 + FREQ_HI, 0x10);
    sid.write(V3 + CONTROL, SAW);
    sid.clock(0x123);
    sid.write(V3 + CONTROL, 0);
    assert_eq!(sid.waveform(2), 0x123);
    sid.clock(0xFF);
    assert_eq!(sid.waveform(2), 0x123);
    sid.clock(1);
    assert_eq!(sid.waveform(2), 0);
}

/// Any 0-bit anywhere drops every 1-bit.
const ALL: Pulldown = Pulldown {
    above: [1.0; 11],
    below: [1.0; 11],
    threshold: 1.0,
    slope: 0.0,
};

/// The four interconnecting combinations and their AND after $7FF cycles at FREQ $1000
/// (saw $7FF, triangle $FFE, pulse high).
const COMBINATIONS: [(u8, u16); 4] = [
    (SAW | TRI, 0x7FE),
    (PULSE | TRI, 0xFFE),
    (PULSE | SAW, 0x7FF),
    (PULSE | SAW | TRI, 0x7FE),
];

/// `combination`'s output with `ALL` in the registry slots that `pulled` selects.
fn with_slots(control: u8, pulled: impl Fn(usize) -> bool) -> u16 {
    let slot = |n: usize, base: Param<Pulldown>| Param {
        value: if pulled(n) { ALL } else { base.value },
        ..base
    };
    let c = MOS8580.combined;
    let params = Params {
        combined: Combined {
            saw_tri: slot(0, c.saw_tri),
            pulse_tri: slot(1, c.pulse_tri),
            pulse_saw: slot(2, c.pulse_saw),
            pulse_saw_tri: slot(3, c.pulse_saw_tri),
        },
        ..MOS8580
    };
    let mut sid = zeroed(Sid::with_params(Model::Mos8580, &params));
    sid.write(V3 + FREQ_HI, 0x10);
    sid.write(V3 + CONTROL, control);
    sid.clock(0x7FF);
    sid.waveform(2)
}

#[test]
fn each_combination_uses_its_own_pull_down() {
    for (n, (control, and)) in COMBINATIONS.into_iter().enumerate() {
        assert_eq!(with_slots(control, |slot| slot == n), 0, "{control:#x}");
        assert_eq!(with_slots(control, |slot| slot != n), and, "{control:#x}");
    }
}

/// VICE testprogs r46460 SID/ringmod README: `TriXOR = !Saw & ((!V3 & Ring) ^ bit23)`.
#[test]
fn a_selected_saw_stops_the_triangle_folding() {
    let mut sid = zeroed(Sid::new(Model::Mos8580));
    sid.write(V3 + FREQ_HI, 0x10);
    sid.write(V3 + CONTROL, SAW | TRI);
    sid.clock(0xA55);
    // Saw $A55 AND the unfolded triangle $4AA.
    assert_eq!(sid.waveform(2), 0x000);
}
