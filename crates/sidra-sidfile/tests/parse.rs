//! `SidFile::parse` against synthetic headers, one format rule at a time
//! (`docs/SID_file_format_v5.txt`).

use std::time::Duration;

use sidra_sidfile::{
    Chip, Error, Format, PanLayout, PanMode, Relocation, SidFile, SidModel, Speed, VideoStandard,
    Warning,
};

/// A valid PSID header of `version` loading 16 `RTS` bytes at `$1000`; init `$1000`, play `$1003`.
fn psid(version: u16) -> Vec<u8> {
    let offset: usize = if version == 1 { 0x76 } else { 0x7C };
    let mut b = vec![0; offset];
    b[..4].copy_from_slice(b"PSID");
    let mut put = |at: usize, v: u16| b[at..at + 2].copy_from_slice(&v.to_be_bytes());
    put(0x04, version);
    put(0x06, offset as u16);
    put(0x08, 0x1000);
    put(0x0A, 0x1000);
    put(0x0C, 0x1003);
    put(0x0E, 1);
    put(0x10, 1);
    b.extend([0x60; 16]);
    b
}

#[test]
fn text_fields_decode_windows_1252_and_may_fill_all_32_bytes() {
    let mut b = psid(2);
    b[0x16..0x36].copy_from_slice(&[b'A'; 32]);
    b[0x36..0x3B].copy_from_slice(&[0x80, 0x99, 0xE1, 0x9F, 0xA0]);
    b[0x56..0x59].copy_from_slice(&[0x81, 0x8D, 0xFF]);

    let tune = SidFile::parse(&b).unwrap();

    assert_eq!(tune.name, "A".repeat(32));
    assert_eq!(tune.author, "€™áŸ\u{A0}");
    assert_eq!(tune.released, "\u{81}\u{8D}ÿ");
}

#[test]
fn a_version_1_header_has_no_flags_and_its_payload_starts_at_0x76() {
    let mut b = psid(1);
    b[0x76..0x7C].fill(0xFF);

    let tune = SidFile::parse(&b).unwrap();

    assert_eq!(tune.payload.len(), 16);
    assert_eq!(tune.video_standard, VideoStandard::Unknown);
    assert_eq!(
        tune.chips,
        [Chip {
            address: 0xD400,
            model: SidModel::Unknown
        }]
    );
}

fn addresses(tune: &SidFile) -> Vec<u16> {
    tune.chips.iter().map(|c| c.address).collect()
}

#[test]
fn the_second_sid_byte_counts_from_version_3_and_the_third_from_version_4() {
    let with_extra_sids = |version| {
        let mut b = psid(version);
        b[0x7A] = 0x42;
        b[0x7B] = 0x44;
        addresses(&SidFile::parse(&b).unwrap())
    };

    assert_eq!(with_extra_sids(2), [0xD400]);
    assert_eq!(with_extra_sids(3), [0xD400, 0xD420]);
    assert_eq!(with_extra_sids(4), [0xD400, 0xD420, 0xD440]);
}

#[test]
fn an_invalid_extra_sid_byte_means_no_sid() {
    let second = |page| {
        let mut b = psid(3);
        b[0x7A] = page;
        addresses(&SidFile::parse(&b).unwrap())
    };
    let third = |page| {
        let mut b = psid(4);
        b[0x7A] = 0x50;
        b[0x7B] = page;
        addresses(&SidFile::parse(&b).unwrap())
    };

    for page in [0x40, 0x43, 0x80, 0xDE, 0xE1, 0xFF] {
        assert_eq!(second(page), [0xD400], "{page:#04X}");
    }
    assert_eq!(second(0x7E), [0xD400, 0xD7E0]);
    assert_eq!(second(0xE0), [0xD400, 0xDE00]);
    assert_eq!(second(0xFE), [0xD400, 0xDFE0]);
    assert_eq!(third(0x50), [0xD400, 0xD500]);
    assert_eq!(third(0x42), [0xD400, 0xD500, 0xD420]);
}

#[test]
fn an_unknown_extra_sid_model_takes_the_first_sids_model() {
    let mut b = psid(4);
    b[0x7A] = 0x42;
    b[0x7B] = 0x44;
    b[0x77] = 0b1001_0000;
    let models = |b: &[u8]| -> Vec<SidModel> {
        SidFile::parse(b)
            .unwrap()
            .chips
            .iter()
            .map(|c| c.model)
            .collect()
    };

    assert_eq!(
        models(&b),
        [SidModel::Mos6581, SidModel::Mos8580, SidModel::Mos6581]
    );
    b[0x76] = 0b11;
    b[0x77] = 0b0010_0000;
    assert_eq!(
        models(&b),
        [SidModel::Mos8580, SidModel::Mos8580, SidModel::Both]
    );
}

fn with_speed(mut b: Vec<u8>, songs: u16, speed: u32) -> SidFile {
    b[0x0E..0x10].copy_from_slice(&songs.to_be_bytes());
    b[0x12..0x16].copy_from_slice(&speed.to_be_bytes());
    SidFile::parse(&b).unwrap()
}

#[test]
fn a_speed_bit_selects_the_cia_timer_and_songs_past_32_reuse_bit_31() {
    let tune = with_speed(psid(2), 40, 1 << 31 | 1 << 1);

    assert_eq!(tune.speed(1), Speed::Vbi);
    assert_eq!(tune.speed(2), Speed::Cia);
    assert_eq!(tune.speed(31), Speed::Vbi);
    assert_eq!(tune.speed(32), Speed::Cia);
    assert_eq!(tune.speed(33), Speed::Cia);
    assert_eq!(tune.speed(40), Speed::Cia);
}

#[test]
fn version_1_and_psid_specific_speed_bits_wrap_every_32_songs() {
    let mut specific = psid(2);
    specific[0x77] = 0b10;

    for b in [psid(1), specific] {
        let tune = with_speed(b, 40, 1 << 31 | 1 << 1);
        assert_eq!(tune.speed(32), Speed::Cia);
        assert_eq!(tune.speed(33), Speed::Vbi);
        assert_eq!(tune.speed(34), Speed::Cia);
    }
}

#[test]
fn a_file_without_the_psid_or_rsid_magic_is_rejected() {
    let mut b = psid(2);
    b[..4].copy_from_slice(b"PSIX");

    assert_eq!(SidFile::parse(&b), Err(Error::NotASidFile));
}

#[test]
fn versions_outside_1_to_5_are_unsupported() {
    for version in [0_u16, 6, 0xFFFF] {
        let mut b = psid(4);
        b[0x04..0x06].copy_from_slice(&version.to_be_bytes());

        assert_eq!(SidFile::parse(&b), Err(Error::UnsupportedVersion(version)));
    }
}

#[test]
fn the_data_offset_must_match_the_header_size_of_its_version() {
    for (version, offset) in [(1, 0x7C_u16), (2, 0x76), (4, 0x7E)] {
        let mut b = psid(version);
        b[0x06..0x08].copy_from_slice(&offset.to_be_bytes());

        assert_eq!(SidFile::parse(&b), Err(Error::BadDataOffset(offset)));
    }
}

fn with_songs(songs: u16, start: u16) -> Result<SidFile, Error> {
    let mut b = psid(2);
    b[0x0E..0x10].copy_from_slice(&songs.to_be_bytes());
    b[0x10..0x12].copy_from_slice(&start.to_be_bytes());
    SidFile::parse(&b)
}

#[test]
fn a_tune_has_1_to_256_songs_and_starts_at_one_of_them() {
    assert_eq!(with_songs(0, 1), Err(Error::BadSongCount(0)));
    assert_eq!(with_songs(257, 1), Err(Error::BadSongCount(257)));
    assert_eq!(with_songs(256, 256).map(|t| t.songs), Ok(256));
    assert_eq!(with_songs(3, 0), Err(Error::BadStartSong(0)));
    assert_eq!(with_songs(3, 4), Err(Error::BadStartSong(4)));
    assert_eq!(with_songs(3, 3).map(|t| t.start_song), Ok(3));
}

#[test]
fn compute_sidplayer_mus_data_is_rejected() {
    let mut b = psid(2);
    b[0x77] = 0b1;

    assert_eq!(SidFile::parse(&b), Err(Error::MusData));
}

#[test]
fn a_file_cut_inside_its_header_is_truncated() {
    for version in [1, 4] {
        let b = psid(version);
        let header = if version == 1 { 0x76 } else { 0x7C };
        for len in 4..header {
            assert_eq!(
                SidFile::parse(&b[..len]),
                Err(Error::Truncated),
                "v{version} {len}"
            );
        }
    }
    let mut b = rsid(2, 0x1000);
    b.truncate(0x7D);
    assert_eq!(
        SidFile::parse(&b),
        Err(Error::Truncated),
        "half a load address"
    );
}

fn loading_at(load: u16, prefix: Option<u16>, len: usize) -> Result<SidFile, Error> {
    let mut b = psid(2);
    b.truncate(0x7C);
    b[0x08..0x0A].copy_from_slice(&load.to_be_bytes());
    b[0x0A..0x0C].fill(0);
    if let Some(prefix) = prefix {
        b.extend(prefix.to_le_bytes());
    }
    b.extend(std::iter::repeat_n(0x60, len));
    SidFile::parse(&b)
}

#[test]
fn the_payload_is_not_empty_and_ends_by_0xffff() {
    assert_eq!(loading_at(0x1000, None, 0), Err(Error::EmptyPayload));
    assert_eq!(loading_at(0, Some(0x1000), 0), Err(Error::EmptyPayload));
    assert_eq!(loading_at(0xFF00, None, 0x101), Err(Error::PayloadTooLarge));
    assert_eq!(
        loading_at(0, Some(0xFF00), 0x101),
        Err(Error::PayloadTooLarge)
    );
    assert_eq!(
        loading_at(0xFF00, None, 0x100).map(|t| t.payload.len()),
        Ok(0x100)
    );
    assert_eq!(
        loading_at(0, Some(0x0001), 0xFFFF).map(|t| t.load_address),
        Ok(0x0001)
    );
}

fn with_init(init: u16) -> Result<SidFile, Error> {
    let mut b = psid(2);
    b[0x0A..0x0C].copy_from_slice(&init.to_be_bytes());
    SidFile::parse(&b)
}

#[test]
fn the_init_address_lies_in_the_payload_and_defaults_to_the_load_address() {
    assert_eq!(with_init(0x0FFF), Err(Error::InitOutsidePayload(0x0FFF)));
    assert_eq!(with_init(0x1010), Err(Error::InitOutsidePayload(0x1010)));
    assert_eq!(with_init(0x100F).map(|t| t.init_address), Ok(Some(0x100F)));
    assert_eq!(with_init(0).map(|t| t.init_address), Ok(Some(0x1000)));
}

/// A valid RSID header of `version` whose payload prefix loads 16 `RTS` bytes at `load`; init `$1000`.
fn rsid(version: u16, load: u16) -> Vec<u8> {
    let mut b = psid(version);
    b[..4].copy_from_slice(b"RSID");
    b[0x08..0x0E].fill(0);
    b[0x0A..0x0C].copy_from_slice(&0x1000_u16.to_be_bytes());
    b.splice(0x7C..0x7C, load.to_le_bytes());
    b
}

#[test]
fn an_rsid_needs_version_2_and_reserved_load_play_and_speed() {
    let reject = |at: usize, value: u8| {
        let mut b = rsid(2, 0x1000);
        b[at] = value;
        SidFile::parse(&b)
    };

    assert_eq!(
        SidFile::parse(&rsid(2, 0x1000)).map(|t| t.format),
        Ok(Format::Rsid)
    );
    assert_eq!(reject(0x05, 1), Err(Error::UnsupportedVersion(1)));
    assert_eq!(reject(0x08, 0x10), Err(Error::RsidReservedField));
    assert_eq!(reject(0x0D, 0x03), Err(Error::RsidReservedField));
    assert_eq!(reject(0x12, 0x80), Err(Error::RsidReservedField));
    assert_eq!(reject(0x15, 0x01), Err(Error::RsidReservedField));
}

#[test]
fn an_rsid_loads_at_0x07e8_or_above() {
    let at = |load| {
        let mut b = rsid(2, load);
        b[0x0A..0x0C].fill(0);
        SidFile::parse(&b).map(|t| t.load_address)
    };

    assert_eq!(at(0x07E7), Err(Error::RsidLoadTooLow(0x07E7)));
    assert_eq!(at(0x07E8), Ok(0x07E8));
}

fn rsid_init(load: u16, init: u16) -> Result<Option<u16>, Error> {
    let mut b = rsid(2, load);
    b[0x0A..0x0C].copy_from_slice(&init.to_be_bytes());
    SidFile::parse(&b).map(|t| t.init_address)
}

#[test]
fn an_rsid_does_not_init_into_rom_or_io() {
    assert_eq!(rsid_init(0x9FF8, 0x9FFF), Ok(Some(0x9FFF)));
    assert_eq!(
        rsid_init(0x9FF8, 0xA000),
        Err(Error::RsidInitInRomOrIo(0xA000))
    );
    assert_eq!(
        rsid_init(0xBFF8, 0xBFFF),
        Err(Error::RsidInitInRomOrIo(0xBFFF))
    );
    assert_eq!(rsid_init(0xBFF8, 0xC000), Ok(Some(0xC000)));
    assert_eq!(rsid_init(0xCFF8, 0xCFFF), Ok(Some(0xCFFF)));
    assert_eq!(
        rsid_init(0xCFF8, 0xD000),
        Err(Error::RsidInitInRomOrIo(0xD000))
    );
    assert_eq!(rsid_init(0xFFF0, 0), Err(Error::RsidInitInRomOrIo(0xFFF0)));
}

#[test]
fn a_basic_rsid_has_no_init_address() {
    let basic = |init: u16| {
        let mut b = rsid(2, 0x0801);
        b[0x77] = 0b10;
        b[0x0A..0x0C].copy_from_slice(&init.to_be_bytes());
        SidFile::parse(&b).map(|t| t.init_address)
    };

    assert_eq!(basic(0), Ok(None));
    assert_eq!(basic(0x0801), Err(Error::RsidBasicWithInit(0x0801)));
}

#[test]
fn flags_bits_2_and_3_give_the_video_standard() {
    let video = |bits: u8| {
        let mut b = psid(2);
        b[0x77] = bits << 2;
        SidFile::parse(&b).unwrap().video_standard
    };

    assert_eq!(video(0b00), VideoStandard::Unknown);
    assert_eq!(video(0b01), VideoStandard::Pal);
    assert_eq!(video(0b10), VideoStandard::Ntsc);
    assert_eq!(video(0b11), VideoStandard::Both);
}

#[test]
fn errors_say_what_is_wrong() {
    let cases = [
        (Error::NotASidFile, "not a PSID or RSID file"),
        (
            Error::UnsupportedVersion(5),
            "unsupported SID file version 5",
        ),
        (
            Error::BadDataOffset(0x7E),
            "data offset $007E does not match the version",
        ),
        (Error::BadSongCount(0), "0 songs, expected 1 to 256"),
        (
            Error::BadStartSong(4),
            "start song 4 is not one of the songs",
        ),
        (
            Error::MusData,
            "Compute! Sidplayer MUS data is not supported",
        ),
        (Error::EmptyPayload, "no C64 data"),
        (Error::PayloadTooLarge, "the C64 data loads past $FFFF"),
        (
            Error::InitOutsidePayload(0x0FFF),
            "init address $0FFF is outside the C64 data",
        ),
        (
            Error::RsidReservedField,
            "an RSID sets a reserved load, play or speed field",
        ),
        (
            Error::RsidLoadTooLow(0x0801),
            "an RSID loads at $0801, below $07E8",
        ),
        (
            Error::RsidInitInRomOrIo(0xA000),
            "an RSID inits at $A000, in ROM or I/O",
        ),
        (
            Error::RsidBasicWithInit(0x0801),
            "a C64 BASIC RSID sets init address $0801 instead of 0",
        ),
        (
            Error::BadMultiSidConfig {
                config: 0x72,
                start: 0x00,
            },
            "invalid multi-SID configuration $72 with start $00",
        ),
        (
            Error::TooManySids(7),
            "7 SIDs do not fit the address configuration",
        ),
        (
            Error::FmOpl,
            "FM OPL (SFX Sound Expander) tunes are not supported",
        ),
        (Error::Truncated, "truncated SID file"),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
}

fn v5_sids(multi_sid_config: u8, start: u8) -> Result<Vec<u16>, Error> {
    let mut b = psid(5);
    b[0x7A] = multi_sid_config;
    b[0x7B] = start;
    SidFile::parse(&b).map(|t| addresses(&t))
}

#[test]
fn each_v5_address_config_steps_from_d400_and_jumps_from_d7e0_to_de00() {
    let expected: [&[u16]; 7] = [
        &[
            0xD400, 0xD420, 0xD440, 0xD460, 0xD480, 0xD4A0, 0xD4C0, 0xD4E0, 0xD500, 0xD520, 0xD540,
            0xD560, 0xD580, 0xD5A0, 0xD5C0,
        ],
        &[
            0xD400, 0xD440, 0xD480, 0xD4C0, 0xD500, 0xD540, 0xD580, 0xD5C0, 0xD600, 0xD640, 0xD680,
            0xD6C0, 0xD700, 0xD740, 0xD780,
        ],
        &[
            0xD400, 0xD480, 0xD500, 0xD580, 0xD600, 0xD680, 0xD700, 0xD780, 0xDE00, 0xDE80, 0xDF00,
            0xDF80,
        ],
        &[0xD400, 0xD500, 0xD600, 0xD700, 0xDE00, 0xDF00],
        &[
            0xD400, 0xD420, 0xD480, 0xD4A0, 0xD500, 0xD520, 0xD580, 0xD5A0, 0xD600, 0xD620, 0xD680,
            0xD6A0, 0xD700, 0xD720, 0xD780,
        ],
        &[
            0xD400, 0xD420, 0xD500, 0xD520, 0xD600, 0xD620, 0xD700, 0xD720, 0xDE00, 0xDE20, 0xDF00,
            0xDF20,
        ],
        &[0xD400, 0xD500, 0xDE00, 0xDF00],
    ];
    for (config, sids) in (0_u8..).zip(expected) {
        let count = sids.len() as u8;
        assert_eq!(
            v5_sids(config << 4 | count, 0).as_deref(),
            Ok(sids),
            "config {config}"
        );
    }
}

#[test]
fn an_invalid_v5_multi_sid_config_is_rejected() {
    let bad = |config, start| Err(Error::BadMultiSidConfig { config, start });

    assert_eq!(v5_sids(0x00, 0x00), Ok(vec![0xD400]));
    assert_eq!(v5_sids(0x01, 0x00), bad(0x01, 0x00));
    assert_eq!(v5_sids(0x10, 0x00), bad(0x10, 0x00));
    assert_eq!(v5_sids(0x00, 0x42), bad(0x00, 0x42));
    assert_eq!(v5_sids(0x72, 0x00), bad(0x72, 0x00));
    assert_eq!(v5_sids(0xF2, 0x00), bad(0xF2, 0x00));
    assert_eq!(v5_sids(0x37, 0x00), Err(Error::TooManySids(7)));
    assert_eq!(v5_sids(0x6F, 0x00), Err(Error::TooManySids(15)));
}

#[test]
fn a_v5_start_byte_moves_sid_2_and_the_steps_continue_from_there() {
    assert_eq!(v5_sids(0x33, 0xE0), Ok(vec![0xD400, 0xDE00, 0xDF00]));
    assert_eq!(v5_sids(0x34, 0xE0), Err(Error::TooManySids(4)));
    assert_eq!(
        v5_sids(0x04, 0x60),
        Ok(vec![0xD400, 0xD600, 0xD620, 0xD640])
    );
    assert_eq!(
        v5_sids(0x44, 0x50),
        Ok(vec![0xD400, 0xD500, 0xD520, 0xD580])
    );
    assert_eq!(v5_sids(0x03, 0x7E), Ok(vec![0xD400, 0xD7E0, 0xDE00]));
    assert_eq!(v5_sids(0x03, 0x7C), Ok(vec![0xD400, 0xD7C0, 0xD7E0]));
    assert_eq!(v5_sids(0x03, 0xFC), Ok(vec![0xD400, 0xDFC0, 0xDFE0]));
    for invalid in [0x40, 0x43, 0x80, 0xFF] {
        assert_eq!(
            v5_sids(0x03, invalid),
            Ok(vec![0xD400, 0xD420, 0xD440]),
            "{invalid:#04X}"
        );
    }
}

#[test]
fn v5_flags_bits_6_to_9_are_panning_and_bits_4_and_5_model_every_sid() {
    let tune = |version, flags: u16| {
        let mut b = psid(version);
        b[0x76..0x78].copy_from_slice(&flags.to_be_bytes());
        b[0x7A] = if version == 5 { 0x03 } else { 0x42 };
        SidFile::parse(&b).unwrap()
    };
    let layouts = [
        PanLayout::Standard,
        PanLayout::Lcr,
        PanLayout::CenterFirst,
        PanLayout::FullyCentered,
    ];
    let modes = [
        PanMode::Direct,
        PanMode::Reverse,
        PanMode::Group,
        PanMode::Spread,
    ];

    for (bits, layout) in (0_u16..).zip(layouts) {
        for (mode_bits, mode) in (0_u16..).zip(modes) {
            let v5 = tune(5, mode_bits << 8 | bits << 6 | 0b10 << 4);
            assert_eq!((v5.pan_layout, v5.pan_mode), (layout, mode));
            assert!(v5.chips.iter().all(|c| c.model == SidModel::Mos8580));
        }
    }
    let v4 = tune(4, 0b11_11 << 6);
    assert_eq!(
        (v4.pan_layout, v4.pan_mode),
        (PanLayout::Standard, PanMode::Direct)
    );
}

#[test]
fn a_v5_tune_that_needs_an_fm_opl_chip_is_rejected() {
    let with_bit_11 = |version| {
        let mut b = psid(version);
        b[0x76] = 0b1000;
        SidFile::parse(&b).map(|t| t.version)
    };

    assert_eq!(with_bit_11(5), Err(Error::FmOpl));
    assert_eq!(with_bit_11(4), Ok(4));
}

fn with_song_lengths(version: u16, table: &[u8]) -> SidFile {
    let mut b = psid(version);
    b[0x0E..0x10].copy_from_slice(&((table.len() / 4) as u16).to_be_bytes());
    b[0x76] = 0b100;
    b.extend(table);
    SidFile::parse(&b).unwrap()
}

#[test]
fn an_embedded_v5_song_length_table_is_read_and_stripped_from_the_payload() {
    let ms = |m: u64, s: u64, ms: u64| Some(Duration::from_millis((m * 60 + s) * 1000 + ms));
    let table = [
        0x02, 0x44, 0x05, 0x54, 0x01, 0x16, 0x08, 0x10, 0x99, 0x59, 0x09, 0x99,
    ];

    let tune = with_song_lengths(5, &table);
    assert_eq!(
        tune.song_lengths,
        Some(vec![ms(2, 44, 554), ms(1, 16, 810), ms(99, 59, 999)])
    );
    assert_eq!(tune.payload, [0x60; 16]);
    assert_eq!(tune.warnings, []);

    let v4 = with_song_lengths(4, &table);
    assert_eq!((v4.song_lengths, v4.payload.len()), (None, 28));
    let mut without_bit_10 = psid(5);
    without_bit_10.extend(table);
    let v5 = SidFile::parse(&without_bit_10).unwrap();
    assert_eq!((v5.song_lengths, v5.payload.len()), (None, 28));
}

#[test]
fn a_malformed_song_length_is_unknown_and_warned_about_but_still_stripped() {
    let ok = [0x00, 0x30, 0x00, 0x00];
    let mut table = Vec::new();
    for bad in [
        [0xA0, 0x00, 0x00, 0x00],
        [0x0A, 0x00, 0x00, 0x00],
        [0x00, 0x60, 0x00, 0x00],
        [0x00, 0x0A, 0x00, 0x00],
        [0x00, 0x00, 0x10, 0x00],
        [0x00, 0x00, 0x0A, 0x00],
        [0x00, 0x00, 0x00, 0xA0],
        [0x00, 0x00, 0x00, 0x0A],
    ] {
        table.extend(ok);
        table.extend(bad);
    }

    let tune = with_song_lengths(5, &table);

    let lengths = tune.song_lengths.unwrap();
    let thirty_seconds = Some(Duration::from_secs(30));
    assert!(lengths.iter().step_by(2).all(|&l| l == thirty_seconds));
    assert!(lengths.iter().skip(1).step_by(2).all(Option::is_none));
    let malformed = (1..=8).map(|i| Warning::MalformedSongLength { song: 2 * i });
    assert_eq!(tune.warnings, malformed.collect::<Vec<_>>());
    assert_eq!(tune.payload, [0x60; 16]);
}

#[test]
fn a_song_length_table_needs_c64_data_before_it() {
    let tune = |payload: usize| {
        let mut b = psid(5);
        b.resize(0x7C + payload, 0x00);
        b[0x0E..0x10].copy_from_slice(&5_u16.to_be_bytes());
        b[0x76] = 0b100;
        SidFile::parse(&b)
    };

    assert_eq!(tune(19), Err(Error::Truncated));
    assert_eq!(tune(20), Err(Error::EmptyPayload));
    assert_eq!(tune(21).map(|t| t.payload.len()), Ok(1));
}

fn metadata(version: u16, area: &[u8]) -> (String, String, String) {
    let mut b = psid(version);
    b[0x16..0x16 + area.len()].copy_from_slice(area);
    let tune = SidFile::parse(&b).unwrap();
    (tune.name, tune.author, tune.released)
}

fn texts(name: &str, author: &str, released: &str) -> (String, String, String) {
    (name.into(), author.into(), released.into())
}

#[test]
fn v5_metadata_strings_may_run_past_32_bytes_separated_by_null_padding() {
    let packed = b"A title that is longer than 32 bytes\0Author\0\0\0Released";

    assert_eq!(
        metadata(5, packed),
        texts("A title that is longer than 32 bytes", "Author", "Released")
    );
    assert_eq!(
        metadata(4, packed),
        texts("A title that is longer than 32 b", "ytes", "")
    );
    let full = [&[b'N'; 40][..], b"\0", &[b'A'; 10], b"\0", &[b'R'; 44]].concat();
    assert_eq!(
        metadata(5, &full),
        texts(&"N".repeat(40), &"A".repeat(10), &"R".repeat(44))
    );
}

#[test]
fn v5_metadata_falls_back_to_32_byte_fields_unless_all_three_strings_are_found() {
    let mut area = [0; 96];
    area[..32].copy_from_slice(b"TitleThatIsExactly32OfCharacters");
    area[32..38].copy_from_slice(b"Author");
    area[64..72].copy_from_slice(b"Released");
    let fixed = texts("TitleThatIsExactly32OfCharacters", "Author", "Released");
    assert_eq!(metadata(5, &area), fixed);

    let no_author = b"Name\0\0\0";
    assert_eq!(metadata(5, no_author), texts("Name", "", ""));
    let mut unterminated_author = [b'A'; 96];
    unterminated_author[..5].copy_from_slice(b"Name\0");
    assert_eq!(
        metadata(5, &unterminated_author),
        texts("Name", &"A".repeat(32), &"A".repeat(32))
    );
}

#[test]
fn start_page_and_page_length_give_the_driver_relocation_range() {
    let relocation = |version, start: u8, pages: u8| {
        let mut b = psid(version);
        if version > 1 {
            b[0x78] = start;
            b[0x79] = pages;
        }
        SidFile::parse(&b).unwrap().relocation
    };

    assert_eq!(relocation(1, 0, 0), Relocation::Clean);
    assert_eq!(relocation(2, 0x00, 0), Relocation::Clean);
    assert_eq!(relocation(2, 0xFF, 0), Relocation::NoFreePage);
    assert_eq!(
        relocation(4, 0x1E, 0x21),
        Relocation::Pages {
            start: 0x1E,
            count: 0x21
        }
    );
    assert_eq!(
        relocation(5, 0x04, 0x00),
        Relocation::Pages {
            start: 0x04,
            count: 0
        }
    );
}

#[test]
fn the_md5_is_of_the_whole_file_including_the_header_and_the_v5_song_length_table() {
    let mut b = psid(5);
    b[0x0E..0x10].copy_from_slice(&1u16.to_be_bytes());
    b[0x76] = 0b100;
    b.extend([0x00, 0x30, 0x00, 0x00]);

    let tune = SidFile::parse(&b).unwrap();
    assert_eq!(tune.payload.len(), 16);
    assert_eq!(tune.md5, sidra_sidfile::md5(&b));
    assert_ne!(tune.md5, sidra_sidfile::md5(&b[..b.len() - 4]));
}
