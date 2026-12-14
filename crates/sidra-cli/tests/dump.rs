//! `sidra dump TUNE` (spec §3.14): the SID-write stream of a tune, in sidra's versioned format
//! or, with `--vice-compat`, VICE's. The ROMs are synthetic: a rev 3 KERNAL whose RESET sets
//! the stack and ports and lands on the key-wait loop, with the IRQ entry the PSID driver uses.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sidra_machine::dump::{self, Record};

/// A fresh scratch directory holding synthetic ROMs under the standard names.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut kernal = vec![0; 0x2000];
    let mut put = |at: usize, bytes: &[u8]| kernal[at..at + bytes.len()].copy_from_slice(bytes);
    put(0x1F80, &[0x03]); // KERNAL revision 3
    put(0x05CD, &[0x4C, 0xCD, 0xE5]); // $E5CD: JMP $E5CD, the key-wait loop
    // $FCE2: LDX #$FF; TXS; LDA #$37; STA $01; LDA #$2F; STA $00; STA $D418 (a boot-time SID
    // write the dump must leave out), then a delay of about 330000 cycles, as long boots shift
    // the load away from cycle 0: LDY #0; DEY; BNE -3; DEX; BNE -6; JMP $E5CD.
    put(
        0x1CE2,
        &[
            0xA2, 0xFF, 0x9A, 0xA9, 0x37, 0x85, 0x01, 0xA9, 0x2F, 0x85, 0x00, 0x8D, 0x18, 0xD4,
            0xA0, 0x00, 0x88, 0xD0, 0xFD, 0xCA, 0xD0, 0xFA, 0x4C, 0xCD, 0xE5,
        ],
    );
    put(0x1E43, &[0x6C, 0x18, 0x03]); // NMI: JMP ($0318)
    put(0x1F48, &[0x48, 0x8A, 0x48, 0x98, 0x48, 0x6C, 0x14, 0x03]); // IRQ: push A, X, Y; JMP ($0314)
    put(0x1FFA, &[0x43, 0xFE, 0xE2, 0xFC, 0x48, 0xFF]);
    std::fs::write(dir.join("basic.901226-01.bin"), [0; 0x2000]).unwrap();
    std::fs::write(dir.join("kernal.901227-03.bin"), kernal).unwrap();
    std::fs::write(dir.join("characters.901225-01.bin"), [0; 0x1000]).unwrap();
    dir
}

/// A two-song PSID at `$1000`. Init writes the song index to `$D418` and clears a counter;
/// play counts it up, writes it to `$D401` and takes a cycle longer on odd counts, so its
/// interrupts meet the driver's idle loop at changing phases. `cia` selects CIA timing for
/// every song.
fn tune(dir: &Path, cia: bool) -> PathBuf {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    let speed: u32 = if cia { 3 } else { 0 };
    for (at, v) in [
        (0x04, 2),
        (0x06, 0x7C),
        (0x08, 0),
        (0x0A, 0x1000),
        (0x0C, 0x100A),
        (0x0E, 2),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b[0x12..0x16].copy_from_slice(&speed.to_be_bytes());
    b.extend([0x00, 0x10]); // load address
    // init: STA $D418; LDA #0; STA $F0; RTS
    b.extend([0x8D, 0x18, 0xD4, 0xA9, 0x00, 0x85, 0xF0, 0x60, 0xEA, 0xEA]);
    // play: INC $F0; LDA $F0; STA $D401; AND #1; BNE +0; RTS
    b.extend([
        0xE6, 0xF0, 0xA5, 0xF0, 0x8D, 0x01, 0xD4, 0x29, 0x01, 0xD0, 0x00, 0x60,
    ]);
    let path = dir.join(if cia { "cia.sid" } else { "vbi.sid" });
    std::fs::write(&path, b).unwrap();
    path
}

fn sidra(dir: &Path, tune: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sidra"))
        .args([
            "dump",
            tune.to_str().unwrap(),
            "--roms",
            dir.to_str().unwrap(),
        ])
        .args(extra)
        .env_remove("SIDRA_ROMS")
        .env(
            "XDG_CONFIG_HOME",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/no-config"),
        )
        .output()
        .unwrap()
}

fn stdout(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// Checks `records` are init's write of `song - 1` to `$D418` within a frame of the load (the
/// driver syncs to the raster first), then plays writing 1, 2, 3… to `$D401` one `frame` apart
/// (±3 cycles of IRQ jitter), until within a frame of `length`, and nothing after it.
fn assert_init_then_plays(records: &[Record], song: u8, frame: u64, length: u64) {
    let init = records[0];
    assert!(init.cycle < frame, "init wrote at +{}", init.cycle);
    assert_eq!((init.chip, init.reg, init.value), (0, 24, song - 1));
    let plays = &records[1..];
    for (n, play) in plays.iter().enumerate() {
        assert_eq!(
            (play.chip, play.reg, usize::from(play.value)),
            (0, 1, n + 1)
        );
    }
    assert!(
        plays[0].cycle - init.cycle < frame,
        "first play at +{}",
        plays[0].cycle
    );
    for pair in plays.windows(2) {
        let gap = pair[1].cycle - pair[0].cycle;
        assert!(gap.abs_diff(frame) <= 3, "{gap}");
    }
    let last = plays.last().unwrap().cycle;
    assert!(
        last < length && length - last <= frame + 3,
        "last play at {last} of {length}"
    );
}

#[test]
fn dump_writes_init_then_each_play_call() {
    let dir = scratch("dump-native");
    let tune = tune(&dir, false);
    // 0.1 s of PAL is 98525 cycles; a PAL frame is 19656.
    let records = dump::read(&stdout(sidra(&dir, &tune, &["--duration", "0.1"]))).unwrap();
    assert_init_then_plays(&records, 1, 19_656, 98_525);
}

#[test]
fn the_flags_pick_the_song_the_clock_and_the_length() {
    let dir = scratch("dump-flags");
    let tune = tune(&dir, false);
    let args = ["-s", "2", "--clock", "ntsc", "--duration", "0.05"];
    let records = dump::read(&stdout(sidra(&dir, &tune, &args))).unwrap();
    // 0.05 s of NTSC is 51137 cycles; an NTSC frame is 17095.
    assert_init_then_plays(&records, 2, 17_095, 51_137);
}

#[test]
fn the_sid_model_picks_the_cia() {
    // The 6526 raises its interrupt a cycle after the 6526A, so CIA-timed plays move.
    let dir = scratch("dump-model");
    let tune = tune(&dir, true);
    let run = |model| stdout(sidra(&dir, &tune, &["--model", model, "--duration", "0.1"]));
    assert_ne!(run("6581"), run("8580"));
}

#[test]
fn vice_compat_is_the_same_stream_in_vices_format() {
    let dir = scratch("dump-vice");
    let tune = tune(&dir, false);
    let native = dump::read(&stdout(sidra(&dir, &tune, &["--duration", "0.1"]))).unwrap();
    let vice = stdout(sidra(&dir, &tune, &["--duration", "0.1", "--vice-compat"]));
    let mut expected = String::new();
    dump::write_vice(&native, &mut expected).unwrap();
    assert_eq!(vice, expected);
}

#[test]
fn dash_o_writes_to_a_file() {
    let dir = scratch("dump-file");
    let tune = tune(&dir, false);
    let file = dir.join("out.txt");
    let output = sidra(
        &dir,
        &tune,
        &["--duration", "0.1", "-o", file.to_str().unwrap()],
    );
    assert!(stdout(output).is_empty());
    let expected = stdout(sidra(&dir, &tune, &["--duration", "0.1"]));
    assert_eq!(std::fs::read_to_string(file).unwrap(), expected);
}

#[test]
fn a_tune_that_cannot_be_dumped_exits_with_3_and_says_why() {
    let dir = scratch("dump-bad");
    let good = tune(&dir, false);
    let bad = dir.join("bad.sid");
    std::fs::write(&bad, b"PSID").unwrap();
    let mut rsid = std::fs::read(&good).unwrap();
    rsid[..4].copy_from_slice(b"RSID");
    let rsid_path = dir.join("rsid.sid");
    std::fs::write(&rsid_path, rsid).unwrap();
    let missing = dir.join("missing.sid");
    let no_roms = dir.join("no-roms");
    for (roms, tune, extra, reason) in [
        (&dir, &bad, &[][..], "bad.sid: "),
        (&dir, &missing, &[], "missing.sid: "),
        (&dir, &rsid_path, &[], "rsid.sid: "),
        (&dir, &good, &["-s", "3"], "vbi.sid: "),
        (&no_roms, &good, &[], "basic.901226-01.bin: "),
    ] {
        let output = sidra(roms, tune, extra);
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(3), "{stderr}");
        assert!(
            stderr.starts_with("sidra: ") && stderr.contains(reason),
            "{stderr}"
        );
    }
}

#[test]
fn a_bad_duration_is_a_usage_error() {
    let dir = scratch("dump-usage");
    let tune = tune(&dir, false);
    for duration in ["-1", "NaN", "inf", "x"] {
        let output = sidra(&dir, &tune, &["--duration", duration]);
        assert_eq!(output.status.code(), Some(2), "{duration}");
    }
}
