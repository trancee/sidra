//! The SID bank: the machine's catch-up hook driving one `sidra_sid::Sid` per chip.

use sidra_machine::Sid as _;
use sidra_player::SidBank;
use sidra_sid::Model;

const FREQ_HI: u8 = 0x01;
const CONTROL: u8 = 0x04;
const SAW: u8 = 0x20;

/// Voice 1 on `chip` stepping its saw by one 12-bit level per cycle from the power-on $555.
fn saw_ramp(bank: &mut SidBank, chip: u8) {
    bank.write(chip, FREQ_HI, 0x10);
    bank.write(chip, CONTROL, SAW);
}

#[test]
fn catch_up_clocks_every_chip_to_the_given_cycle_and_accesses_reach_their_chip() {
    let mut bank = SidBank::new(&[Model::Mos6581, Model::Mos8580]);
    bank.catch_up(3);
    saw_ramp(&mut bank, 1);
    bank.catch_up(8);
    assert_eq!(bank.chip(1).waveform(0), 0x555 + 5);
    assert_eq!(bank.chip(0).waveform(0), 0);
    bank.catch_up(10);
    assert_eq!(bank.chip(1).waveform(0), 0x555 + 7);
    // Long gaps between accesses: 0x2_0000 more cycles wrap the 24-bit accumulator twice.
    bank.catch_up(10 + 0x2_0000);
    assert_eq!(bank.chip(1).waveform(0), 0x555 + 7);
    bank.catch_up(11 + 0x2_0000);
    assert_eq!(bank.chip(1).waveform(0), 0x555 + 8);
}

/// VICE testprogs `SID/writedelay` README: the 8580 has no write delay; OSC3 is sampled at
/// φ2-low, before the cycle's waveform update.
#[test]
fn an_osc3_read_sees_every_cycle_before_its_own_and_writes_take_effect_at_once() {
    const V3: u8 = 14;
    const OSC3: u8 = 0x1B;
    let mut bank = SidBank::new(&[Model::Mos8580]);
    bank.catch_up(2);
    bank.write(0, V3, 0xFF);
    bank.write(0, V3 + FREQ_HI, 0xFF);
    bank.write(0, V3 + CONTROL, SAW);
    bank.catch_up(7);
    // Five cycles of $FFFF from the power-on $555555: the accumulator is $5A5550, so OSC3
    // (bits 23–16) reads $5A.
    assert_eq!(bank.read(0, OSC3), 0x5A);
}

#[test]
fn a_bank_renders_resampled_stereo_frames_from_when_its_audio_starts() {
    let mut bank = SidBank::new(&[Model::Mos6581]);
    let mut out = vec![0.0; 2 * 10_000];
    bank.catch_up(50_000);
    assert_eq!(bank.take_frames(&mut out), 0);
    bank.start_audio(985_248, 48_000);
    bank.catch_up(50_000 + 98_525);
    // ⌊98 525 · 48 000 / 985 248⌋ frames, taken oldest first in parts.
    assert_eq!(bank.take_frames(&mut out[..2 * 4000]), 4000);
    assert_eq!(bank.take_frames(&mut out), 800);
    assert_eq!(bank.take_frames(&mut out), 0);
}

/// Spec §3.10: the board is powered with the chip, so a chip whose output has been steady
/// since before the audio starts renders silence, not the step of uncharged capacitors.
#[test]
fn audio_started_on_a_steady_chip_opens_silent() {
    let mut bank = SidBank::new(&[Model::Mos6581]);
    let mut out = vec![0.0; 2 * 4800];
    bank.catch_up(2_000_000);
    bank.start_audio(985_248, 48_000);
    bank.catch_up(2_000_000 + 98_525);
    let frames = bank.take_frames(&mut out);
    let loudest = out[..2 * frames].iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(loudest < 1e-4, "loudest sample {loudest}");
}
