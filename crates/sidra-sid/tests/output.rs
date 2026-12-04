//! The mixer and `$D418` volume output (spec §3.10), seen through `Sid::output`.

use sidra_sid::registry::{Filter, Params};
use sidra_sid::{Model, Sid};

const V3: u8 = 14;
const FREQ_HI: u8 = 1;
const CONTROL: u8 = 4;
const SR: u8 = 6;
const RES_FILT: u8 = 0x17;
const MODE_VOL: u8 = 0x18;
const OSC3: u8 = 0x1B;

/// φ2 cycles for the filter to settle (~50 ms).
const SETTLE: u32 = 50_000;

/// VICE testprogs r46460 SID/zerolevel: voice 3's output at envelope 0 equals its output at
/// full sustain with the waveform frozen at 0x380 (6581R4AR). The filtered voices settle first.
#[test]
fn a_silent_6581_voice_sits_at_the_waveform_0x380_level() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(RES_FILT, 0x0B);
    sid.write(MODE_VOL, 0x0F);
    sid.clock(SETTLE);
    let silent = sid.output();

    sid.write(V3 + SR, 0xF0);
    sid.write(V3 + CONTROL, 0x21);
    sid.write(V3 + FREQ_HI, 0x01);
    while sid.read(OSC3) != 0x38 {
        sid.clock(1);
    }
    sid.write(V3 + FREQ_HI, 0x00);
    sid.clock(SETTLE);

    assert_eq!((sid.waveform(2), sid.envelope(2)), (0x380, 0xFF));
    assert!(
        (sid.output() - silent).abs() < 1e-6,
        "{} {silent}",
        sid.output()
    );
}

/// The volume amp's output, in volts: at volume 0 no input reaches it, so it sits at the amp's
/// self-biased centre. Three silent voices sit below that centre, so volume writes step the DC
/// level: the classic digi path.
#[test]
fn volume_writes_step_the_dc_level_of_silent_voices() {
    let mut sid = Sid::new(Model::Mos6581);
    let Filter::Die(die) = Params::of(Model::Mos6581).filter else {
        panic!("the 6581 has the die filter");
    };
    let centre = die.amp.value.centre;
    let level = |sid: &mut Sid, vol: u8| {
        sid.write(MODE_VOL, vol);
        sid.clock(20);
        sid.output()
    };

    let (v0, v5, v15) = (level(&mut sid, 0), level(&mut sid, 5), level(&mut sid, 15));

    assert!((f64::from(v0) - centre).abs() < 1e-3, "{v0}");
    assert!(v0 > v5 + 0.05 && v5 > v15 + 0.05, "{v0} {v5} {v15}");
}

/// Noise on voice 3: maximum frequency, full sustain.
fn noise_on_voice_3(sid: &mut Sid) {
    sid.write(V3 + SR, 0xF0);
    sid.write(V3 + FREQ_HI, 0xFF);
    sid.write(V3 + CONTROL, 0x81);
}

/// The output's spread (max − min) over `cycles` cycles.
fn spread(sid: &mut Sid, cycles: u32) -> f32 {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for _ in 0..cycles {
        sid.clock(1);
        (lo, hi) = (lo.min(sid.output()), hi.max(sid.output()));
    }
    hi - lo
}

/// 3OFF (`$D418` bit 7) cuts unfiltered voice 3's direct path, but a filtered voice 3 is
/// still heard through the filter.
#[test]
fn voice_3_off_mutes_only_an_unfiltered_voice_3() {
    let mut sid = Sid::new(Model::Mos6581);
    noise_on_voice_3(&mut sid);
    sid.write(MODE_VOL, 0x8F);
    sid.clock(SETTLE);
    let off = spread(&mut sid, 4096);
    sid.write(MODE_VOL, 0x0F);
    let on = spread(&mut sid, 4096);
    sid.write(RES_FILT, 0x04);
    sid.write(MODE_VOL, 0x9F);
    let filtered = spread(&mut sid, 4096);

    assert!(off < 1e-4, "{off}");
    assert!(on > 0.5, "{on}");
    assert!(filtered > 0.05, "{filtered}");
}

/// Two inverting stages (mixer, volume) make the path non-inverting: voice 3 at full scale
/// (pulse held high by the test bit, envelope $FF) raises the output above silence.
#[test]
fn a_full_scale_voice_raises_the_output() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(MODE_VOL, 0x0F);
    sid.clock(1);
    let silent = sid.output();
    sid.write(V3 + SR, 0xF0);
    sid.write(V3 + CONTROL, 0x49);
    sid.clock(3000);

    assert_eq!((sid.waveform(2), sid.envelope(2)), (0xFFF, 0xFF));
    assert!(sid.output() > silent + 0.5, "{} {silent}", sid.output());
}

/// EXT IN is grounded on the board (spec §3.10): routing it through the filter, at full
/// resonance in every mode, adds no signal once the filter settles.
#[test]
fn a_filtered_ext_in_adds_no_signal() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let mut sid = Sid::new(model);
        sid.write(RES_FILT, 0xF8);
        sid.write(MODE_VOL, 0x7F);
        sid.clock(SETTLE);

        assert!(spread(&mut sid, 10_000) < 1e-6, "{model:?}");
    }
}
