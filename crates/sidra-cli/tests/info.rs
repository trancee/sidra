//! `sidra info` (spec §3.14): the header fields, MD5, load range, driver location, SID
//! addresses, models and panning, and each subtune's length with its source, as text or as
//! versioned JSON (C6).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A v5 PSID at `$1000` with two SIDs, the LCR/group pan hint and two subtunes: song 1 is
/// 0:01 in its embedded table, song 2 is `0:00` there and CIA-timed.
fn tune(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, 5),
        (0x06, 0x7C),
        (0x0A, 0x1000),
        (0x0C, 0x1001),
        (0x0E, 2),
        (0x10, 1),
        (0x14, 2),
        (0x76, 0x0654),
        (0x7A, 0x0242),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    let meta = b"Saw\0Tester\x002026 Sidra";
    b[0x16..0x16 + meta.len()].copy_from_slice(meta);
    b.extend([0x00, 0x10, 0x60, 0x60]);
    b.extend([0x00, 0x01, 0x00, 0x00, 0, 0, 0, 0]);
    std::fs::write(dir.join("tune.sid"), b).unwrap();
    std::fs::write(
        dir.join("Songlengths.md5"),
        "[Database]\n46a1f190d2af4a5f84912db04623a7ad=9:59 2:00.5\n",
    )
    .unwrap();
    dir
}

fn info(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sidra"))
        .current_dir(dir)
        .arg("info")
        .args(args)
        .env_remove("SIDRA_ROMS")
        .env_remove("SIDRA_SONGLENGTHS")
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", dir.join("no-home"))
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn json_declares_schema_1_and_carries_every_field() {
    let dir = tune("info-json");
    let output = info(
        &dir,
        &["tune.sid", "--json", "--songlengths", "Songlengths.md5"],
    );
    assert_eq!(
        stdout(&output),
        r#"{
  "schema": 1,
  "file": "tune.sid",
  "md5": "46a1f190d2af4a5f84912db04623a7ad",
  "format": "psid",
  "version": 5,
  "name": "Saw",
  "author": "Tester",
  "released": "2026 Sidra",
  "load": {
    "first": 4096,
    "last": 4097
  },
  "init": 4096,
  "play": 4097,
  "driver": {
    "first": 52992,
    "last": 53247
  },
  "relocation": {
    "mode": "clean",
    "start": null,
    "count": null
  },
  "video_standard": "pal",
  "pan": {
    "layout": "lcr",
    "mode": "group"
  },
  "chips": [
    {
      "address": 54272,
      "model": "6581",
      "pan": 0.0
    },
    {
      "address": 54304,
      "model": "6581",
      "pan": 0.0
    }
  ],
  "songs": 2,
  "start_song": 1,
  "subtunes": [
    {
      "song": 1,
      "speed": "vbi",
      "length_ms": 1000,
      "source": "embedded"
    },
    {
      "song": 2,
      "speed": "cia",
      "length_ms": 120500,
      "source": "database"
    }
  ],
  "warnings": []
}
"#
    );
}

#[test]
fn text_shows_the_same_fields_aligned_with_the_start_song_marked() {
    let dir = tune("info-text");
    let output = info(&dir, &["tune.sid", "--songlengths", "Songlengths.md5"]);
    assert_eq!(
        stdout(&output),
        "\
File:       tune.sid
Format:     PSID v5
Name:       Saw
Author:     Tester
Released:   2026 Sidra
MD5:        46a1f190d2af4a5f84912db04623a7ad
Load:       $1000–$1001
Init:       $1000
Play:       $1001
Driver:     $CF00–$CFFF
Relocation: clean
Clock:      PAL
Pan:        lcr, group
SID 1:      $D400 6581, pan 0.00
SID 2:      $D420 6581, pan 0.00
Subtunes:   2, starting at 1
  * 1  vbi  0:01.000  embedded
    2  cia  2:00.500  database
"
    );
}

#[test]
fn an_unknown_length_is_null_from_the_default_and_warnings_are_listed() {
    let dir = tune("info-unknown");
    let mut b = std::fs::read(dir.join("tune.sid")).unwrap();
    b[0x85] = 0xAA; // song 2's embedded length is not BCD
    std::fs::write(dir.join("tune.sid"), b).unwrap();
    let json = stdout(&info(&dir, &["tune.sid", "--json"]));
    assert!(
        json.contains(
            r#"      "song": 2,
      "speed": "cia",
      "length_ms": null,
      "source": "default""#
        ),
        "{json}"
    );
    assert!(
        json.contains(
            r#"  "warnings": [
    "song 2: the embedded length is not valid BCD, so it is unknown"
  ]"#
        ),
        "{json}"
    );
    let text = stdout(&info(&dir, &["tune.sid"]));
    assert!(text.contains("    2  cia  unknown   default\n"), "{text}");
    assert!(
        text.ends_with(
            "Warning:    song 2: the embedded length is not valid BCD, so it is unknown\n"
        ),
        "{text}"
    );
}

#[test]
fn an_invalid_tune_or_database_exits_with_invalid_input() {
    let dir = tune("info-invalid");
    std::fs::write(dir.join("bad.sid"), b"XXXX").unwrap();
    std::fs::write(dir.join("bad.md5"), b"Database\n").unwrap();
    for args in [
        &["bad.sid"][..],
        &["missing.sid"],
        &["tune.sid", "--songlengths", "missing.md5"],
        &["tune.sid", "--songlengths", "bad.md5"],
    ] {
        let output = info(&dir, args);
        assert_eq!(
            output.status.code(),
            Some(3),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
