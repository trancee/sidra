//! `sidra test PRG` (spec §3.14): runs a testprog after a cold boot and exits with 0 on pass,
//! 1 on fail and 4 at the cycle limit. The ROMs here are synthetic: a rev 3 KERNAL whose
//! RESET lands on the key-wait loop, which then jumps to the program's machine code at
//! `$080D`, so the tests need no Commodore ROMs.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A ROM directory with the standard file names, in a fresh scratch directory.
fn roms(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut kernal = vec![0xEA; 0x2000];
    kernal[0x1F80] = 0x03; // KERNAL revision 3
    kernal[0x05CD..0x05D0].copy_from_slice(&[0x4C, 0x0D, 0x08]); // $E5CD: JMP $080D
    kernal[0x1FFC..0x1FFE].copy_from_slice(&[0xCD, 0xE5]); // RESET → $E5CD
    std::fs::write(dir.join("basic.901226-01.bin"), [0; 0x2000]).unwrap();
    std::fs::write(dir.join("kernal.901227-03.bin"), kernal).unwrap();
    std::fs::write(dir.join("characters.901225-01.bin"), [0; 0x1000]).unwrap();
    dir
}

/// A PRG at `$0801` whose machine code starts at `$080D`.
fn prg(dir: &Path, code: &[u8]) -> PathBuf {
    let mut bytes = vec![0x01, 0x08];
    bytes.extend([0; 12]);
    bytes.extend(code);
    let path = dir.join("test.prg");
    std::fs::write(&path, bytes).unwrap();
    path
}

fn sidra(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sidra"))
        .args(args)
        .env_remove("SIDRA_ROMS")
        .env(
            "XDG_CONFIG_HOME",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/no-config"),
        )
        .output()
        .unwrap()
}

fn test(roms: &Path, prg: &Path, extra: &[&str]) -> Output {
    let mut args = vec![
        "test",
        prg.to_str().unwrap(),
        "--roms",
        roms.to_str().unwrap(),
    ];
    args.extend(extra);
    sidra(&args)
}

// LDA #code; STA $D7FF; JMP $0812
fn exit_with(code: u8) -> [u8; 8] {
    [0xA9, code, 0x8D, 0xFF, 0xD7, 0x4C, 0x12, 0x08]
}

#[test]
fn a_passing_test_exits_with_0() {
    let roms = roms("cli-pass");
    let prg = prg(&roms, &exit_with(0x00));

    let out = test(&roms, &prg, &[]);

    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

#[test]
fn a_failing_test_exits_with_1() {
    let roms = roms("cli-fail");
    let prg = prg(&roms, &exit_with(0xFF));

    let out = test(&roms, &prg, &[]);

    assert_eq!(out.status.code(), Some(1), "{out:?}");
}

#[test]
fn a_test_at_the_cycle_limit_exits_with_4() {
    let roms = roms("cli-limit");
    let prg = prg(&roms, &[0x4C, 0x0D, 0x08]);

    let out = test(&roms, &prg, &["--limit", "10000"]);

    assert_eq!(out.status.code(), Some(4), "{out:?}");
}

#[test]
fn a_missing_prg_or_rom_exits_with_3() {
    let roms = roms("cli-missing");
    let prg = prg(&roms, &exit_with(0x00));

    let no_prg = test(&roms, &roms.join("absent.prg"), &[]);
    std::fs::remove_file(roms.join("kernal.901227-03.bin")).unwrap();
    let no_kernal = test(&roms, &prg, &[]);

    assert_eq!(no_prg.status.code(), Some(3), "{no_prg:?}");
    assert!(String::from_utf8_lossy(&no_prg.stderr).contains("absent.prg"));
    assert_eq!(no_kernal.status.code(), Some(3), "{no_kernal:?}");
    assert!(String::from_utf8_lossy(&no_kernal.stderr).contains("kernal.901227-03.bin"));
}

#[test]
fn an_unknown_flag_is_a_usage_error() {
    let out = sidra(&["test", "x.prg", "--cia", "both"]);

    assert_eq!(out.status.code(), Some(2), "{out:?}");
}

#[test]
fn the_rom_directory_comes_from_sidra_roms_when_not_given() {
    let roms = roms("cli-env");
    let prg = prg(&roms, &exit_with(0x00));

    let out = Command::new(env!("CARGO_BIN_EXE_sidra"))
        .args(["test", prg.to_str().unwrap()])
        .env("SIDRA_ROMS", &roms)
        .env(
            "XDG_CONFIG_HOME",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/no-config"),
        )
        .output()
        .unwrap();

    assert_eq!(out.status.code(), Some(0), "{out:?}");
}
