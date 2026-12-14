//! S2: `SidFile::parse` never panics, and whatever it accepts satisfies the format's MUSTs.

use proptest::prelude::*;
use sidra_sidfile::{Format, SidFile};

/// A valid 3SID PSID of `version` 4 or 5, 256 bytes at `$1000`, as the seed for mutations; v5
/// adds a song-length table.
fn seed(version: u16) -> Vec<u8> {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, version),
        (0x06, 0x7C),
        (0x0A, 0x1000),
        (0x0C, 0x1003),
        (0x0E, 3),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b.extend([0x00, 0x10]);
    b.extend([0x60; 256]);
    if version == 5 {
        b[0x76] = 0b100;
        b[0x7A] = 0x03;
        b.extend([0x01, 0x30, 0x05, 0x00].repeat(3));
    } else {
        b[0x7A] = 0x42;
        b[0x7B] = 0x44;
    }
    b
}

fn assert_valid(tune: &SidFile) {
    let end = usize::from(tune.load_address) + tune.payload.len();
    assert!(!tune.payload.is_empty() && end <= 0x1_0000);
    assert!((1..=256).contains(&tune.songs));
    assert!((1..=tune.songs).contains(&tune.start_song));
    if let Some(init) = tune.init_address {
        assert!((usize::from(tune.load_address)..end).contains(&usize::from(init)));
    }
    if tune.format == Format::Rsid {
        assert!(tune.load_address >= 0x07E8 && tune.play_address == 0);
    }
    assert!((1..=15).contains(&tune.chips.len()));
    if let Some(lengths) = &tune.song_lengths {
        assert_eq!(lengths.len(), usize::from(tune.songs));
    }
    for song in [0, 1, tune.songs, u16::MAX] {
        let _ = tune.speed(song);
    }
}

#[test]
fn both_seeds_are_valid_3sid_tunes() {
    for version in [4, 5] {
        let tune = SidFile::parse(&seed(version)).unwrap();
        assert_eq!(tune.chips.len(), 3);
        assert_eq!(tune.song_lengths.is_some(), version == 5);
        assert_valid(&tune);
    }
}

proptest! {
    #[test]
    fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        if let Ok(tune) = SidFile::parse(&bytes) {
            assert_valid(&tune);
        }
    }

    #[test]
    fn a_mutated_header_never_panics(
        edits in prop::collection::vec((0..0x7E_usize, any::<u8>()), 1..8),
        rsid in any::<bool>(),
        v5 in any::<bool>(),
        len in 0..0x190_usize,
    ) {
        let mut b = seed(if v5 { 5 } else { 4 });
        if rsid {
            b[..4].copy_from_slice(b"RSID");
            b[0x0C..0x0E].fill(0);
        }
        for (at, value) in edits {
            b[at] = value;
        }
        b.truncate(len);
        if let Ok(tune) = SidFile::parse(&b) {
            assert_valid(&tune);
        }
    }
}

proptest! {
    /// S2: any bytes, or any lines after a valid header, parse or fail without panicking.
    #[test]
    fn songlengths_parse_never_panics(
        bytes in proptest::collection::vec(any::<u8>(), 0..512),
        lines in proptest::collection::vec("[0-9a-fA-F=:. ;()\\[\\]a-z-]{0,48}", 0..8),
    ) {
        let _ = sidra_sidfile::Songlengths::parse(&bytes);
        let text = format!("[Database]\n{}", lines.join("\n"));
        let _ = sidra_sidfile::Songlengths::parse(text.as_bytes());
    }
}
