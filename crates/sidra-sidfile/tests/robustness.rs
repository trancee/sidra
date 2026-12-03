//! S2: `SidFile::parse` never panics, and whatever it accepts satisfies the format's MUSTs.

use proptest::prelude::*;
use sidra_sidfile::{Format, SidFile};

/// A valid v4 3SID PSID, 256 bytes at `$1000`, as the seed for mutations.
fn seed() -> Vec<u8> {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, 4),
        (0x06, 0x7C),
        (0x0A, 0x1000),
        (0x0C, 0x1003),
        (0x0E, 3),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b[0x7A] = 0x42;
    b[0x7B] = 0x44;
    b.extend([0x00, 0x10]);
    b.extend([0x60; 256]);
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
    assert!((1..=3).contains(&tune.chips.len()));
    for song in [0, 1, tune.songs, u16::MAX] {
        let _ = tune.speed(song);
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
        len in 0..0x180_usize,
    ) {
        let mut b = seed();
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
