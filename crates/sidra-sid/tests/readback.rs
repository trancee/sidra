//! Read-back (spec §3.9): POT, OSC3/ENV3 and the open data bus, seen through the registers.

use sidra_sid::{Model, Sid};

const FREQ_LO: u8 = 0x00;
const POTX: u8 = 0x19;
const POTY: u8 = 0x1A;
const ENV3: u8 = 0x1C;
const UNUSED: u8 = 0x1D;

#[test]
fn write_only_and_unused_registers_read_the_last_value_on_the_bus() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(FREQ_LO, 0xA5);
    assert_eq!(sid.read(FREQ_LO), 0xA5);
    assert_eq!(sid.read(UNUSED), 0xA5);
}

#[test]
fn reading_a_read_only_register_leaves_its_value_on_the_bus() {
    let mut sid = Sid::new(Model::Mos6581);
    sid.write(FREQ_LO, 0xA5);
    assert_eq!(sid.read(ENV3), 0);
    assert_eq!(sid.read(UNUSED), 0);
}

/// Fade times from the VICE testprogs' `SID/bitfade` README (`delayfrq0`, real C64).
#[test]
fn the_bus_value_fades_to_zero_after_the_model_s_documented_time() {
    for (model, fade) in [(Model::Mos6581, 0x1D00), (Model::Mos8580, 0x7A000)] {
        let mut sid = Sid::new(model);
        sid.write(FREQ_LO, 0xA5);
        sid.clock(fade - 1);
        assert_eq!(sid.read(UNUSED), 0xA5, "{model:?}");
        sid.clock(1);
        assert_eq!(sid.read(UNUSED), 0, "{model:?}");
    }
}

#[test]
fn an_unconnected_pot_reads_ff_from_the_end_of_the_first_conversion() {
    let mut sid = Sid::new(Model::Mos8580);
    sid.clock(255);
    assert_eq!((sid.read(POTX), sid.read(POTY)), (0, 0));
    sid.clock(1);
    assert_eq!((sid.read(POTX), sid.read(POTY)), (0xFF, 0xFF));
}

#[test]
fn a_connected_pot_latches_its_value_once_per_512_cycle_conversion() {
    let mut sid = Sid::new(Model::Mos8580);
    sid.set_pot(0, Some(0x40));
    sid.clock(0x40);
    assert_eq!((sid.read(POTX), sid.read(POTY)), (0, 0));
    sid.clock(1);
    assert_eq!((sid.read(POTX), sid.read(POTY)), (0x40, 0));

    sid.clock(300 - 0x41);
    sid.set_pot(0, Some(0x80));
    sid.clock(512 + 0x80 - 300);
    assert_eq!(sid.read(POTX), 0x40);
    sid.clock(1);
    assert_eq!(sid.read(POTX), 0x80);

    sid.set_pot(0, None);
    sid.clock(512);
    assert_eq!(sid.read(POTX), 0xFF);
}
