use sidra_sid::dac::table;
use sidra_sid::registry::{ENV_DAC_6581_DIE, MOS6581, MOS8580};

/// Expected values solved independently by nodal analysis of the die ladder
/// (SID_schematics wiki, 6581 analog schematic: 14.844k / 29.772k + ~216.6 Ω driver, LSB end
/// unterminated).
#[test]
fn the_6581_waveform_dac_drops_at_its_msb_carry() {
    let w = table(&MOS6581.dac.wave.value, 12);

    assert_eq!(w.len(), 4096);
    assert_eq!((w[0], w[0xFFF]), (0.0, 1.0));
    assert!((w[0x7FF] - 0.501_678_023).abs() < 1e-6, "{}", w[0x7FF]);
    assert!((w[0x800] - 0.498_321_977).abs() < 1e-6, "{}", w[0x800]);
}

/// The die ladder (the shipped one is fitted, issue 111): 18.82k / 37.73k + ~295.6 Ω driver,
/// LSB end unterminated.
#[test]
fn the_6581_die_envelope_dac_drops_at_its_msb_carry() {
    let e = table(&ENV_DAC_6581_DIE.value, 8);

    assert_eq!(e.len(), 256);
    assert!((e[0x7F] - 0.501_673_853).abs() < 1e-6, "{}", e[0x7F]);
    assert!((e[0x80] - 0.498_326_147).abs() < 1e-6, "{}", e[0x80]);
}

/// A terminated ladder with 2R slightly under twice R: every step rises, by at least ~0.975 LSB.
#[test]
fn the_8580_dacs_are_monotonic() {
    for (ladder, bits) in [(MOS8580.dac.wave.value, 12), (MOS8580.dac.env.value, 8)] {
        let t = table(&ladder, bits);
        let lsb = 1.0 / f64::from((1u32 << bits) - 1);

        let min_step = t.windows(2).map(|w| w[1] - w[0]).fold(f64::MAX, f64::min);

        assert!(
            (0.97 * lsb..lsb).contains(&min_step),
            "{bits}-bit: {}",
            min_step / lsb
        );
    }
}
