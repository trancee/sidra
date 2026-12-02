use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn fixture(name: &str) -> PathBuf {
    root().join("xtask/tests/fixtures/quality").join(name)
}

fn assert_fails_at(name: &str, stage: &str) {
    let err = xtask::check_quality(&fixture(name), &["core-fixture"]).unwrap_err();

    assert!(
        err.starts_with(stage),
        "expected a {stage} failure for {name}, got: {err}"
    );
}

#[test]
fn unformatted_code_fails_at_fmt() {
    assert_fails_at("unformatted", "fmt");
}

#[test]
fn clippy_warning_fails_at_clippy() {
    assert_fails_at("clippy", "clippy");
}

#[test]
fn uncovered_core_line_fails_at_coverage() {
    assert_fails_at("uncovered", "coverage");
}

#[test]
fn repository_passes_the_quality_gate() {
    xtask::check_quality(&root(), &xtask::CORE_CRATES).unwrap();
}
