//! Spec §3.3–§3.5: a tune is loaded into a machine booted once, and a subtune change restores
//! the post-boot snapshot. Runs on the stub KERNAL from `common`.

mod common;

use common::{NoSid, SidWrites, stub_kernal, stub_roms, tune};
use sidra_machine::Config;
use sidra_machine::cia::CiaModel;
use sidra_machine::session::{Hardware, Overrides, Session};
use sidra_machine::vic::{Revision, Standard};
use sidra_sidfile::{SidFile, SidModel};

/// A v2 tune whose flags (`+76`) give `model` and `clock` (bits 4–5 and 2–3: 1 PAL/6581,
/// 2 NTSC/8580, 3 both, 0 unknown).
fn flagged(model: u8, clock: u8) -> SidFile {
    let mut bytes = tune(0x1000, 0x1000, 0x1001, 1, &[0x60, 0x60]);
    bytes[0x77] = model << 4 | clock << 2;
    SidFile::parse(&bytes).unwrap()
}

#[test]
fn the_cia_follows_sid_1_and_the_vic_follows_the_video_standard() {
    use CiaModel::{Mos6526, Mos6526A};
    use SidModel::{Mos6581, Mos8580};
    let none = Overrides::default();
    // (model bits, clock bits) -> SID #1, CIA, VIC
    for (model, clock, sid, cia, vic) in [
        (0, 0, Mos6581, Mos6526, Revision::Mos6569),
        (1, 1, Mos6581, Mos6526, Revision::Mos6569),
        (2, 2, Mos8580, Mos6526A, Revision::Mos6567R8),
        (3, 3, Mos6581, Mos6526, Revision::Mos6569),
    ] {
        let hw = Hardware::for_tune(&flagged(model, clock), none);
        assert_eq!(
            (hw.sid_model, hw.cia, hw.vic),
            (sid, cia, vic),
            "{model} {clock}"
        );
        let standard = if clock == 2 {
            Standard::Ntsc
        } else {
            Standard::Pal
        };
        assert_eq!(hw.standard, standard);
    }
}

#[test]
fn overrides_win() {
    let tune = flagged(1, 1);
    let sid = Overrides {
        sid_model: Some(SidModel::Mos8580),
        ..Overrides::default()
    };
    assert_eq!(Hardware::for_tune(&tune, sid).cia, CiaModel::Mos6526A);

    let cia = Overrides {
        sid_model: Some(SidModel::Mos8580),
        cia: Some(CiaModel::Mos6526),
        ..Overrides::default()
    };
    assert_eq!(Hardware::for_tune(&tune, cia).cia, CiaModel::Mos6526);

    let ntsc = Overrides {
        standard: Some(Standard::Ntsc),
        ..Overrides::default()
    };
    let hw = Hardware::for_tune(&tune, ntsc);
    assert_eq!((hw.standard, hw.vic), (Standard::Ntsc, Revision::Mos6567R8));

    let old = Overrides {
        standard: Some(Standard::Ntsc),
        vic: Some(Revision::Mos6567R56A),
        ..Overrides::default()
    };
    assert_eq!(Hardware::for_tune(&tune, old).vic, Revision::Mos6567R56A);
}

/// Three subtunes. Init writes A (the song index) to the SID and to `$F0`; play at +8 counts
/// its calls at `$F1` and writes the count to the SID.
fn three_songs() -> SidFile {
    let code = [
        0x8D, 0x00, 0xD4, 0x85, 0xF0, 0x60, 0xEA, 0xEA, 0xE6, 0xF1, 0xA5, 0xF1, 0x8D, 0x01, 0xD4,
        0x60,
    ];
    SidFile::parse(&tune(0x1000, 0x1000, 0x1008, 3, &code)).unwrap()
}

fn load(tune: &SidFile, song: u16) -> Session<NoSid, SidWrites> {
    let config = Config {
        any_kernal: true,
        ..Config::default()
    };
    let hardware = Hardware::for_tune(tune, Overrides::default());
    Session::new(
        stub_roms(),
        config,
        hardware,
        NoSid,
        SidWrites::default(),
        tune,
        song,
    )
    .unwrap()
}

#[test]
fn changing_subtune_is_bit_identical_to_a_fresh_load() {
    let tune = three_songs();
    let frame = 19_656;
    let mut switched = load(&tune, 1);
    switched.machine_mut().run(2 * frame);
    switched.select(3).unwrap();
    switched.machine_mut().run(3 * frame);
    let mut fresh = load(&tune, 3);
    fresh.machine_mut().run(3 * frame);

    let (a, b) = (switched.machine(), fresh.machine());
    assert_eq!(a.cycle(), b.cycle());
    assert_eq!(a.cpu.regs, b.cpu.regs);
    assert!(a.ram() == b.ram(), "RAM differs");
    assert_eq!(a.observer().0, b.observer().0);
    assert_eq!(a.ram()[0xF0], 2, "song 3 was initialised");
}

#[test]
fn the_observer_sees_init_write_the_sid_within_a_frame_of_the_load() {
    // The driver syncs to the raster before init, which takes up to a frame.
    let (tune, frame) = (three_songs(), 19_656);
    for song in [1, 3] {
        let mut session = load(&tune, song);
        let loaded = session.machine().cycle();
        session.machine_mut().run(frame + 1_000);
        let writes = &session.machine().observer().0;
        assert_eq!(writes.len(), 1, "only init has run");
        assert!(
            writes[0] - loaded < frame + 1_000,
            "init wrote at +{}",
            writes[0] - loaded
        );
    }
}

#[test]
fn a_tune_that_cannot_load_says_why() {
    use sidra_machine::psid::DriverError;
    use sidra_machine::session::LoadError;
    use sidra_machine::{BootError, ConfigError, Roms};
    let tune = three_songs();
    let hardware = Hardware::for_tune(&tune, Overrides::default());
    let stub = Config {
        any_kernal: true,
        ..Config::default()
    };
    let session = |roms: Roms, config: Config, song| {
        Session::new(
            roms,
            config,
            hardware,
            NoSid,
            SidWrites::default(),
            &tune,
            song,
        )
        .err()
        .unwrap()
    };

    let bad_sid = Config {
        extra_sids: vec![0xD000],
        ..stub.clone()
    };
    let config = session(stub_roms(), bad_sid, 1);
    assert_eq!(config, LoadError::Config(ConfigError::SidAddress(0xD000)));
    assert_eq!(config.to_string(), "a second SID cannot sit at $D000");

    let mut rev1 = stub_kernal();
    rev1[0x1F80] = 0xAA;
    let rev1 = Roms::new(&[0; 0x2000], &rev1, &[0; 0x1000]).unwrap();
    let boot = session(rev1, Config::default(), 1);
    assert!(matches!(boot, LoadError::Boot(BootError::Kernal(_))));
    assert!(boot.to_string().contains("rev 3"));

    let driver = session(stub_roms(), stub, 4);
    assert_eq!(driver, LoadError::Driver(DriverError::NoSuchSong(4)));
    assert_eq!(driver.to_string(), "the tune has no song 4");

    let duplicate = ConfigError::DuplicateSid(0xD420);
    assert_eq!(duplicate.to_string(), "two SIDs at $D420");

    let mut playing = load(&tune, 2);
    playing.machine_mut().run(40_000);
    assert_eq!(playing.select(0), Err(DriverError::NoSuchSong(0)));
    assert_eq!(playing.machine().ram()[0xF0], 1, "song 2 still loaded");
}

fn file(path: &str) -> Vec<u8> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../files")
        .join(path);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
#[ignore = "needs files/ROM and the tune corpus"]
fn on_the_real_kernal_a_subtune_change_matches_a_fresh_load_and_supremacy_runs_as_pal() {
    use sidra_machine::Roms;
    use sidra_sidfile::VideoStandard;
    let roms = || {
        Roms::new(
            &file("ROM/basic.901226-01.bin"),
            &file("ROM/kernal.901227-03.bin"),
            &file("ROM/characters.901225-01.bin"),
        )
        .unwrap()
    };
    let tune = SidFile::parse(&file("Supremacy.sid")).unwrap();
    assert_eq!(tune.video_standard, VideoStandard::Unknown);
    assert!(tune.songs >= 2);
    let hardware = Hardware::for_tune(&tune, Overrides::default());
    assert_eq!(
        (hardware.standard, hardware.vic),
        (Standard::Pal, Revision::Mos6569)
    );
    let load = |song| {
        Session::new(
            roms(),
            Config::default(),
            hardware,
            NoSid,
            SidWrites::default(),
            &tune,
            song,
        )
        .unwrap()
    };

    let mut switched = load(1);
    switched.machine_mut().run(50 * 19_656);
    switched.select(2).unwrap();
    switched.machine_mut().run(50 * 19_656);
    let mut fresh = load(2);
    fresh.machine_mut().run(50 * 19_656);

    let (a, b) = (switched.machine(), fresh.machine());
    assert_eq!((a.cycle(), a.cpu.regs), (b.cycle(), b.cpu.regs));
    assert!(a.ram() == b.ram(), "RAM differs");
    assert_eq!(a.observer().0, b.observer().0);
    assert!(a.observer().0.len() > 50);
}

#[test]
fn the_mains_frequency_follows_the_video_standard() {
    // Init starts CIA1's TOD clock (counting for 60 Hz mains); play copies its seconds to $F0.
    let code = [
        0xA9, 0x00, 0x8D, 0x08, 0xDC, 0x60, 0xAD, 0x09, 0xDC, 0x85, 0xF0, 0x60,
    ];
    let tune = SidFile::parse(&tune(0x1000, 0x1000, 0x1006, 1, &code)).unwrap();
    // After 3.05 s, 60 Hz mains has counted 3 s and 50 Hz mains 2.5 s.
    for (standard, clock_hz, seconds) in
        [(Standard::Ntsc, 1_022_730, 3), (Standard::Pal, 985_248, 2)]
    {
        let overrides = Overrides {
            standard: Some(standard),
            ..Overrides::default()
        };
        let hardware = Hardware::for_tune(&tune, overrides);
        let config = Config {
            any_kernal: true,
            ..Config::default()
        };
        let mut session = Session::new(
            stub_roms(),
            config,
            hardware,
            NoSid,
            SidWrites::default(),
            &tune,
            1,
        )
        .unwrap();
        session.machine_mut().run(clock_hz * 305 / 100);
        assert_eq!(session.machine().ram()[0xF0], seconds, "{standard:?}");
        assert_eq!(session.psid().page(), 0xCF);
    }
}
