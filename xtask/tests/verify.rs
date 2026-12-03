use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use xtask::verify;

const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
// Tree of `a/x` = "abc" and an empty `b` (see tests/oracles.rs).
const TINY_TREE_SHA256: &str = "05b025834d40760017562f6379409e115cc16e0327885fdc388140f5074a7732";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn write(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn script(path: &Path, stdout: &str) {
    write(path, &format!("#!/bin/sh\nprintf '{stdout}'\n"));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "git {args:?}");
}

/// A fake workspace whose pins, tarballs, testprogs, suites and tools all agree.
fn fixture(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let pins = std::fs::read_to_string(root().join("verification/oracles.toml"))
        .unwrap()
        .replace(
            "887edcf2d8f9707a65e9ff9af3c33de18da85fcd9d7ac6f3ddc170f9588299a4",
            ABC,
        )
        .replace(
            "ace0f73c2ef8645ab069ce1b298b10e31e36af7b5996109983b2b67ad60ff3ca",
            ABC,
        )
        .replace(
            "8e5bac18cbcb9f192380ad3ef881f8790f5b75c41d7b3da65d831985d864d6d1",
            ABC,
        )
        .replace(
            "2ebf312e3745dacea7133b6a1b8bd4910bdb0e1f2f2bd388a501bca99ff441ac",
            TINY_TREE_SHA256,
        );
    write(&dir.join("verification/oracles.toml"), &pins);
    write(
        &dir.join("verification/suites.toml"),
        &format!(
            "[dormann]\npath = \"verification/suites/dormann\"\ncommitted = true\n\n\
             [nestest]\npath = \".cache/suites/nestest\"\ncommitted = false\n\
             files = [{{ name = \"n.nes\", url = \"https://example.invalid/n\", sha256 = \"{ABC}\" }}]\n"
        ),
    );
    write(&dir.join("verification/suites/dormann/t.bin"), "test");
    write(&dir.join(".cache/suites/nestest/n.nes"), "abc");
    write(&dir.join(".cache/vice-testprogs-r46460/a/x"), "abc");
    write(&dir.join(".cache/vice-testprogs-r46460/b"), "");
    for tarball in [
        "libsidplayfp-2.16.1.tar.gz",
        "sidplayfp-2.16.2.tar.gz",
        "vice-3.10.tar.gz",
    ] {
        write(&dir.join(".tools/src").join(tarball), "abc");
    }
    script(
        &dir.join(".tools/sidplayfp-2.16.2/bin/sidplayfp"),
        "sidplayfp 2.16.2\\nUsing libsidplayfp 2.16.1\\n",
    );
    script(&dir.join(".tools/vice-3.10/bin/vsid"), "");
    script(
        &dir.join(".tools/vice-3.10/bin/c1541"),
        "c1541 (VICE 3.10)\\n",
    );
    write(&dir.join(".gitignore"), ".cache/\n.tools/\n");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

#[test]
fn preflight_passes_when_every_pin_matches() {
    let dir = fixture("preflight-ok");

    verify::preflight(&dir).unwrap();
}

#[test]
fn preflight_rejects_a_tampered_oracle_tarball() {
    let dir = fixture("preflight-tarball");
    write(&dir.join(".tools/src/vice-3.10.tar.gz"), "tampered");

    let err = verify::preflight(&dir).unwrap_err();

    assert!(
        err.contains("vice 3.10") && err.contains("SHA-256 mismatch"),
        "{err}"
    );
}

#[test]
fn preflight_rejects_a_tool_reporting_another_version() {
    let dir = fixture("preflight-version");
    script(
        &dir.join(".tools/sidplayfp-2.16.2/bin/sidplayfp"),
        "sidplayfp 2.16.2\\nUsing libsidplayfp 3.0.0\\n",
    );

    let err = verify::preflight(&dir).unwrap_err();

    assert!(
        err.contains("libsidplayfp 2.16.1") && err.contains("cargo xtask oracles"),
        "{err}"
    );
}

#[test]
fn preflight_rejects_a_missing_tool() {
    let dir = fixture("preflight-missing");
    std::fs::remove_file(dir.join(".tools/vice-3.10/bin/vsid")).unwrap();

    let err = verify::preflight(&dir).unwrap_err();

    assert!(
        err.contains("missing") && err.contains("vsid") && err.contains("cargo xtask oracles"),
        "{err}"
    );
}

#[test]
fn preflight_rejects_a_modified_committed_suite() {
    let dir = fixture("preflight-dirty");
    write(&dir.join("verification/suites/dormann/t.bin"), "edited");

    let err = verify::preflight(&dir).unwrap_err();

    assert!(err.contains("dormann") && err.contains("differs"), "{err}");
}

#[test]
fn preflight_rejects_a_tampered_testprogs_tree() {
    let dir = fixture("preflight-testprogs");
    write(&dir.join(".cache/vice-testprogs-r46460/b"), "tampered");

    let err = verify::preflight(&dir).unwrap_err();

    assert!(err.contains("tree SHA-256 mismatch"), "{err}");
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn every_tier_reports_a_skip_with_the_milestone_that_fills_it_in() {
    let dir = scratch("tiers-all");
    let cancel = AtomicBool::new(false);

    let report = verify::run(&dir, &verify::tiers("").unwrap(), &cancel).unwrap();

    assert_eq!(
        report,
        [
            "verify t0: skipped (not implemented until M3)",
            "verify t1: skipped (not implemented until M1)",
            "verify t2: skipped (not implemented until M5)",
            "verify browser: skipped (not implemented until M9)",
        ]
    );
}

#[test]
fn a_single_tier_runs_alone_and_records_its_result() {
    let dir = scratch("tiers-one");
    write(&dir.join(".cache/verify/t2.part"), "left by a killed run");
    let cancel = AtomicBool::new(false);

    let report = verify::run(&dir, &verify::tiers("t1").unwrap(), &cancel).unwrap();

    assert_eq!(report, ["verify t1: skipped (not implemented until M1)"]);
    let results = dir.join(".cache/verify");
    assert_eq!(
        std::fs::read_to_string(results.join("t1.txt")).unwrap(),
        "verify t1: skipped (not implemented until M1)\n"
    );
    assert!(!results.join("t0.txt").exists());
    assert!(!results.join("t2.part").exists());
}

#[test]
fn an_unknown_tier_is_rejected() {
    let err = verify::tiers("t9").unwrap_err();

    assert!(err.contains("t9"), "{err}");
}

#[test]
fn a_cancelled_run_leaves_no_partial_results() {
    let dir = scratch("tiers-cancel");
    let results = dir.join(".cache/verify");
    write(&results.join("t0.part"), "stale");
    let cancel = AtomicBool::new(true);

    let err = verify::run(&dir, &verify::tiers("").unwrap(), &cancel).unwrap_err();

    assert_eq!(err, "cancelled");
    let left: Vec<_> = std::fs::read_dir(&results).unwrap().collect();
    assert!(left.is_empty(), "{left:?}");
}

fn xtask(root: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .env("XTASK_ROOT", root)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn cli_verify_runs_preflight_then_only_the_named_tier() {
    let dir = fixture("cli-verify");

    let (code, stdout, stderr) = xtask(&dir, &["verify", "t1"]);

    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("verify t1: skipped (not implemented until M1)"),
        "{stdout}"
    );
    assert!(!stdout.contains("verify t0"), "{stdout}");
}

#[test]
fn cli_verify_fails_before_any_tier_when_a_tool_is_missing() {
    let dir = fixture("cli-verify-missing");
    std::fs::remove_file(dir.join(".tools/vice-3.10/bin/vsid")).unwrap();

    let (code, stdout, stderr) = xtask(&dir, &["verify"]);

    assert_eq!(code, 1);
    assert!(stderr.contains("vsid"), "{stderr}");
    assert!(!stdout.contains("skipped"), "{stdout}");
}

#[test]
fn cli_verify_rejects_an_unknown_tier_with_usage() {
    let (code, _, stderr) = xtask(&scratch("cli-unknown"), &["verify", "t9"]);

    assert_eq!(code, 2);
    assert!(
        stderr.contains("t9") && stderr.contains("usage"),
        "{stderr}"
    );
}

#[test]
fn cli_fit_is_a_stub_that_verify_does_not_call() {
    let dir = fixture("cli-fit");

    let (code, stdout, _) = xtask(&dir, &["fit", "--check"]);
    let (_, verify_out, _) = xtask(&dir, &["verify"]);

    assert_eq!(code, 0);
    assert_eq!(stdout, "fit: not implemented until M5\n");
    assert!(!verify_out.contains("fit"), "{verify_out}");
}
