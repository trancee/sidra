use std::path::{Path, PathBuf};
use xtask::structure;

/// A throwaway workspace holding the given `crates/`-relative source files.
fn fixture(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sidra-structure-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (path, source) in files {
        let path = dir.join("crates").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    dir
}

#[test]
fn the_workspace_passes() {
    structure::check_structure(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))).unwrap();
}

#[test]
fn a_trait_object_in_a_core_crate_is_rejected() {
    let dir = fixture(
        "dyn",
        &[("sidra-machine/src/bus.rs", "fn f(_: &dyn Fn()) {}\n")],
    );

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(err.contains("bus.rs") && err.contains("dyn"), "{err}");
}

#[test]
fn a_math_call_in_the_per_cycle_filter_step_is_rejected() {
    let dir = fixture(
        "math",
        &[(
            "sidra-sid/src/filter.rs",
            "fn step() { crate::math::tanh(1.0); }\n",
        )],
    );

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(err.contains("filter.rs") && err.contains("math::"), "{err}");
}

#[test]
fn the_filter_tables_may_use_the_math_module() {
    let dir = fixture(
        "tables",
        &[
            ("sidra-sid/src/filter.rs", "mod tables;\n"),
            (
                "sidra-sid/src/filter/tables.rs",
                "fn amp() { math::tanh(1.0); }\n",
            ),
        ],
    );

    structure::check_structure(&dir).unwrap();
}

/// A throwaway repository holding the given root-relative files.
fn repo(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sidra-structure-repo-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (path, source) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    dir
}

const HARNESS: &str = "scripts/fit-oracle/fit-oracle.cpp";

#[test]
fn the_fit_harness_may_include_the_public_sid_headers_and_the_standard_library() {
    let dir = repo(
        "harness-ok",
        &[(
            HARNESS,
            "#include \"SID.h\"\n#include \"siddefs-fp.h\"\n#include <cstdio>\n#include <vector>\n",
        )],
    );

    structure::check_structure(&dir).unwrap();
}

#[test]
fn the_fit_harness_including_a_resid_fp_internal_header_is_rejected() {
    let dir = repo(
        "harness-internal",
        &[(HARNESS, "#include \"SID.h\"\n#include \"Filter6581.h\"\n")],
    );

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(
        err.contains("fit-oracle.cpp") && err.contains("Filter6581.h"),
        "{err}"
    );
}

#[test]
fn a_sidra_crate_referencing_the_oracle_is_rejected() {
    let dir = repo(
        "crate-links",
        &[(
            "crates/sidra-player/build.rs",
            "fn main() { println!(\"cargo:rustc-link-lib=residfp\"); }\n",
        )],
    );

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(err.contains("build.rs") && err.contains("residfp"), "{err}");
}
