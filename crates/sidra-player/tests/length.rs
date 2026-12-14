//! Song lengths (spec §3.12): the override, then the embedded v5 table, then
//! `Songlengths.md5`, then the default; each length converts to an exact cycle count at the
//! tune's clock and ends on the nearest sample.

use std::time::Duration;

use sidra_machine::Roms;
use sidra_machine::session::Overrides;
use sidra_machine::vic::Standard;
use sidra_player::{Config, LengthSource, Player, SongLength};
use sidra_sidfile::{SidFile, Songlengths, md5};

/// Synthetic ROMs: a rev 3 KERNAL whose RESET sets the stack and ports and lands on the
/// key-wait loop, with the IRQ entry the PSID driver uses.
fn roms() -> Roms {
    let mut kernal = vec![0; 0x2000];
    let mut put = |at: usize, bytes: &[u8]| kernal[at..at + bytes.len()].copy_from_slice(bytes);
    put(0x1F80, &[0x03]); // KERNAL revision 3
    put(0x05CD, &[0x4C, 0xCD, 0xE5]); // $E5CD: JMP $E5CD, the key-wait loop
    // $FCE2: LDX #$FF; TXS; LDA #$37; STA $01; LDA #$2F; STA $00; JMP $E5CD
    put(
        0x1CE2,
        &[
            0xA2, 0xFF, 0x9A, 0xA9, 0x37, 0x85, 0x01, 0xA9, 0x2F, 0x85, 0x00, 0x4C, 0xCD, 0xE5,
        ],
    );
    put(0x1E43, &[0x6C, 0x18, 0x03]); // NMI: JMP ($0318)
    put(0x1F48, &[0x48, 0x8A, 0x48, 0x98, 0x48, 0x6C, 0x14, 0x03]); // IRQ: push A, X, Y; JMP ($0314)
    put(0x1FFA, &[0x43, 0xFE, 0xE2, 0xFC, 0x48, 0xFF]);
    Roms::new(&[0; 0x2000], &kernal, &[0; 0x1000]).unwrap()
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// A v5 PSID of `songs` songs at `$1000` whose init and play return, with `table` as its
/// embedded song lengths when given.
fn tune(songs: u16, table: Option<&[u8]>) -> Vec<u8> {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, 5),
        (0x06, 0x7C),
        (0x0A, 0x1000),
        (0x0C, 0x1000),
        (0x0E, songs),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b.extend([0x00, 0x10, 0x60]);
    if let Some(table) = table {
        b[0x76] = 0b100;
        b.extend(table);
    }
    b
}

fn database(bytes: &[u8], lengths: &str) -> Songlengths {
    let key: String = md5(bytes).iter().map(|b| format!("{b:02x}")).collect();
    Songlengths::parse(format!("[Database]\n{key}={lengths}\n").as_bytes()).unwrap()
}

#[test]
fn the_override_wins_then_the_embedded_table_then_the_database_then_the_default() {
    use LengthSource::*;
    // Embedded: 0:01, unknown (bad BCD), 0:00 (unknown), 0:04, 0:00.
    let table = [
        0x00, 0x01, 0x00, 0x00, 0x00, 0xAA, 0x00, 0x00, 0, 0, 0, 0, 0x00, 0x04, 0x00, 0x00, 0, 0,
        0, 0,
    ];
    let bytes = tune(5, Some(&table));
    let file = SidFile::parse(&bytes).unwrap();
    let db = database(&bytes, "1:00 2:00 3:00.5 0:00");
    let length = |song, over, db| SongLength::resolve(&file, song, over, db);
    let known = |ms: u64, source| SongLength {
        length: Some(Duration::from_millis(ms)),
        source,
    };
    let unknown = SongLength {
        length: None,
        source: Default,
    };

    assert_eq!(length(1, Some(ms(7)), Some(&db)), known(7, Override));
    assert_eq!(length(1, None, Some(&db)), known(1_000, Embedded));
    assert_eq!(length(2, None, Some(&db)), known(120_000, Database));
    assert_eq!(length(3, None, Some(&db)), known(180_500, Database));
    assert_eq!(length(4, None, Some(&db)), known(4_000, Embedded));
    assert_eq!(length(5, None, Some(&db)), unknown);
    assert_eq!(length(2, None, None), unknown);

    let plain = tune(2, None);
    let file = SidFile::parse(&plain).unwrap();
    let db = database(&plain, "0:00");
    let length = |song| SongLength::resolve(&file, song, None, Some(&db));
    assert_eq!((length(1), length(2)), (unknown, unknown));
    assert_eq!(SongLength::RENDER_DEFAULT, Duration::from_secs(180));
}

#[test]
fn a_length_is_whole_cycles_at_the_tunes_clock_then_the_nearest_sample() {
    let roms = roms();
    let file = SidFile::parse(&tune(1, None)).unwrap();
    let frames = |standard, length| {
        let overrides = Overrides {
            standard: Some(standard),
            ..Overrides::default()
        };
        let mut player = Player::new(
            roms.clone(),
            Config {
                rate: 44_100,
                overrides,
                ..Config::default()
            },
        );
        player.load(&file, 1).unwrap();
        player.frames(length)
    };

    // PAL 5 ms is 4926 cycles, 220.49 frames (5 ms × 44.1 kHz would round to 221).
    assert_eq!(frames(Standard::Pal, ms(5)), 220);
    // NTSC 25 ms is 25568 cycles, 1102.49 frames.
    assert_eq!(frames(Standard::Ntsc, ms(25)), 1_102);
    assert_eq!(frames(Standard::Pal, ms(180_000)), 7_938_000);
    assert_eq!(frames(Standard::Pal, Duration::ZERO), 0);
}
