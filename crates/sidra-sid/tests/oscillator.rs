//! The oscillators and basic waveforms (spec §3.9), seen through OSC3 and `waveform`.

use sidra_sid::{Model, Sid};

const V1: u8 = 0;
const V2: u8 = 7;
const V3: u8 = 14;
const FREQ_LO: u8 = 0;
const FREQ_HI: u8 = 1;
const PW_LO: u8 = 2;
const PW_HI: u8 = 3;
const CONTROL: u8 = 4;
const OSC3: u8 = 0x1B;

const SYNC: u8 = 0x02;
const RING: u8 = 0x04;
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

fn voice3(sid: &mut Sid, freq: u16, control: u8) {
    sid.write(V3 + FREQ_LO, freq as u8);
    sid.write(V3 + FREQ_HI, (freq >> 8) as u8);
    sid.write(V3 + CONTROL, control);
}

#[test]
fn the_accumulator_powers_on_at_555555() {
    // VICE testprogs r46460 SID/oscinit: OSC3 reads $55 as saw and $AA as triangle.
    for model in [Model::Mos6581, Model::Mos8580] {
        let mut sid = Sid::new(model);
        sid.write(V3 + CONTROL, SAW);
        assert_eq!(sid.read(OSC3), 0x55, "{model:?}");
        sid.write(V3 + CONTROL, TRI);
        assert_eq!(sid.read(OSC3), 0xAA, "{model:?}");
    }
}

#[test]
fn the_sawtooth_is_the_accumulators_top_twelve_bits() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let mut sid = zeroed(Sid::new(model));
        // $1000 per cycle: the top 12 bits count cycles.
        voice3(&mut sid, 0x1000, SAW);
        sid.clock(0x123);
        assert_eq!(sid.waveform(2), 0x123, "{model:?}");
        assert_eq!(sid.read(OSC3), 0x12, "{model:?}");
        // A lone saw keeps its MSB on both models.
        sid.clock(0x800);
        assert_eq!(sid.waveform(2), 0x923, "{model:?}");
    }
}

#[test]
fn the_test_bit_resets_and_holds_the_accumulator() {
    let mut sid = zeroed(Sid::new(Model::Mos6581));
    voice3(&mut sid, 0x1000, SAW);
    sid.clock(0x80);
    sid.write(V3 + CONTROL, SAW | TEST);
    sid.clock(0x40);
    assert_eq!(sid.waveform(2), 0);
    sid.write(V3 + CONTROL, SAW);
    sid.clock(0x10);
    assert_eq!(sid.waveform(2), 0x010);
}

#[test]
fn hard_sync_resets_on_the_source_msbs_rising_edge_only() {
    let mut sid = zeroed(Sid::new(Model::Mos8580));
    // Voice 2 syncs voice 3; its MSB rises at cycle $100 and $300 and falls at $200.
    sid.write(V2 + FREQ_HI, 0x80);
    voice3(&mut sid, 0x1000, SAW | SYNC);
    sid.clock(0x100);
    assert_eq!(sid.waveform(2), 0);
    sid.clock(0x110);
    assert_eq!(sid.waveform(2), 0x210 - 0x100);
}

#[test]
fn the_triangle_rises_then_folds_on_the_msb() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let mut sid = zeroed(Sid::new(model));
        voice3(&mut sid, 0x1000, TRI);
        sid.clock(0x123);
        assert_eq!(sid.waveform(2), 0x246, "{model:?}");
        sid.clock(0x800);
        assert_eq!(sid.waveform(2), 0xDB8, "{model:?}");
        sid.clock(0x400);
        assert_eq!(sid.waveform(2), 0x5B8, "{model:?}");
    }
}

/// VICE testprogs r46460 SID/ringmod README: `TriXOR = !Saw & ((!V3 & Ring) ^ bit23)`.
#[test]
fn ring_modulation_inverts_the_triangle_while_the_source_msb_is_clear() {
    let mut sid = zeroed(Sid::new(Model::Mos8580));
    // Voice 2's MSB is set from cycle $100 to $1FF; voice 3's stays clear.
    sid.write(V2 + FREQ_HI, 0x80);
    voice3(&mut sid, 0x1000, TRI | RING);
    sid.clock(0x0FF);
    assert_eq!(sid.waveform(2), 0xE00);
    sid.write(V3 + CONTROL, TRI);
    assert_eq!(sid.waveform(2), 0x1FE);
    sid.write(V3 + CONTROL, TRI | RING);
    sid.clock(0x024);
    assert_eq!(sid.waveform(2), 0x246);
}

#[test]
fn voice_1_is_synced_and_ring_modulated_by_voice_3() {
    let mut sid = zeroed(Sid::new(Model::Mos8580));
    // Voice 3's MSB rises at cycle $100, so it doesn't invert; voice 2's stays clear.
    sid.write(V3 + FREQ_HI, 0x80);
    sid.write(V1 + FREQ_HI, 0x10);
    sid.write(V1 + CONTROL, TRI | RING | SYNC);
    sid.clock(0x123);
    assert_eq!(sid.waveform(0), 0x046);
}

#[test]
fn frequency_and_pulse_width_bytes_are_written_independently() {
    let mut sid = zeroed(Sid::new(Model::Mos8580));
    for (reg, value) in [
        (FREQ_LO, 0xFF),
        (FREQ_HI, 0xFF),
        (FREQ_LO, 0x34),
        (FREQ_HI, 0x12),
    ] {
        sid.write(V3 + reg, value);
    }
    for (reg, value) in [(PW_HI, 0xFF), (PW_LO, 0x10), (PW_HI, 0x00)] {
        sid.write(V3 + reg, value);
    }
    sid.write(V3 + CONTROL, SAW | PULSE);
    sid.clock(0x0E);
    assert_eq!(sid.waveform(2), 0x000);
    sid.clock(0x100 - 0x0E);
    assert_eq!(sid.waveform(2), 0x123);
}

#[test]
fn a_voice_with_no_waveform_selected_outputs_zero() {
    let mut sid = zeroed(Sid::new(Model::Mos8580));
    voice3(&mut sid, 0x1000, 0);
    sid.clock(0x123);
    assert_eq!(sid.waveform(2), 0);
}

#[test]
fn the_pulse_lags_the_comparator_by_one_cycle() {
    let mut sid = zeroed(Sid::new(Model::Mos6581));
    sid.write(V3 + PW_LO, 0x10);
    sid.write(V3 + PW_HI, 0xF0);
    voice3(&mut sid, 0x1000, PULSE);
    // The accumulator's top 12 bits reach PW $010 after $10 cycles.
    sid.clock(0x10);
    assert_eq!(sid.waveform(2), 0x000);
    sid.clock(1);
    assert_eq!(sid.waveform(2), 0xFFF);
}

#[test]
fn the_test_bit_forces_the_pulse_high() {
    let mut sid = zeroed(Sid::new(Model::Mos8580));
    sid.write(V3 + PW_HI, 0x0F);
    voice3(&mut sid, 0x1000, PULSE | TEST);
    sid.clock(3);
    assert_eq!(sid.waveform(2), 0xFFF);
}

/// Saw+pulse with the pulse low outputs 0, then saw alone shows the MSB.
fn saw_after_low_saw_pulse(model: Model) -> u16 {
    let mut sid = zeroed(Sid::new(model));
    sid.write(V3 + PW_LO, 0xFF);
    sid.write(V3 + PW_HI, 0x0F);
    voice3(&mut sid, 0x1000, SAW | PULSE);
    sid.clock(0x900);
    assert_eq!(sid.waveform(2), 0);
    sid.write(V3 + CONTROL, SAW);
    sid.clock(1);
    sid.waveform(2)
}

#[test]
fn the_6581s_combined_saw_writes_back_and_clears_the_msb() {
    assert_eq!(saw_after_low_saw_pulse(Model::Mos6581), 0x101);
}

#[test]
fn the_8580_latches_the_saw_msb() {
    assert_eq!(saw_after_low_saw_pulse(Model::Mos8580), 0x901);
}
