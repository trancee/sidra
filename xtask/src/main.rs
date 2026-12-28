//! `cargo xtask <command>`: workspace checks (spec §2.1, §4.7).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

type Check = fn(&Path) -> Result<(), String>;

const USAGE: &str = "usage: cargo xtask <check-toolchain|check-core|check-licenses|check-determinism|check-structure|check|quality|oracles|spread <rerun|record|check>|verify [t0|t1|t2|browser]|params --provisional|fit [--score] [--check|--record]|fit-capture>";

fn quality(root: &Path) -> Result<(), String> {
    xtask::check_quality(root, &xtask::CORE_CRATES)
}

static CANCEL: AtomicBool = AtomicBool::new(false);

fn spread(root: &Path) -> Result<(), String> {
    ctrlc::set_handler(|| CANCEL.store(true, Ordering::SeqCst)).map_err(|e| e.to_string())?;
    let mode = std::env::args().nth(2).unwrap_or_default();
    xtask::spread::command(root, &mode, &CANCEL)
}

/// `verify [tier]`: preflight, then the selected tiers (spec §4.7). Exit 2 on an unknown tier.
fn verify(root: &Path) -> ExitCode {
    let arg = std::env::args().nth(2).unwrap_or_default();
    let tiers = match xtask::verify::tiers(&arg) {
        Ok(tiers) => tiers,
        Err(err) => {
            eprintln!("verify: {err}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Err(err) = ctrlc::set_handler(|| CANCEL.store(true, Ordering::SeqCst)) {
        eprintln!("verify: {err}");
        return ExitCode::FAILURE;
    }
    let result =
        xtask::verify::preflight(root).and_then(|()| xtask::verify::run(root, &tiers, &CANCEL));
    match result {
        Ok(report) => {
            for line in report {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("verify: {err}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    // XTASK_ROOT points the commands at another workspace (used by the tests).
    let root: PathBuf = match std::env::var_os("XTASK_ROOT") {
        Some(dir) => dir.into(),
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives in the workspace")
            .to_path_buf(),
    };
    let root = root.as_path();
    let checks: &[(&str, Check)] = &[
        ("check-toolchain", xtask::check_toolchain),
        ("check-core", xtask::check_core),
        ("check-licenses", xtask::check_licenses),
        ("check-determinism", xtask::determinism::check_determinism),
        ("check-structure", xtask::structure::check_structure),
        ("quality", quality),
        ("oracles", xtask::oracles::install),
        ("spread", spread),
    ];
    let command = std::env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "verify" => return verify(root),
        "params" if std::env::args().nth(2).as_deref() == Some("--provisional") => {
            for line in xtask::params::provisional() {
                println!("{line}");
            }
            return ExitCode::SUCCESS;
        }
        "fit-capture" => {
            return match xtask::fit::capture_all(root) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("fit-capture: {err}");
                    ExitCode::FAILURE
                }
            };
        }
        "fit" => {
            let flags: Vec<_> = std::env::args().skip(2).collect();
            let flags: Vec<_> = flags.iter().map(String::as_str).collect();
            let mode = match flags[..] {
                [] => xtask::fit::Mode::Fit,
                ["--check"] => xtask::fit::Mode::Check,
                ["--score"] => xtask::fit::Mode::Score,
                ["--score", "--check"] => xtask::fit::Mode::ScoreCheck,
                ["--score", "--record"] => xtask::fit::Mode::ScoreRecord,
                _ => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            };
            if let Err(err) = xtask::fit::load_targets(root) {
                eprintln!("{err}");
                return ExitCode::FAILURE;
            }
            // The fit simulates billions of cycles: hand over to an optimised build.
            if cfg!(debug_assertions) {
                let status = std::process::Command::new(env!("CARGO"))
                    .args(["run", "--quiet", "--release", "--package", "xtask", "--"])
                    .args(std::env::args().skip(1))
                    .current_dir(env!("CARGO_MANIFEST_DIR"))
                    .status();
                return match status {
                    Ok(s) if s.success() => ExitCode::SUCCESS,
                    Ok(s) => ExitCode::from(u8::try_from(s.code().unwrap_or(1)).unwrap_or(1)),
                    Err(err) => {
                        eprintln!("fit: {err}");
                        ExitCode::FAILURE
                    }
                };
            }
            if let Err(err) = ctrlc::set_handler(|| CANCEL.store(true, Ordering::SeqCst)) {
                eprintln!("fit: {err}");
                return ExitCode::FAILURE;
            }
            return match xtask::fit::run(root, mode, &CANCEL) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            };
        }
        _ => {}
    }
    let selected: Vec<_> = checks
        .iter()
        .filter(|(name, _)| command == *name || (command == "check" && name.starts_with("check-")))
        .collect();
    if selected.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    for (name, check) in selected {
        if let Err(err) = check(root) {
            eprintln!("{name}: {err}");
            return ExitCode::FAILURE;
        }
        println!("{name}: ok");
    }
    ExitCode::SUCCESS
}
