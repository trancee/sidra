//! The config file and precedence (spec §3.14): `$XDG_CONFIG_HOME/sidra/config.toml`, falling
//! back to `~/.config/sidra/config.toml`; flags, then environment, then config, then defaults.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;
use common::scratch;

/// Runs `sidra` in `dir` with only the given environment of `SIDRA_ROMS`, `XDG_CONFIG_HOME`
/// and `HOME`.
fn sidra(dir: &Path, args: &[&str], env: &[(&str, &Path)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sidra"));
    command
        .current_dir(dir)
        .args(args)
        .env_remove("SIDRA_ROMS")
        .env_remove("SIDRA_SONGLENGTHS")
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", dir.join("no-home"));
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().unwrap()
}

/// Renders the scratch tune for 10 ms to `out.wav`.
fn render(dir: &Path, extra: &[&str], env: &[(&str, &Path)]) -> Output {
    let args = [
        &["render", "saw.sid", "-o", "out.wav", "--duration", "0.01"][..],
        extra,
    ]
    .concat();
    sidra(dir, &args, env)
}

/// Writes `text` as `config.toml` under `base/sidra` and returns `base`.
fn config(base: &Path, text: &str) -> PathBuf {
    std::fs::create_dir_all(base.join("sidra")).unwrap();
    std::fs::write(base.join("sidra/config.toml"), text).unwrap();
    base.to_path_buf()
}

fn roms_at(path: &Path) -> String {
    format!("version = 1\nroms = '{}'\n", path.display())
}

#[test]
fn the_rom_directory_is_the_flag_then_sidra_roms_then_the_config_then_files_rom() {
    let dir = scratch("config-roms");
    let good = dir.as_path();
    let bad = dir.join("missing");
    let good_config = config(&dir.join("good-config"), &roms_at(good));
    let bad_config = config(&dir.join("bad-config"), &roms_at(&bad));
    let xdg = "XDG_CONFIG_HOME";
    let flag = |roms: &Path| ["--roms".to_string(), roms.display().to_string()];
    let code = |extra: &[String], env: &[(&str, &Path)]| {
        let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
        render(&dir, &extra, env).status.code()
    };

    assert_eq!(
        code(&flag(good), &[("SIDRA_ROMS", &bad), (xdg, &bad_config)]),
        Some(0)
    );
    assert_eq!(code(&flag(&bad), &[("SIDRA_ROMS", good)]), Some(3));
    assert_eq!(
        code(&[], &[("SIDRA_ROMS", good), (xdg, &bad_config)]),
        Some(0)
    );
    assert_eq!(
        code(&[], &[("SIDRA_ROMS", &bad), (xdg, &good_config)]),
        Some(3)
    );
    assert_eq!(code(&[], &[(xdg, &good_config)]), Some(0));
    assert_eq!(code(&[], &[(xdg, &dir)]), Some(3));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    copy_roms(good, &dir.join("files/ROM"));
    assert_eq!(code(&[], &[(xdg, &dir)]), Some(0));
    assert_eq!(code(&[], &[(xdg, &bad_config)]), Some(3));

    let tune = dir.join("saw.sid");
    let dump = ["dump", tune.to_str().unwrap(), "--duration", "0.01"];
    std::fs::remove_dir_all(dir.join("files")).unwrap();
    assert_eq!(
        sidra(&dir, &dump, &[(xdg, &good_config)]).status.code(),
        Some(0)
    );
}

fn copy_roms(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for name in [
        "basic.901226-01.bin",
        "kernal.901227-03.bin",
        "characters.901225-01.bin",
    ] {
        std::fs::copy(from.join(name), to.join(name)).unwrap();
    }
}

#[test]
fn the_config_is_under_xdg_config_home_and_falls_back_to_home_dot_config() {
    let dir = scratch("config-location");
    let home = dir.join("home");
    config(&home.join(".config"), &roms_at(&dir));
    let other = config(&dir.join("other"), &roms_at(&dir.join("missing")));
    let empty = dir.join("empty");
    let code = |env: &[(&str, &Path)]| render(&dir, &[], env).status.code();

    assert_eq!(code(&[("HOME", &home)]), Some(0));
    assert_eq!(
        code(&[("HOME", &home), ("XDG_CONFIG_HOME", Path::new(""))]),
        Some(0)
    );
    assert_eq!(
        code(&[("HOME", &home), ("XDG_CONFIG_HOME", &other)]),
        Some(3)
    );
    assert_eq!(
        code(&[("HOME", &home), ("XDG_CONFIG_HOME", &empty)]),
        Some(3)
    );
}

#[test]
fn a_relative_roms_path_is_from_the_config_directory_and_a_leading_tilde_is_home() {
    let dir = scratch("config-paths");
    let home = dir.join("home");
    copy_roms(&dir, &dir.join("xdg/sidra/roms"));
    copy_roms(&dir, &home.join("roms"));
    let code = |text: &str| {
        let xdg = config(&dir.join("xdg"), text);
        render(&dir, &[], &[("XDG_CONFIG_HOME", &xdg), ("HOME", &home)])
            .status
            .code()
    };

    assert_eq!(code("version = 1\nroms = 'roms'\n"), Some(0));
    assert_eq!(code("version = 1\nroms = '~/roms'\n"), Some(0));
    assert_eq!(code("version = 1\nroms = '~'\n"), Some(3));
    copy_roms(&dir, &home);
    assert_eq!(code("version = 1\nroms = '~'\n"), Some(0));
    assert_eq!(code("version = 1\nroms = '~roms'\n"), Some(3));
}

#[test]
fn the_config_sets_the_rate_and_presets_and_flags_override_them() {
    let dir = scratch("config-defaults");
    let run = |text: &str, extra: &[&str]| {
        let xdg = config(
            &dir.join("xdg"),
            &format!("version = 1\nroms = '../..'\n{text}"),
        );
        render(&dir, extra, &[("XDG_CONFIG_HOME", &xdg)])
    };
    let rate = |text: &str, extra: &[&str]| {
        let output = run(text, extra);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        hound::WavReader::open(dir.join("out.wav"))
            .unwrap()
            .spec()
            .sample_rate
    };

    assert_eq!(rate("", &[]), 48_000);
    assert_eq!(rate("rate = 44100\n", &[]), 44_100);
    assert_eq!(rate("rate = 44100\n", &["--rate", "22050"]), 22_050);
    let code = |text: &str, extra: &[&str]| run(text, extra).status.code();
    assert_eq!(
        code("filter = 'default'\ncombined = 'average'\n", &[]),
        Some(0)
    );
    assert_eq!(code("filter = 'dark'\n", &[]), Some(2));
    assert_eq!(code("filter = 'dark'\n", &["--filter", "default"]), Some(0));
    assert_eq!(code("combined = 'strong'\n", &[]), Some(2));
    assert_eq!(
        code("combined = 'strong'\n", &["--combined", "1=average"]),
        Some(0)
    );
}

#[test]
fn a_config_that_is_malformed_unknown_or_out_of_range_is_a_usage_error_naming_file_and_key() {
    let dir = scratch("config-invalid");
    let path = dir.join("xdg/sidra/config.toml");
    let mut oversized = b"version = 1\n".to_vec();
    oversized.resize(64 * 1024 + 1, b'\n');
    let cases: &[(&[u8], &str)] = &[
        (b"version = ", "TOML"),
        (b"version = 1\n[roms", "TOML"),
        (b"rate = 48000\n", "version"),
        (b"version = 2\n", "version = 2"),
        (b"version = '1'\n", "version"),
        (b"version = 1\nfidelity = 'fast'\n", "fidelity"),
        (b"version = 1\nrate = 'fast'\n", "rate"),
        (b"version = 1\nrate = 7999\n", "rate"),
        (b"version = 1\nrate = 96001\n", "rate"),
        (b"version = 1\nroms = 5\n", "roms"),
        (b"version = 1\nfilter = 'muddy'\n", "filter"),
        (b"version = 1\ncombined = 1\n", "combined"),
        (b"version = 1\ndevice = 0\n", "device"),
        (b"version = 1\ndevice = true\n", "device"),
        (b"version = 1\n# \xFF\n", "UTF-8"),
        (&oversized, "64 KiB"),
    ];
    for &(text, key) in cases {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let roms = ["--roms", dir.to_str().unwrap()];
        let output = render(&dir, &roms, &[("XDG_CONFIG_HOME", &dir.join("xdg"))]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let text = String::from_utf8_lossy(text);
        assert_eq!(output.status.code(), Some(2), "{text:?}: {stderr}");
        assert!(
            stderr.contains(path.to_str().unwrap()),
            "{text:?}: {stderr}"
        );
        assert!(stderr.contains(key), "{text:?}: {stderr}");
    }
    for text in [
        "version = 1\ndevice = 'Speakers'\n",
        "version = 1\ndevice = 2\n",
    ] {
        std::fs::write(&path, text).unwrap();
        let roms = ["--roms", dir.to_str().unwrap()];
        let output = render(&dir, &roms, &[("XDG_CONFIG_HOME", &dir.join("xdg"))]);
        assert_eq!(output.status.code(), Some(0), "{text:?}");
    }
    let mut largest = b"version = 1\n".to_vec();
    largest.resize(64 * 1024, b'\n');
    std::fs::write(&path, largest).unwrap();
    let roms = ["--roms", dir.to_str().unwrap()];
    let output = render(&dir, &roms, &[("XDG_CONFIG_HOME", &dir.join("xdg"))]);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn an_unreadable_config_is_a_usage_error_and_no_home_means_no_config() {
    let dir = scratch("config-unreadable");
    let roms = ["--roms", dir.to_str().unwrap()];
    let file = dir.join("saw.sid");
    std::fs::create_dir_all(dir.join("dir/sidra/config.toml")).unwrap();
    let tilde = config(&dir.join("tilde"), "version = 1\nroms = '~/roms'\n");
    let code = |env: &[(&str, &Path)]| render(&dir, &roms, env).status.code();
    let empty = Path::new("");

    assert_eq!(code(&[("XDG_CONFIG_HOME", &file)]), Some(2));
    assert_eq!(code(&[("XDG_CONFIG_HOME", &dir.join("dir"))]), Some(2));
    assert_eq!(code(&[("HOME", empty)]), Some(0));
    let output = render(&dir, &[], &[("XDG_CONFIG_HOME", &tilde), ("HOME", empty)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("$HOME"));
}
