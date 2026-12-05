//! Workspace checks run by `cargo xtask`.

pub mod determinism;
pub mod docs;
pub mod fit;
pub mod oracles;
pub mod params;
pub mod spread;
pub mod structure;
pub mod t0;
pub mod t1;
pub mod t2;
pub mod verify;

use std::path::Path;

/// Targets every core crate must build for: wasm (shipping) and a target without `std` (C2).
pub const CORE_TARGETS: [&str; 2] = ["wasm32-unknown-unknown", "thumbv7em-none-eabihf"];

fn read_toml(path: &Path) -> Result<toml::Table, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.parse().map_err(|e| format!("{}: {e}", path.display()))
}

fn workspace_members(root: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let manifest = read_toml(&root.join("Cargo.toml"))?;
    let members = manifest
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(|m| m.as_array())
        .ok_or("Cargo.toml: missing workspace.members")?;
    let mut paths = Vec::new();
    for member in members.iter().filter_map(|m| m.as_str()) {
        match member.strip_suffix("/*") {
            Some(dir) => {
                let entries =
                    std::fs::read_dir(root.join(dir)).map_err(|e| format!("{dir}: {e}"))?;
                let mut dirs: Vec<_> = entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.join("Cargo.toml").is_file())
                    .collect();
                dirs.sort();
                paths.extend(dirs);
            }
            None => paths.push(root.join(member)),
        }
    }
    Ok(paths)
}

/// Checks the `rust-toolchain.toml` pin and that every crate uses the workspace edition 2024.
pub fn check_toolchain(root: &Path) -> Result<(), String> {
    let pin = read_toml(&root.join("rust-toolchain.toml"))?;
    let toolchain = pin
        .get("toolchain")
        .ok_or("rust-toolchain.toml: missing [toolchain]")?;
    if toolchain.get("channel").and_then(|c| c.as_str()) != Some("stable") {
        return Err("rust-toolchain.toml: channel must be \"stable\"".into());
    }
    let targets: Vec<&str> = toolchain
        .get("targets")
        .and_then(|t| t.as_array())
        .map(|t| t.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    for target in CORE_TARGETS {
        if !targets.contains(&target) {
            return Err(format!("rust-toolchain.toml: missing target {target}"));
        }
    }
    let workspace = read_toml(&root.join("Cargo.toml"))?;
    let edition = workspace
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("edition"))
        .and_then(|e| e.as_str());
    if edition != Some("2024") {
        return Err("Cargo.toml: workspace.package.edition must be \"2024\"".into());
    }
    for member in workspace_members(root)? {
        let manifest = read_toml(&member.join("Cargo.toml"))?;
        let inherits = manifest
            .get("package")
            .and_then(|p| p.get("edition"))
            .and_then(|e| e.get("workspace"))
            .and_then(|w| w.as_bool());
        if inherits != Some(true) {
            return Err(format!(
                "{}: edition must be `edition.workspace = true`",
                member.display()
            ));
        }
    }
    Ok(())
}

/// The platform-independent crates (spec §2.1); everything platform-specific lives in the adapters.
pub const CORE_CRATES: [&str; 5] = [
    "sidra-cpu",
    "sidra-sid",
    "sidra-sidfile",
    "sidra-machine",
    "sidra-player",
];

fn cargo(root: &Path, args: &[&str]) -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = std::process::Command::new(cargo)
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo {}: {e}", args.join(" ")))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "cargo {} failed:\n{}{}",
            args.join(" "),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

/// Builds the core crates for every core target, proving they are `no_std` and platform-free (C2).
pub fn check_core(root: &Path) -> Result<(), String> {
    for target in CORE_TARGETS {
        let mut args = vec!["build", "--quiet", "--target", target];
        for krate in CORE_CRATES {
            args.extend(["--package", krate]);
        }
        cargo(root, &args)?;
    }
    Ok(())
}

/// The license every sidra crate is distributed under (L3).
pub const LICENSE: &str = "MIT OR Apache-2.0";

fn declared_license(manifest: &toml::Table, workspace: &toml::Table) -> Option<String> {
    let license = manifest.get("package")?.get("license")?;
    if license.get("workspace").and_then(|w| w.as_bool()) == Some(true) {
        workspace
            .get("workspace")?
            .get("package")?
            .get("license")?
            .as_str()
            .map(str::to_owned)
    } else {
        license.as_str().map(str::to_owned)
    }
}

/// Checks that every crate in the workspace at `root` is `MIT OR Apache-2.0` and that every
/// dependency license is on the `deny.toml` allow-list (L3, E3).
pub fn check_licenses(root: &Path) -> Result<(), String> {
    let workspace = read_toml(&root.join("Cargo.toml"))?;
    for member in workspace_members(root)? {
        let manifest = read_toml(&member.join("Cargo.toml"))?;
        if declared_license(&manifest, &workspace).as_deref() != Some(LICENSE) {
            return Err(format!("{}: license must be {LICENSE}", member.display()));
        }
    }
    let policy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../deny.toml");
    let manifest = root.join("Cargo.toml");
    cargo(
        root,
        &[
            "deny",
            "--log-level",
            "error",
            "--manifest-path",
            &manifest.to_string_lossy(),
            "--config",
            &policy.to_string_lossy(),
            "check",
            "licenses",
        ],
    )
}

/// Runs fmt, clippy and core-crate coverage on the workspace at `root` (U3).
/// Each failure message starts with the failing stage: `fmt`, `clippy` or `coverage`.
pub fn check_quality(root: &Path, core: &[&str]) -> Result<(), String> {
    cargo(root, &["fmt", "--all", "--check"]).map_err(|e| format!("fmt: {e}"))?;
    cargo(
        root,
        &[
            "clippy",
            "--quiet",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )
    .map_err(|e| format!("clippy: {e}"))?;
    let mut coverage = vec![
        "llvm-cov",
        "--quiet",
        "--summary-only",
        "--fail-under-lines",
        "100",
        "--fail-under-regions",
        "100",
    ];
    for krate in core {
        coverage.extend(["--package", krate]);
    }
    match cargo(root, &coverage) {
        // Core crates without a single function: vacuously 100 % covered.
        Err(e) if e.contains("no coverage data found") => Ok(()),
        result => result.map_err(|e| format!("coverage: {e}")),
    }
}
