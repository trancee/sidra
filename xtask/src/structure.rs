//! Structural checks on the core crates (spec §3.10).

use std::path::{Path, PathBuf};

use crate::determinism::rust_files;

/// The filter's per-cycle step; its tables are built in submodules from `sidra_sid::math`.
const FILTER_STEP: &str = "sidra-sid/src/filter.rs";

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
    Ok(())
}
