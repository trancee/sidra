//! `cargo xtask <command>`: workspace checks (spec §2.1, §4.7).

use std::path::Path;
use std::process::ExitCode;

type Check = fn(&Path) -> Result<(), String>;

const USAGE: &str = "usage: cargo xtask <check-toolchain|check-core|check-licenses|check>";

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace");
    let checks: &[(&str, Check)] = &[
        ("check-toolchain", xtask::check_toolchain),
        ("check-core", xtask::check_core),
        ("check-licenses", xtask::check_licenses),
    ];
    let command = std::env::args().nth(1).unwrap_or_default();
    let selected: Vec<_> = checks
        .iter()
        .filter(|(name, _)| command == "check" || command == *name)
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
