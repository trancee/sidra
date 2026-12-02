use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn toolchain_pins_stable_with_native_and_wasm_targets_and_edition_2024() {
    xtask::check_toolchain(&root()).unwrap();
}

#[test]
fn core_crates_build_without_std_and_for_wasm() {
    xtask::check_core(&root()).unwrap();
}

#[test]
fn workspace_licenses_are_compatible() {
    xtask::check_licenses(&root()).unwrap();
}

#[test]
fn license_check_rejects_a_gpl_dependency() {
    let fixture = root().join("xtask/tests/fixtures/gpl-dep");
    let err = xtask::check_licenses(&fixture).unwrap_err();
    assert!(err.contains("GPL"), "unexpected error: {err}");
}
