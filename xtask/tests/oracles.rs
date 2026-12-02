use std::path::{Path, PathBuf};
use xtask::oracles;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn oracles_toml_pins_the_t2_oracles_and_the_python_venv() {
    let pins = oracles::load(&root().join("verification/oracles.toml")).unwrap();

    assert_eq!(pins.sidplayfp.version, "2.16.2");
    assert_eq!(
        pins.sidplayfp.sha256,
        "887edcf2d8f9707a65e9ff9af3c33de18da85fcd9d7ac6f3ddc170f9588299a4"
    );
    assert_eq!(pins.libsidplayfp.version, "2.16.1");
    assert_eq!(
        pins.libsidplayfp.sha256,
        "ace0f73c2ef8645ab069ce1b298b10e31e36af7b5996109983b2b67ad60ff3ca"
    );
    assert_eq!(pins.python.interpreter, "python@3.13");
    assert_eq!(
        pins.python.packages,
        vec!["numpy==2.3.5".to_string(), "scipy==1.16.3".to_string()]
    );
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn abc_artifact(sha256: &str) -> oracles::Artifact {
    oracles::Artifact {
        name: "abc".into(),
        version: "1".into(),
        url: "https://example.invalid/abc".into(),
        sha256: sha256.into(),
    }
}

#[test]
fn artifact_with_the_pinned_sha256_verifies() {
    let file = scratch("verify-ok").join("abc");
    std::fs::write(&file, "abc").unwrap();
    // FIPS 180-2, appendix B.1
    let pinned = abc_artifact("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

    oracles::verify_artifact(&pinned, &file).unwrap();
}

#[test]
fn artifact_with_a_different_sha256_is_rejected() {
    let file = scratch("verify-tampered").join("abc");
    std::fs::write(&file, "abc").unwrap();
    let pinned = abc_artifact("0000000000000000000000000000000000000000000000000000000000000000");

    let err = oracles::verify_artifact(&pinned, &file).unwrap_err();

    assert!(
        err.contains("abc") && err.contains("SHA-256 mismatch"),
        "unexpected error: {err}"
    );
}

#[test]
fn install_rejects_a_tampered_tarball_before_building() {
    let fake = scratch("install-tampered");
    std::fs::create_dir_all(fake.join("verification")).unwrap();
    std::fs::copy(
        root().join("verification/oracles.toml"),
        fake.join("verification/oracles.toml"),
    )
    .unwrap();
    let src = fake.join(".tools/src");
    std::fs::create_dir_all(&src).unwrap();
    for tarball in ["libsidplayfp-2.16.1.tar.gz", "sidplayfp-2.16.2.tar.gz"] {
        std::fs::write(src.join(tarball), "tampered").unwrap();
    }

    let err = oracles::install(&fake).unwrap_err();

    assert!(err.contains("SHA-256 mismatch"), "unexpected error: {err}");
    assert!(!fake.join(".tools/sidplayfp-2.16.2").exists());
    assert!(!src.join("libsidplayfp-2.16.1").exists());
    assert!(!src.join("sidplayfp-2.16.2").exists());
}

/// Slow (downloads and builds sidplayfp and VICE; the first run also exports
/// the testprogs into the shared `.cache/`) and needs the local ROMs and tunes:
/// `cargo test -p xtask --test oracles -- --ignored`
#[test]
#[ignore = "builds sidplayfp and VICE from source; needs files/ROM and files/*.sid"]
fn clean_install_builds_the_oracles_and_runs_the_pinned_renders() {
    let fake = scratch("install-clean");
    std::fs::create_dir_all(fake.join("verification")).unwrap();
    std::fs::copy(
        root().join("verification/oracles.toml"),
        fake.join("verification/oracles.toml"),
    )
    .unwrap();
    std::fs::copy(
        root().join("verification/suites.toml"),
        fake.join("verification/suites.toml"),
    )
    .unwrap();
    std::os::unix::fs::symlink(root().join("files"), fake.join("files")).unwrap();
    std::fs::create_dir_all(root().join(".cache")).unwrap();
    std::os::unix::fs::symlink(root().join(".cache"), fake.join(".cache")).unwrap();

    oracles::install(&fake).unwrap();

    assert!(fake.join(".cache/vice-testprogs-r46460/CPU").is_dir());
    assert!(fake.join(".cache/suites/nestest/nestest.log").is_file());
    let vsid = fake.join(".tools/vice-3.10/bin/vsid");
    for (device, limit) in [("dump", "2000000"), ("wav", "1000000")] {
        let outputs: Vec<Vec<u8>> = (0..2)
            .map(|run| {
                let out = fake.join(format!("vsid-{run}.{device}"));
                // -limitcycles ends the run with exit code 1
                std::process::Command::new(&vsid)
                    .args(["-seed", "1", "-sounddev", device, "-soundarg"])
                    .arg(&out)
                    .args(["-tune", "1", "-limitcycles", limit])
                    .arg(fake.join("files/Cybernoid.sid"))
                    .output()
                    .unwrap();
                std::fs::read(&out).unwrap()
            })
            .collect();
        assert!(outputs[0].len() > 1000, "{device} output too short");
        assert!(
            outputs[0] == outputs[1],
            "{device} output differs across runs"
        );
    }

    let sidplayfp = fake.join(".tools/sidplayfp-2.16.2/bin/sidplayfp");
    let wav = fake.join("render.wav");
    // spec §4.2 pinned T2 render command
    let status = std::process::Command::new(&sidplayfp)
        .args([
            "--resid",
            "-mof",
            "-vpf",
            "--delay=0",
            "--fcurve=0.5",
            "--frange=0.5",
            "-cwa",
            "-f48000",
            "-p16",
            "-m",
            "-os",
            "-t60",
            "-fo0",
            "-q",
            "-o1",
        ])
        .arg(format!("-w{}", wav.display()))
        .arg(fake.join("files/Cybernoid.sid"))
        .env("XDG_CONFIG_HOME", fake.join(".tools/sidplayfp-config"))
        .status()
        .unwrap();
    assert!(status.success());
    // 60 s of 48 kHz 16-bit mono plus the 44-byte header
    assert_eq!(std::fs::metadata(&wav).unwrap().len(), 44 + 60 * 48_000 * 2);

    let linker = if cfg!(target_os = "macos") {
        ("otool", "-L")
    } else {
        ("ldd", "--")
    };
    let libs = std::process::Command::new(linker.0)
        .args([linker.1])
        .arg(&sidplayfp)
        .output()
        .unwrap();
    let libs = String::from_utf8_lossy(&libs.stdout);
    assert!(!libs.contains("libsidplayfp"), "dynamically linked: {libs}");
}

#[test]
fn oracles_toml_pins_vice_and_the_testprogs_subset() {
    let pins = oracles::load(&root().join("verification/oracles.toml")).unwrap();

    assert_eq!(pins.vice.version, "3.10");
    assert_eq!(
        pins.vice.sha256,
        "8e5bac18cbcb9f192380ad3ef881f8790f5b75c41d7b3da65d831985d864d6d1"
    );
    assert_eq!(pins.testprogs.revision, 46460);
    assert_eq!(
        pins.testprogs.paths,
        [
            "CPU",
            "CIA",
            "interrupts",
            "SID",
            "vsid",
            "testbench/x64sc-testlist.txt",
            "testbench/vsid-testlist.txt"
        ]
    );
    assert_eq!(
        pins.testprogs.tree_sha256,
        "2ebf312e3745dacea7133b6a1b8bd4910bdb0e1f2f2bd388a501bca99ff441ac"
    );
}

fn tiny_tree(name: &str) -> PathBuf {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join("a")).unwrap();
    std::fs::write(dir.join("a/x"), "abc").unwrap();
    std::fs::write(dir.join("b"), "").unwrap();
    dir
}

// `find . -type f | sed 's|^\./||' | LC_ALL=C sort | xargs shasum -a 256 | shasum -a 256`
const TINY_TREE_SHA256: &str = "05b025834d40760017562f6379409e115cc16e0327885fdc388140f5074a7732";

#[test]
fn tree_with_the_pinned_hash_verifies() {
    let dir = tiny_tree("tree-ok");

    oracles::verify_tree("tiny", TINY_TREE_SHA256, &dir).unwrap();
}

#[test]
fn tree_with_a_tampered_file_is_rejected() {
    let dir = tiny_tree("tree-tampered");
    std::fs::write(dir.join("b"), "tampered").unwrap();

    let err = oracles::verify_tree("tiny", TINY_TREE_SHA256, &dir).unwrap_err();

    assert!(
        err.contains("tiny") && err.contains("tree SHA-256 mismatch"),
        "unexpected error: {err}"
    );
}

#[test]
fn fetched_suite_with_a_tampered_file_is_rejected() {
    let fake = scratch("suite-tampered");
    std::fs::create_dir_all(fake.join("verification")).unwrap();
    std::fs::copy(
        root().join("verification/suites.toml"),
        fake.join("verification/suites.toml"),
    )
    .unwrap();
    let nestest = fake.join(".cache/suites/nestest");
    std::fs::create_dir_all(&nestest).unwrap();
    for file in ["nestest.nes", "nestest.log", "nestest.txt"] {
        std::fs::write(nestest.join(file), "tampered").unwrap();
    }

    let err = oracles::fetch_suites(&fake).unwrap_err();

    assert!(
        err.contains("nestest.nes") && err.contains("SHA-256 mismatch"),
        "unexpected error: {err}"
    );
}

#[test]
fn install_rejects_a_tampered_vice_tarball_before_building() {
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let fake = scratch("install-tampered-vice");
    std::fs::create_dir_all(fake.join("verification")).unwrap();
    let pins = std::fs::read_to_string(root().join("verification/oracles.toml"))
        .unwrap()
        .replace(
            "887edcf2d8f9707a65e9ff9af3c33de18da85fcd9d7ac6f3ddc170f9588299a4",
            ABC,
        )
        .replace(
            "ace0f73c2ef8645ab069ce1b298b10e31e36af7b5996109983b2b67ad60ff3ca",
            ABC,
        );
    std::fs::write(fake.join("verification/oracles.toml"), pins).unwrap();
    let src = fake.join(".tools/src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("libsidplayfp-2.16.1.tar.gz"), "abc").unwrap();
    std::fs::write(src.join("sidplayfp-2.16.2.tar.gz"), "abc").unwrap();
    std::fs::write(src.join("vice-3.10.tar.gz"), "tampered").unwrap();

    let err = oracles::install(&fake).unwrap_err();

    assert!(
        err.contains("vice 3.10") && err.contains("SHA-256 mismatch"),
        "unexpected error: {err}"
    );
    assert!(!fake.join(".tools/vice-3.10").exists());
    assert!(!fake.join(".tools/sidplayfp-2.16.2").exists());
    assert!(!src.join("vice-3.10").exists());
}

/// Needs a completed `cargo xtask oracles` in this repository.
#[test]
#[ignore = "needs a completed `cargo xtask oracles` in this repository"]
fn cached_rerun_makes_no_network_access() {
    let stubs = scratch("offline-stubs");
    let brew = std::process::Command::new("sh")
        .args(["-c", "command -v brew || true"])
        .output()
        .unwrap();
    let brew = String::from_utf8_lossy(&brew.stdout).trim().to_owned();
    let stub = |name: &str, body: &str| {
        let path = stubs.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
    };
    stub("curl", "echo \"network access: curl $*\" >&2; exit 97");
    stub("svn", "echo \"network access: svn $*\" >&2; exit 97");
    stub(
        "brew",
        &format!(
            "[ \"$1\" = install ] && {{ echo \"network access: brew $*\" >&2; exit 97; }}\nexec {brew} \"$@\""
        ),
    );
    let path = format!(
        "{}:{}",
        stubs.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("oracles")
        .env("PATH", path)
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "rerun failed: {stderr}");
    assert!(!stderr.contains("network access"), "{stderr}");
}
