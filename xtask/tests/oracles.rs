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

/// Slow (downloads and builds sidplayfp) and needs the local ROMs and tunes:
/// `cargo test -p xtask --test oracles -- --ignored`
#[test]
#[ignore = "builds sidplayfp from source; needs files/ROM and files/*.sid"]
fn clean_install_builds_sidplayfp_and_runs_the_pinned_render() {
    let fake = scratch("install-clean");
    std::fs::create_dir_all(fake.join("verification")).unwrap();
    std::fs::copy(
        root().join("verification/oracles.toml"),
        fake.join("verification/oracles.toml"),
    )
    .unwrap();
    std::os::unix::fs::symlink(root().join("files"), fake.join("files")).unwrap();

    oracles::install(&fake).unwrap();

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
