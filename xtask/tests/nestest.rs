use xtask::t1::nestest;

/// A 16K PRG with `LDX #$05; NOP` at $C000 (the PRG is mirrored at $8000 and $C000).
fn prg() -> Vec<u8> {
    let mut prg = vec![0xEA; 0x4000];
    prg[..2].copy_from_slice(&[0xA2, 0x05]);
    prg
}

const LINE1: &str =
    "C000  A2 05     LDX #$05                        A:00 X:00 Y:00 P:24 SP:FD PPU:  0, 21 CYC:7";

fn line2(x: &str, cyc: &str) -> String {
    format!(
        "C002  EA        NOP                             A:00 X:{x} Y:00 P:24 SP:FD PPU:  0, 27 CYC:{cyc}"
    )
}

#[test]
fn a_matching_log_passes_with_its_step_count() {
    let log = format!("{LINE1}\n{}\n", line2("05", "9"));

    assert_eq!(nestest::trace(&prg(), &log), Ok(2));
}

#[test]
fn the_first_divergence_reports_the_log_line_and_our_state() {
    let expected = line2("06", "9");
    let log = format!("{LINE1}\n{expected}\n{}\n", line2("07", "9"));

    let err = nestest::trace(&prg(), &log).unwrap_err();

    assert_eq!(
        err,
        format!("line 2 diverges\n  log: {expected}\n  got: C002 A:00 X:05 Y:00 P:24 SP:FD CYC:9")
    );
}

#[test]
fn a_cycle_count_divergence_is_reported() {
    let log = format!("{LINE1}\n{}\n", line2("05", "10"));

    let err = nestest::trace(&prg(), &log).unwrap_err();

    assert!(err.starts_with("line 2 diverges"), "{err}");
    assert!(err.ends_with("CYC:9"), "{err}");
}

#[test]
fn a_malformed_log_line_is_rejected() {
    let log = format!("{LINE1}\nC002  EA  NOP  A:00 X:05\n");

    let err = nestest::trace(&prg(), &log).unwrap_err();

    assert!(err.starts_with("line 2: "), "{err}");
}

#[test]
fn a_jam_diverges_instead_of_hanging() {
    let mut prg = prg();
    prg[0] = 0x02;
    let log = format!("{LINE1}\n{}\n", line2("05", "9"));

    let err = nestest::trace(&prg, &log).unwrap_err();

    assert!(err.starts_with("line 2 diverges"), "{err}");
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn every_step_of_the_real_log_matches() {
    assert_eq!(nestest::check(&root()), Ok("pass (8991 steps)".into()));
}

#[test]
fn a_tampered_rom_fails_hash_verification_before_running() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("nestest-tampered");
    let _ = std::fs::remove_dir_all(&dir);
    let cache = dir.join(".cache/suites/nestest");
    std::fs::create_dir_all(&cache).unwrap();
    let suites = std::fs::read_to_string(root().join("verification/suites.toml")).unwrap();
    let nestest = &suites[suites.find("[nestest]").unwrap()..];
    let nestest = &nestest[..nestest.find("\n[").unwrap()];
    std::fs::create_dir_all(dir.join("verification")).unwrap();
    std::fs::write(dir.join("verification/suites.toml"), nestest).unwrap();
    std::fs::write(cache.join("nestest.nes"), "not the pinned ROM").unwrap();

    let err = nestest::check(&dir).unwrap_err();

    assert!(err.contains("SHA-256 mismatch"), "{err}");
}
