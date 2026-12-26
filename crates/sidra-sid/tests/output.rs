//! The mixer and `$D418` volume output (spec §3.10), seen through `Sid::output`.

use sidra_sid::registry::{Filter, Params};
use sidra_sid::{Model, Sid};

const V3: u8 = 14;
const FREQ_HI: u8 = 1;
const CONTROL: u8 = 4;
const SR: u8 = 6;
const RES_FILT: u8 = 0x17;
const MODE_VOL: u8 = 0x18;

/// φ2 cycles for the filter to settle (~50 ms).
const SETTLE: u32 = 50_000;

/// After VICE testprogs r46460 SID/zerolevel: voice 3's output at envelope 0 equals its output
/// at full sustain with the waveform frozen at the zero code. That testprog reads 0x380 on a
/// 6581R4AR; the registry carries the oracle's fitted code (issue 87). The filtered voices
/// settle first. The envelope DAC is tight here: its fitted leak (issue 111) passes a sliver of
/// the waveform at envelope 0, which the leak tests below cover.
#[test]
fn a_silent_6581_voice_sits_at_the_waveform_zero_level() {
    let params = leaking(Model::Mos6581, 0.0);
    let zero = params.voice_dc.value;
    let mut sid = Sid::with_params(Model::Mos6581, &params);
    sid.write(RES_FILT, 0x0B);
    sid.write(MODE_VOL, 0x0F);
    sid.clock(SETTLE);
    let silent = sid.output();

    sid.write(V3 + SR, 0xF0);
    sid.write(V3 + CONTROL, 0x21);
    sid.write(V3 + FREQ_HI, 0x01);
    while sid.waveform(2) != zero {
        sid.clock(1);
    }
    sid.write(V3 + FREQ_HI, 0x00);
    sid.clock(SETTLE);

    assert_eq!((sid.waveform(2), sid.envelope(2)), (zero, 0xFF));
    assert!(
        (sid.output() - silent).abs() < 1e-6,
        "{} {silent}",
        sid.output()
    );
}

/// The volume amp's output, in volts: at volume 0 no input reaches it, so it sits at its own
/// self-biased centre, apart from the mixer amp's. Three silent voices sit off that centre (above it, as fitted), so volume
/// writes step the DC level away from it: the classic digi path.
#[test]
fn volume_writes_step_the_dc_level_of_silent_voices() {
    let mut sid = Sid::new(Model::Mos6581);
    let Filter::Die(die) = Params::of(Model::Mos6581).filter else {
        panic!("the 6581 has the die filter");
    };
    let centre = die.vol_amp.value.centre;
    let level = |sid: &mut Sid, vol: u8| {
        sid.write(MODE_VOL, vol);
        sid.clock(20);
        sid.output()
    };

    let (v0, v5, v15) = (level(&mut sid, 0), level(&mut sid, 5), level(&mut sid, 15));

    assert!((f64::from(v0) - centre).abs() < 1e-3, "{v0}");
    let (step5, step15) = (v5 - v0, v15 - v5);
    assert!(
        step5.abs() > 0.05 && step15.abs() > 0.05 && step5.signum() == step15.signum(),
        "{v0} {v5} {v15}"
    );
}

/// The volume DAC is linear in the 4-bit code (datasheet): the 7→8 carry, where every bit
/// flips, steps the silent-voice DC by as much as its neighbours.
#[test]
fn every_volume_step_moves_the_silent_voice_dc_alike() {
    let mut sid = Sid::new(Model::Mos6581);
    let levels: Vec<f64> = (0..16)
        .map(|vol| {
            sid.write(MODE_VOL, vol);
            sid.clock(20);
            f64::from(sid.output())
        })
        .collect();
    let steps: Vec<f64> = levels.windows(2).map(|w| w[1] - w[0]).collect();

    assert!(
        steps.iter().all(|s| s.signum() == steps[0].signum()),
        "{steps:?}"
    );
    let neighbours = (steps[6] + steps[8]) / 2.0;
    assert!((steps[7] / neighbours - 1.0).abs() < 0.05, "{steps:?}");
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

/// EXT IN carries only its DC bias on the board (spec §3.10): routing it through the filter, at
/// full resonance in every mode, adds no signal once the filter settles from that step.
#[test]
fn a_filtered_ext_in_adds_no_signal() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let mut sid = Sid::new(model);
        sid.write(RES_FILT, 0xF8);
        sid.write(MODE_VOL, 0x7F);
        sid.clock(4 * SETTLE);

        assert!(spread(&mut sid, 10_000) < 1e-6, "{model:?}");
    }
}

/// The 6581's mixer amp follows a curve per connected input: the oracle's mixer steps by
/// −2007 when its last input leaves it but by −32626 when all four do (issue 93's
/// step probe), more than one curve can give. Moving only the empty mixer's curve moves an
/// empty mixer's DC and leaves a mixer carrying one silent input where it was.
#[test]
fn an_empty_6581_mixer_settles_on_its_own_curve() {
    let settled = |params: &Params, filt: u8| {
        let mut sid = Sid::with_params(Model::Mos6581, params);
        sid.write(RES_FILT, filt);
        sid.write(MODE_VOL, 0x0F);
        sid.clock(SETTLE);
        sid.output()
    };
    let registry = *Params::of(Model::Mos6581);
    let mut moved = registry;
    let Filter::Die(die) = &mut moved.filter else {
        panic!("the 6581 has the die filter");
    };
    die.mixer.value[0].centre += 1.0;

    let (empty, one) = (0x0F, 0x07);
    let empty_shift = settled(&moved, empty) - settled(&registry, empty);
    let one_shift = settled(&moved, one) - settled(&registry, one);

    assert!(empty_shift.abs() > 0.1, "{empty_shift}");
    assert_eq!(one_shift, 0.0);
}

/// Voice 1 plays a saw (gated when `gate`) at full sustain, and drives voice 2's sync and
/// ring modulation; voice 2 plays a ring-modulated, synced triangle.
fn voice_1_driving_voice_2(model: Model, params: &Params, gate: bool) -> Sid {
    let mut sid = Sid::with_params(model, params);
    sid.write(MODE_VOL, 0x0F);
    sid.write(SR, 0xF0);
    sid.write(FREQ_HI, 0x13);
    sid.write(CONTROL, 0x20 | u8::from(gate));
    sid.write(7 + SR, 0xF0);
    sid.write(7 + FREQ_HI, 0x31);
    sid.write(7 + CONTROL, 0x17);
    sid
}

/// `model`'s registry parameters with the envelope DAC leaking `leak` of the waveform.
fn leaking(model: Model, leak: f64) -> Params {
    let mut params = *Params::of(model);
    params.dac.env_leak.value = leak;
    params
}

/// Issue 111: the 6581's envelope DAC passes a fraction of the waveform at envelope 0 (the
/// oracle's never-gated saw sits 42.7 dB under the one at envelope $FF). A never-gated saw on
/// unfiltered voice 3 is heard at the leak's fraction of the full-sustain saw; the 8580's
/// mixer keeps the comparison linear.
#[test]
fn an_envelope_dac_leak_is_heard_at_envelope_0() {
    let saw = |params: &Params, gate: u8| {
        let mut sid = Sid::with_params(Model::Mos8580, params);
        sid.write(MODE_VOL, 0x0F);
        sid.write(V3 + SR, 0xF0);
        sid.write(V3 + FREQ_HI, 0x10);
        sid.write(V3 + CONTROL, 0x20 | gate);
        sid.clock(SETTLE);
        spread(&mut sid, 4096)
    };

    let full = saw(&leaking(Model::Mos8580, 0.0), 1);
    let leaked = saw(&leaking(Model::Mos8580, 0.25), 0);
    let tight = saw(&leaking(Model::Mos8580, 0.0), 0);

    assert!((leaked / full - 0.25).abs() < 0.01, "{leaked} {full}");
    assert!(tight < 1e-6, "{tight}");
}

/// A muted voice is heard as if never gated through a tight envelope DAC: sidplayfp's `-u`
/// silences the leak a never-gated 6581 voice has (issue 111; its never-gated saw at
/// −64.5 dB falls to −101.6 dB muted). Its oscillator still syncs and ring-modulates its
/// neighbour. The leak also lifts voice 2's attack and the never-gated voice 3, so 3OFF
/// cuts voice 3 and the comparison starts once voice 2 sits at full sustain.
#[test]
fn a_muted_voice_sounds_like_one_never_gated_but_still_modulates() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let mut muted = voice_1_driving_voice_2(model, &leaking(model, 0.25), true);
        muted.set_muted(0, true);
        let mut silent = voice_1_driving_voice_2(model, &leaking(model, 0.0), false);
        for sid in [&mut muted, &mut silent] {
            sid.write(MODE_VOL, 0x8F);
            sid.clock(SETTLE);
            assert_eq!(sid.envelope(1), 0xFF, "{model:?}");
        }
        for cycle in 0..20_000 {
            muted.clock(1);
            silent.clock(1);
            assert!(
                (muted.output() - silent.output()).abs() < 1e-6,
                "{model:?} at {cycle}: {} {}",
                muted.output(),
                silent.output()
            );
        }

        muted.set_muted(0, false);
        muted.clock(1);
        silent.clock(1);
        assert_ne!(muted.output(), silent.output(), "{model:?} unmuted");
    }
}

/// Seconds for the low-pass at mid cutoff to cover half of a step on voice 1 (a pulse whose
/// TEST bit holds it high), with the chip clocked at `clock` Hz.
fn half_step_seconds(model: Model, clock: u32) -> f64 {
    let mut sid = Sid::new(model);
    sid.set_clock(clock);
    sid.write(SR, 0xF0);
    sid.write(CONTROL, 0x01);
    sid.write(0x16, 0x40);
    sid.write(RES_FILT, 0x01);
    sid.write(MODE_VOL, 0x1F);
    sid.clock(SETTLE);
    let low = sid.output();
    sid.write(CONTROL, 0x49);
    let mut trace = Vec::new();
    for _ in 0..SETTLE {
        sid.clock(1);
        trace.push(sid.output());
    }
    let high = *trace.last().unwrap();
    let target = (high - low).abs() / 2.0;
    let after = trace
        .iter()
        .position(|&v| (v - low).abs() >= target)
        .unwrap();
    // Between the samples either side of the half-way level: a cycle is ~1.6 % of the time.
    let (before, at) = (
        f64::from((trace[after - 1] - low).abs()),
        f64::from((trace[after] - low).abs()),
    );
    let half = after as f64 - (at - f64::from(target)) / (at - before);
    half / f64::from(clock)
}

/// The filter's cutoffs are set in hertz: an NTSC chip, clocked faster, filters like a PAL one.
#[test]
fn an_ntsc_chip_filters_like_a_pal_one() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let pal = half_step_seconds(model, 985_248);
        let ntsc = half_step_seconds(model, 1_022_727);

        assert!(
            (ntsc / pal - 1.0).abs() < 0.01,
            "{model:?} PAL {pal} s, NTSC {ntsc} s"
        );
    }
}
