//! Structural checks on the core crates (spec §3.10) and on the fit-oracle harness's
//! clean-room boundary (ADR 0001).

use std::path::{Path, PathBuf};

use crate::determinism::rust_files;

/// The filter's per-cycle step; its tables are built in submodules from `sidra_sid::math`.
const FILTER_STEP: &str = "sidra-sid/src/filter.rs";

/// The fit-oracle harness, which may reach reSIDfp only through its public chip API.
const HARNESS: &str = "scripts/fit-oracle/fit-oracle.cpp";
/// The reSIDfp headers declaring that API; every other quoted include is internal.
const PUBLIC_HEADERS: [&str; 2] = ["SID.h", "siddefs-fp.h"];
/// Names that would tie a sidra crate to the oracle harness or library.
const ORACLE_NAMES: [&str; 3] = ["residfp", "fit-oracle", "fit_oracle"];

/// Whether `source` uses the `dyn` keyword.
fn has_trait_object(source: &str) -> bool {
    source.match_indices("dyn ").any(|(i, _)| {
        !source[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

/// Rejects trait objects in the core crates under `root/crates/`, and `math::` calls in the
/// filter's per-cycle step: it runs on table lookups and arithmetic alone.
pub fn check_structure(root: &Path) -> Result<(), String> {
    let mut files: Vec<PathBuf> = Vec::new();
    for krate in crate::CORE_CRATES {
        rust_files(&root.join("crates").join(krate).join("src"), &mut files);
    }
    for file in files {
        let source =
            std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if has_trait_object(&source) {
            return Err(format!(
                "{}: `dyn` trait objects are banned in the core",
                file.display()
            ));
        }
        if file.ends_with(FILTER_STEP) && source.contains("math::") {
            return Err(format!(
                "{}: `math::` in the per-cycle filter step; build a table at construction",
                file.display()
            ));
        }
    }
    check_fitted(root)?;
    check_harness(root)?;
    check_crates_unlinked(root)
}

/// Rejects a quoted `#include` in the harness other than the public reSIDfp headers; angle
/// includes are the standard library.
fn check_harness(root: &Path) -> Result<(), String> {
    let file = root.join(HARNESS);
    let Ok(source) = std::fs::read_to_string(&file) else {
        return Ok(());
    };
    for line in source.lines() {
        let Some(rest) = line.trim().strip_prefix("#include") else {
            continue;
        };
        let header = rest.trim();
        let quoted = header.trim_matches('"');
        if header.starts_with('"') && !PUBLIC_HEADERS.contains(&quoted) {
            return Err(format!(
                "{}: includes reSIDfp internal header `{quoted}`; only {PUBLIC_HEADERS:?} are public",
                file.display()
            ));
        }
    }
    Ok(())
}

/// Rejects any file under `crates/` that names the oracle harness or library: they are never
/// linked into sidra (ADR 0001).
/// `fitted.rs` is regenerated only by `cargo xtask fit` (E6): its body must still match the
/// hash in its header.
fn check_fitted(root: &Path) -> Result<(), String> {
    let path = root.join(crate::fit::render::FITTED_RS);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            crate::fit::render::verify(&text).map_err(|e| format!("{}: {e}", path.display()))
        }
        Err(_) => Ok(()),
    }
}

fn check_crates_unlinked(root: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    all_files(&root.join("crates"), &mut files);
    for file in files {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        if let Some(name) = ORACLE_NAMES.iter().find(|n| source.contains(*n)) {
            return Err(format!(
                "{}: names `{name}`; the fit oracle is never part of sidra",
                file.display()
            ));
        }
    }
    Ok(())
}

fn all_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                all_files(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}
