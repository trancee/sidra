//! `cargo xtask <command>`: workspace checks (spec §2.1, §4.7).

use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

type Check = fn(&Path) -> Result<(), String>;

const USAGE: &str = "usage: cargo xtask <check-toolchain|check-core|check-licenses|check|quality|oracles|spread <rerun|record|check>>";

fn quality(root: &Path) -> Result<(), String> {
    xtask::check_quality(root, &xtask::CORE_CRATES)
}

static CANCEL: AtomicBool = AtomicBool::new(false);

fn spread(root: &Path) -> Result<(), String> {
    ctrlc::set_handler(|| CANCEL.store(true, Ordering::SeqCst)).map_err(|e| e.to_string())?;
    let mode = std::env::args().nth(2).unwrap_or_default();
    xtask::spread::command(root, &mode, &CANCEL)
}

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace");
    let checks: &[(&str, Check)] = &[
        ("check-toolchain", xtask::check_toolchain),
        ("check-core", xtask::check_core),
        ("check-licenses", xtask::check_licenses),
        ("quality", quality),
        ("oracles", xtask::oracles::install),
        ("spread", spread),
    ];
    let command = std::env::args().nth(1).unwrap_or_default();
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
