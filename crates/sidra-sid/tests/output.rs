//! The mixer and `$D418` volume output (spec §3.10), seen through `Sid::output`.

use sidra_sid::{Model, Sid};

const V3: u8 = 14;
const FREQ_HI: u8 = 1;
const CONTROL: u8 = 4;
const SR: u8 = 6;
const RES_FILT: u8 = 0x17;
const MODE_VOL: u8 = 0x18;
const OSC3: u8 = 0x1B;

/// VICE testprogs r46460 SID/zerolevel: voice 3's output at envelope 0 equals its output at
/// full sustain with the waveform frozen at 0x380 (6581R4AR).
#[test]
fn a_silent_6581_voice_sits_at_the_waveform_0x380_level() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(RES_FILT, 0x0B);
    sid.write(MODE_VOL, 0x0F);
    sid.clock(1);
    let silent = sid.output();

    sid.write(V3 + SR, 0xF0);
    sid.write(V3 + CONTROL, 0x21);
    sid.write(V3 + FREQ_HI, 0x01);
    while sid.read(OSC3) != 0x38 {
        sid.clock(1);
    }
    sid.write(V3 + FREQ_HI, 0x00);
    sid.clock(1);

    assert_eq!((sid.waveform(2), sid.envelope(2)), (0x380, 0xFF));
    assert_eq!(sid.output(), silent);
    assert_ne!(silent, 0.0);
}

/// Three silent voices at the 0x380 level (0.219 904 78 of full scale, solved from the die
/// ladder) give a DC level that `$D418` volume writes step through: the classic digi path.
#[test]
fn volume_writes_step_the_dc_level_of_silent_voices() {
    let mut sid = Sid::new(Model::Mos6581);
    let level = |sid: &mut Sid, vol: u8| {
        sid.write(MODE_VOL, vol);
        sid.clock(1);
        sid.output()
    };

    assert_eq!(level(&mut sid, 0x00), 0.0);
    assert!((level(&mut sid, 0x0F) - 0.659_714_3).abs() < 1e-6);
    assert!((level(&mut sid, 0x05) - 0.219_904_8).abs() < 1e-6);
}

/// 3OFF (`$D418` bit 7) disconnects unfiltered voice 3 from the mixer, leaving two silent
/// voices' DC.
#[test]
fn voice_3_off_drops_voice_3_from_the_mix() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(MODE_VOL, 0x8F);
    sid.clock(1);

    assert!(
        (sid.output() - 0.439_809_6).abs() < 1e-6,
        "{}",
        sid.output()
    );
}

/// Voice 3 at full scale (pulse held high by the test bit, envelope $FF) adds 1 to two silent
/// voices' 2 · 0.219 904 78.
#[test]
fn a_full_scale_voice_adds_its_waveform_level_to_the_mix() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(MODE_VOL, 0x0F);
    sid.write(V3 + SR, 0xF0);
    sid.write(V3 + CONTROL, 0x49);
    sid.clock(3000);

    assert_eq!((sid.waveform(2), sid.envelope(2)), (0xFFF, 0xFF));
    assert!((sid.output() - 1.439_809_6).abs() < 1e-6);
}
