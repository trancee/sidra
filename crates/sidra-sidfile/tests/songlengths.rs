//! `Songlengths.md5`, new format only (`docs/Songlengths_format.txt`): `[Database]`, `;`
//! comments, and `md5=m:ss[.SSS] …` lines keyed by the whole file's MD5.

use std::time::Duration;

use sidra_sidfile::{DatabaseError, DatabaseErrorKind, Songlengths};

const A: &str = "c4c5ff8cfefdf683c50e66775cfac1ee";
const B: &str = "0123456789abcdef0123456789abcdef";

fn key(hex: &str) -> [u8; 16] {
    std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
}

fn ms(ms: u64) -> Option<Duration> {
    Some(Duration::from_millis(ms))
}

#[test]
fn entries_map_the_md5_to_each_songs_length_in_milliseconds_and_zero_is_unknown() {
    let text = format!(
        "[Database]\r\n; /MUSICIANS/H/Hubbard_Rob/Commando.sid\r\n{A}=3:57 1:02.5 0:06.05 \
         12:34.005 0:00 0:00.000 100:00.999\r\n\r\n; /X.sid\n{}=0:01\n{B}=9:59\n",
        B.to_uppercase()
    );

    let db = Songlengths::parse(text.as_bytes()).unwrap();
    assert_eq!(
        db.lengths(&key(A)),
        Some(
            &[
                ms(237_000),
                ms(62_500),
                ms(6_050),
                ms(754_005),
                None,
                None,
                ms(6_000_999)
            ][..]
        )
    );
    assert_eq!(db.lengths(&key(B)), Some(&[ms(1_000)][..]));
    assert_eq!(db.lengths(&[0; 16]), None);
}

#[test]
fn a_database_that_is_not_the_new_format_or_has_a_malformed_line_is_rejected_with_its_line() {
    use DatabaseErrorKind::*;
    let entry = |value: &str| format!("[Database]\n; c\n{A}={value}\n");
    let cases: Vec<(Vec<u8>, DatabaseError)> = vec![
        (
            b"".to_vec(),
            DatabaseError {
                line: 1,
                kind: NotNewFormat,
            },
        ),
        // A Commando.ssl: binary BCD minutes and seconds.
        (
            vec![0x03, 0x57, 0x01, 0x02],
            DatabaseError {
                line: 1,
                kind: NotNewFormat,
            },
        ),
        (
            b"; c\n[Database]\n".to_vec(),
            DatabaseError {
                line: 1,
                kind: NotNewFormat,
            },
        ),
        (
            entry("3:57 0:06(G)").into(),
            DatabaseError {
                line: 3,
                kind: OldFormat,
            },
        ),
        (
            entry("").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("1:60").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("1:2").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("1:02.").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("1:02.1234").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry(":02").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("-1:02").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("1:02:03").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("99999999999999999999:00").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("1:02.1x").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("1000000000000000:00").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("307445734561825:59.999").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            entry("1:0x").into(),
            DatabaseError {
                line: 3,
                kind: Malformed,
            },
        ),
        (
            format!("[Database]\n{}=1:00\n", &A[1..]).into(),
            DatabaseError {
                line: 2,
                kind: Malformed,
            },
        ),
        (
            format!("[Database]\n{}g=1:00\n", &A[1..]).into(),
            DatabaseError {
                line: 2,
                kind: Malformed,
            },
        ),
        (
            format!("[Database]\n{A} 1:00\n").into(),
            DatabaseError {
                line: 2,
                kind: Malformed,
            },
        ),
        (
            b"[Database]\n[Other]\n".to_vec(),
            DatabaseError {
                line: 2,
                kind: Malformed,
            },
        ),
    ];
    for (bytes, error) in cases {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        assert_eq!(Songlengths::parse(&bytes).err(), Some(error), "{text:?}");
    }
}

#[test]
fn the_first_entry_for_an_md5_wins_and_the_database_is_capped_at_64_mib() {
    let db = Songlengths::parse(format!("[Database]\n{A}=1:00\n{A}=2:00\n").as_bytes()).unwrap();
    assert_eq!(db.lengths(&key(A)), Some(&[ms(60_000)][..]));

    let mut largest = b"[Database]\n".to_vec();
    largest.resize(64 << 20, b'\n');
    assert!(Songlengths::parse(&largest).is_ok());
    largest.push(b'\n');
    assert_eq!(
        Songlengths::parse(&largest).err(),
        Some(DatabaseError {
            line: 0,
            kind: DatabaseErrorKind::TooLarge
        })
    );
}

#[test]
fn an_error_names_its_line_and_what_is_wrong() {
    use DatabaseErrorKind::*;
    let message = |line, kind| DatabaseError { line, kind }.to_string();
    assert_eq!(message(0, TooLarge), "larger than 64 MiB");
    assert_eq!(
        message(1, NotNewFormat),
        "line 1: not a new-format Songlengths.md5 (the first line must be `[Database]`)"
    );
    assert_eq!(
        message(7, OldFormat),
        "line 7: an old-format song length with an attribute"
    );
    assert_eq!(message(9, Malformed), "line 9: not `md5=m:ss[.SSS] …`");
}
