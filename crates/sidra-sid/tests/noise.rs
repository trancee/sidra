//! The noise LFSR (spec §3.9), seen through `waveform`.

use sidra_sid::registry::{MOS8580, Param, Params};
use sidra_sid::{Model, Sid};

const V3: u8 = 14;
const FREQ_HI: u8 = 1;
const PW_HI: u8 = 3;
const CONTROL: u8 = 4;

const TEST: u8 = 0x08;
const PULSE: u8 = 0x40;
const NOISE: u8 = 0x80;

#[test]
fn the_noise_powers_on_reading_fe() {
    // VICE testprogs r46460 SID/oscinit noise_init_value.asm: OSC3 reads $FE.
    for model in [Model::Mos6581, Model::Mos8580] {
        let mut sid = Sid::new(model);
        sid.write(V3 + CONTROL, NOISE);
        assert_eq!(sid.read(0x1B), 0xFE, "{model:?}");
    }
}

/// FREQ $8000 from the power-on $555555: accumulator bit 19 rises at cycle 6 and every 32
/// cycles after.
fn noise_voice3(model: Model) -> Sid {
    let mut sid = Sid::new(model);
    sid.write(V3 + FREQ_HI, 0x80);
    sid.write(V3 + CONTROL, NOISE);
    sid
}

#[test]
fn the_shift_shows_two_cycles_after_bit_19_rises() {
    let mut sid = noise_voice3(Model::Mos6581);
    // The first shift (cycle 8) moves the power-on 0 from bit 0 to bit 1, which no output
    // reads; the second moves it to bit 2.
    sid.clock(39);
    assert_eq!(sid.waveform(2), 0xFE0);
    sid.clock(1);
    // Taps 17 and 22, still ones, feed a 0 into bit 0.
    assert_eq!(sid.waveform(2), 0xFC0);
}

#[test]
fn the_feedback_taps_bits_17_and_22() {
    // Shift k shows at cycle 8 + 32(k-1); the power-on $7FFFFE is all ones shifted once.
    let mut sid = noise_voice3(Model::Mos8580);
    // 17 shifts: zeros in bits 0-17 ($7C0000); only outputs from bits 18 and 20 stay high.
    sid.clock(520);
    assert_eq!(sid.waveform(2), 0xC00);
    // Bit 17 is now 0, so 0 XOR bit 22 (1) feeds a 1 ($780001).
    sid.clock(32);
    assert_eq!(sid.waveform(2), 0x810);
    // 23 shifts: bit 22 is now 0 too, so 0 XOR 0 feeds a 0 ($00003E).
    sid.clock(32 * 5);
    assert_eq!(sid.waveform(2), 0x060);
}

#[test]
fn the_test_bit_holds_phase_1_feeding_not_bit_17_and_release_shifts() {
    let mut sid = noise_voice3(Model::Mos6581);
    sid.clock(712); // 23 shifts: $00003E, bits 17 and 22 are 0.
    sid.write(V3 + CONTROL, NOISE | TEST);
    sid.clock(10);
    assert_eq!(sid.waveform(2), 0x060);
    sid.write(V3 + CONTROL, NOISE);
    sid.clock(1);
    // Feedback ¬bit17 = 1: $00007D.
    assert_eq!(sid.waveform(2), 0x070);
}

#[test]
fn a_low_combined_output_writes_zeros_back_and_locks_the_noise() {
    let mut sid = noise_voice3(Model::Mos8580);
    // PW $F00 keeps the pulse low, so noise+pulse outputs 0 and pulls every read cell low.
    sid.write(V3 + PW_HI, 0x0F);
    sid.write(V3 + CONTROL, NOISE | PULSE);
    sid.clock(32 * 40);
    sid.write(V3 + CONTROL, NOISE);
    for _ in 0..10 {
        sid.clock(32);
        assert_eq!(sid.waveform(2), 0);
    }
}

/// Locks the noise at zero, as in the writeback test.
fn locked(params: &Params) -> Sid {
    let mut sid = Sid::with_params(Model::Mos8580, params);
    sid.write(V3 + FREQ_HI, 0x80);
    sid.write(V3 + PW_HI, 0x0F);
    sid.write(V3 + CONTROL, NOISE | PULSE);
    sid.clock(32 * 40);
    sid
}

fn noise_after_test_held(cycles: u32) -> u16 {
    let params = Params {
        noise_settle: Param {
            value: 0x100,
            ..MOS8580.noise_settle
        },
        ..MOS8580
    };
    let mut sid = locked(&params);
    sid.write(V3 + CONTROL, NOISE | TEST);
    sid.clock(cycles);
    sid.write(V3 + CONTROL, NOISE);
    sid.clock(1);
    sid.waveform(2)
}

#[test]
fn holding_test_long_enough_lets_the_cells_settle_high_and_release_shifts_them() {
    // The cells settle at the end of cycle $100; the latch shifts them a cycle later (VICE
    // testprogs r46460 SID/resid-test noisetest).
    assert_eq!(noise_after_test_held(0x100), 0x010);
    // All ones shifted once (VICE testprogs r46460 SID/waveforms, waveform $80 reference).
    assert_eq!(noise_after_test_held(0x101), 0xFE0);
}

/// One shift (phase 1 at cycle 7) with `control`, then noise alone through the second
/// shift (phase 2 at cycle 40). PW $F00 keeps the pulse low.
fn noise_after_one_shift_with(control: u8) -> u16 {
    let mut sid = noise_voice3(Model::Mos8580);
    sid.write(V3 + PW_HI, 0x0F);
    sid.write(V3 + CONTROL, control);
    sid.clock(20);
    sid.write(V3 + CONTROL, NOISE);
    sid.clock(30);
    sid.waveform(2)
}

#[test]
fn writeback_pulls_exactly_the_cells_the_selector_reads() {
    // All ones with taps 0, 2, 5, 9, 11, 14, 18, 20 pulled low, then two shifts:
    // zeros at 22, 20, 16, 13, 11, 7, 4, 2, 1, 0.
    assert_eq!(noise_after_one_shift_with(NOISE | PULSE), 0x6C0);
}

#[test]
fn without_noise_selected_nothing_is_written_back() {
    // Two plain shifts from the power-on $7FFFFE: zeros at bits 2 to 0.
    assert_eq!(noise_after_one_shift_with(PULSE), 0xFC0);
}
