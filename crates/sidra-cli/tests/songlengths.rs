//! `render` song lengths (spec §3.12): `--duration`, the tune's v5 table, then
//! `Songlengths.md5` from `--songlengths`, `$SIDRA_SONGLENGTHS`, the config's `songlengths`, or
//! `DOCUMENTS/Songlengths.md5` above the tune; else 3:00 with a warning.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::scratch;

/// Runs `sidra render` on `tune` to `out.wav` in `dir`, isolated from the user's environment.
fn render(dir: &Path, tune: &Path, extra: &[&str], env: &[(&str, &Path)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sidra"));
    command
        .current_dir(dir)
        .args([
            "render",
            tune.to_str().unwrap(),
            "-o",
            "out.wav",
            "--roms",
            ".",
        ])
        .args(extra)
        .env_remove("SIDRA_ROMS")
        .env_remove("SIDRA_SONGLENGTHS")
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", dir.join("no-home"));
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().unwrap()
}

/// The frames in `dir/out.wav`.
fn frames(output: &Output, dir: &Path) -> u32 {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    hound::WavReader::open(dir.join("out.wav"))
        .unwrap()
        .duration()
}

/// Writes a database at `path` giving `tune` the length `length`.
fn database(path: &Path, tune: &Path, length: &str) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let key: String = sidra_sidfile::md5(&std::fs::read(tune).unwrap())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    std::fs::write(path, format!("[Database]\n; saw\n{key}={length}\n")).unwrap();
    path.to_path_buf()
}

/// The scratch tune moved to `C64Music/MUSICIANS/saw.sid`.
fn hvsc(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    let tune = dir.join("C64Music/MUSICIANS/saw.sid");
    std::fs::create_dir_all(tune.parent().unwrap()).unwrap();
    std::fs::rename(dir.join("saw.sid"), &tune).unwrap();
    (dir, tune)
}

#[test]
fn the_database_comes_from_the_flag_then_the_environment_then_the_config_then_above_the_tune() {
    let (dir, tune) = hvsc("songlengths-search");
    let flag = database(&dir.join("flag.md5"), &tune, "0:00.2");
    let env = database(&dir.join("env.md5"), &tune, "0:00.3");
    database(&dir.join("xdg/sidra/songs.md5"), &tune, "0:00.4");
    std::fs::write(
        dir.join("xdg/sidra/config.toml"),
        "version = 1\nsonglengths = \"songs.md5\"\n",
    )
    .unwrap();
    database(
        &dir.join("C64Music/DOCUMENTS/Songlengths.md5"),
        &tune,
        "0:00.5",
    );
    let xdg = dir.join("xdg");
    let flag_args = ["--songlengths", flag.to_str().unwrap()];
    let with_config = [("XDG_CONFIG_HOME", xdg.as_path())];
    let with_env = [
        ("XDG_CONFIG_HOME", xdg.as_path()),
        ("SIDRA_SONGLENGTHS", env.as_path()),
    ];

    let rendered =
        |extra: &[&str], env: &[(&str, &Path)]| frames(&render(&dir, &tune, extra, env), &dir);
    assert_eq!(rendered(&flag_args, &with_env), 9_600);
    assert_eq!(rendered(&[], &with_env), 14_400);
    assert_eq!(rendered(&[], &with_config), 19_200);
    assert_eq!(rendered(&[], &[]), 24_000);
    assert_eq!(rendered(&["--duration", "0.1"], &with_env), 4_800);
}

#[test]
fn a_named_database_that_is_missing_or_invalid_and_an_invalid_found_one_exit_with_invalid_input() {
    let (dir, tune) = hvsc("songlengths-invalid");
    let bad = dir.join("bad.md5");
    std::fs::write(&bad, "[Database]\nnot an entry\n").unwrap();
    let missing = dir.join("missing.md5");
    let found = dir.join("C64Music/DOCUMENTS/Songlengths.md5");

    for (args, env, path, line) in [
        (
            vec!["--songlengths", missing.to_str().unwrap()],
            vec![],
            &missing,
            "",
        ),
        (
            vec![],
            vec![("SIDRA_SONGLENGTHS", bad.as_path())],
            &bad,
            "line 2",
        ),
    ] {
        let output = render(&dir, &tune, &args, &env);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{stderr}");
        assert!(
            stderr.contains(&*path.to_string_lossy()) && stderr.contains(line),
            "{stderr}"
        );
    }

    std::fs::create_dir_all(found.parent().unwrap()).unwrap();
    std::fs::write(&found, "Database\n").unwrap();
    let output = render(&dir, &tune, &[], &[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains(&*found.to_string_lossy()) && stderr.contains("line 1"),
        "{stderr}"
    );
}

#[test]
fn a_length_ends_on_the_sample_nearest_its_last_cycle() {
    let (dir, tune) = hvsc("songlengths-exact");
    // PAL 5 ms is 4926 cycles, 220.49 frames at 44.1 kHz; 5 ms × 44.1 kHz rounds to 221.
    let output = render(
        &dir,
        &tune,
        &["--duration", "0.005", "--rate", "44100"],
        &[],
    );
    assert_eq!(frames(&output, &dir), 220);
}
