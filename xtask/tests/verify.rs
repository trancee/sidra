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

#[test]
fn preflight_rejects_an_exclusion_without_scope_or_dated_approval() {
    let exclude = |name: &str, reason: &str| {
        let dir = fixture(name);
        let suites = dir.join("verification/suites.toml");
        let body = std::fs::read_to_string(&suites).unwrap().replace(
            "committed = true\n",
            &format!("committed = true\nexcluded = {{ \"t\" = \"{reason}\" }}\n"),
        );
        write(&suites, &body);
        verify::preflight(&dir)
    };
    exclude("exclusion-scope", "out of scope: needs disk").unwrap();
    exclude(
        "exclusion-approved",
        "exemption: corrupt (user-approved 2026-12-02)",
    )
    .unwrap();
    for (name, reason) in [
        ("exclusion-unapproved", "exemption: corrupt"),
        ("exclusion-undated", "exemption: corrupt (user-approved)"),
        (
            "exclusion-month",
            "exemption: corrupt (user-approved Dec 2026)",
        ),
        (
            "exclusion-slashes",
            "exemption: corrupt (user-approved 2026/12/02)",
        ),
        (
            "exclusion-letter",
            "exemption: corrupt (user-approved 2026-12-0x)",
        ),
        ("exclusion-bare", "flaky"),
    ] {
        let err = exclude(name, reason).unwrap_err();
        assert!(
            err.contains("dormann") && err.contains("\"t\""),
            "{reason}: {err}"
        );
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn every_pending_tier_reports_a_skip_with_the_milestone_that_fills_it_in() {
    let dir = scratch("tiers-all");
    let cancel = AtomicBool::new(false);

    let pending: Vec<_> = verify::TIERS
        .into_iter()
        .filter(|t| !["t0", "t1"].contains(&t.name))
        .collect();

    let report = verify::run(&dir, &pending, &cancel).unwrap();

    assert_eq!(
        report,
        [
            "verify t2: skipped (not implemented until M5)",
            "verify browser: skipped (not implemented until M9)",
        ]
    );
}

#[test]
fn a_single_tier_runs_alone_and_records_its_result() {
    let dir = scratch("tiers-one");
    write(&dir.join(".cache/verify/t0.part"), "left by a killed run");
    let cancel = AtomicBool::new(false);

    let report = verify::run(&dir, &verify::tiers("t2").unwrap(), &cancel).unwrap();

    assert_eq!(report, ["verify t2: skipped (not implemented until M5)"]);
    let results = dir.join(".cache/verify");
    assert_eq!(
        std::fs::read_to_string(results.join("t2.txt")).unwrap(),
        "verify t2: skipped (not implemented until M5)\n"
    );
    assert!(!results.join("t1.txt").exists());
    assert!(!results.join("t0.part").exists());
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

    let (code, stdout, stderr) = xtask(&dir, &["verify", "t2"]);

    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("verify t2: skipped (not implemented until M5)"),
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
fn cli_fit_runs_only_when_asked_and_verify_does_not_call_it() {
    let dir = fixture("cli-fit");

    let (code, _, stderr) = xtask(&dir, &["fit", "--check"]);
    let (_, verify_out, _) = xtask(&dir, &["verify"]);

    assert_eq!(code, 1);
    assert!(stderr.contains("fit-targets.toml"), "{stderr}");
    assert!(!verify_out.contains("fit"), "{verify_out}");
}

#[test]
fn cli_fit_rejects_an_unknown_flag() {
    let (code, _, stderr) = xtask(&scratch("cli-fit-flag"), &["fit", "--chek"]);

    assert_eq!(code, 2);
    assert!(stderr.contains("usage"), "{stderr}");
}

/// A workspace holding the real T1 suites (Dormann, verified nestest) and `suites.toml`, edited
/// by `edit`. It has no ROMs or testprogs, so `suites.toml` drops the Lorenz and VICE suites
/// (see `tests/lorenz.rs` and `tests/vice.rs`).
fn t1_workspace(name: &str, edit: impl Fn(String) -> String) -> PathBuf {
    let dir = scratch(name);
    let mut suites = std::fs::read_to_string(root().join("verification/suites.toml")).unwrap();
    for section in ["lorenz", "vice-testprogs"] {
        let start = suites.find(&format!("[{section}]")).unwrap();
        // The section ends at the next header that is not one of its subtables.
        let end = suites[start..]
            .match_indices("\n[")
            .find(|(i, _)| !suites[start + i + 2..].starts_with(&format!("{section}.")))
            .map_or(suites.len(), |(i, _)| start + i + 1);
        suites.replace_range(start..end, "");
    }
    write(&dir.join("verification/suites.toml"), &edit(suites));
    let dormann = dir.join("verification/suites/dormann");
    std::fs::create_dir_all(&dormann).unwrap();
    for entry in std::fs::read_dir(root().join("verification/suites/dormann")).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, dormann.join(path.file_name().unwrap())).unwrap();
    }
    xtask::oracles::fetch_suites(&root()).unwrap();
    let nestest = dir.join(".cache/suites/nestest");
    std::fs::create_dir_all(&nestest).unwrap();
    for file in ["nestest.nes", "nestest.log", "nestest.txt"] {
        std::fs::copy(
            root().join(".cache/suites/nestest").join(file),
            nestest.join(file),
        )
        .unwrap();
    }
    dir
}

#[test]
fn t1_reports_every_suite_and_the_excluded_one() {
    let dir = t1_workspace("t1-pass", |s| s);
    let cancel = AtomicBool::new(false);

    let report = verify::run(&dir, &verify::tiers("t1").unwrap(), &cancel).unwrap();

    let expected = [
        "verify t1: dormann 6502_functional_test: pass",
        "verify t1: dormann 6502_decimal_test: pass",
        "verify t1: dormann 6502_interrupt_test: pass (NMOS: stops at $075C; passes with $075C, $06F3 skipped)",
        "verify t1: dormann 65C02_extended_opcodes_test: excluded (out of scope: 65C02 only; the 6510 is NMOS)",
        "verify t1: nestest: pass (8991 steps)",
    ];
    assert_eq!(report, expected);
    assert_eq!(
        std::fs::read_to_string(dir.join(".cache/verify/t1.txt")).unwrap(),
        expected.join("\n") + "\n"
    );
}

#[test]
fn t1_fails_when_any_suite_fails_and_still_records_every_result() {
    let dir = t1_workspace("t1-fail", |s| {
        s.replace(
            "nmos_traps = { \"6502_interrupt_test\" = [0x075C, 0x06F3] }",
            "",
        )
    });
    let cancel = AtomicBool::new(false);

    let err = verify::run(&dir, &verify::tiers("t1").unwrap(), &cancel).unwrap_err();

    let failure = "verify t1: dormann 6502_interrupt_test: fail at $075C";
    assert!(err.contains(failure), "{err}");
    assert!(err.contains("6502_functional_test: pass"), "{err}");
    let recorded = std::fs::read_to_string(dir.join(".cache/verify/t1.txt")).unwrap();
    assert!(recorded.contains(failure), "{recorded}");
}

#[test]
fn t1_fails_when_nestest_fails() {
    let dir = t1_workspace("t1-nestest", |s| s);
    let log = dir.join(".cache/suites/nestest/nestest.log");
    let text = std::fs::read_to_string(&log).unwrap();
    std::fs::write(
        &log,
        text.replacen("A:00 X:00 Y:00 P:24 SP:FD", "A:01 X:00 Y:00 P:24 SP:FD", 1),
    )
    .unwrap();
    let cancel = AtomicBool::new(false);

    let err = verify::run(&dir, &verify::tiers("t1").unwrap(), &cancel).unwrap_err();

    assert!(
        err.contains("verify t1: nestest: nestest nestest.log: SHA-256 mismatch"),
        "{err}"
    );
    assert!(err.contains("6502_functional_test: pass"), "{err}");
}

#[test]
fn t1_fails_when_the_nmos_trap_is_not_hit() {
    let dir = t1_workspace("t1-nmos", |s| {
        s.replace("[0x075C, 0x06F3]", "[0x06F3, 0x075C]")
    });
    let cancel = AtomicBool::new(false);

    let err = verify::run(&dir, &verify::tiers("t1").unwrap(), &cancel).unwrap_err();

    assert!(
        err.contains("6502_interrupt_test: fail at $075C (expected the NMOS trap at $06F3)"),
        "{err}"
    );
}

#[test]
#[ignore = "needs files/ROM and vsid; builds the release CLI and runs vsid for minutes"]
fn t0_passes_on_every_single_sid_psid_of_the_corpus() {
    let cancel = AtomicBool::new(false);

    let report = verify::run(&root(), &verify::tiers("t0").unwrap(), &cancel);

    let report = report.unwrap_or_else(|e| panic!("{e}"));
    assert!(
        report
            .iter()
            .any(|l| l.starts_with("verify t0: Ikari_Union.sid #1: ok")),
        "{report:#?}"
    );
}
