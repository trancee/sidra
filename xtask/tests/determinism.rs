use std::path::Path;
use xtask::determinism;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

#[test]
fn the_math_hash_is_identical_on_wasm32_and_native() {
    let wasm = determinism::wasm_hash(root()).unwrap();

    assert_eq!(wasm, sidra_det_probe::hash());
}

/// A throwaway workspace holding one core crate with the given manifest tail and source file.
fn fixture(name: &str, deps: &str, file: &str, source: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sidra-determinism-{name}-{}", std::process::id()));
    let krate = dir.join("crates/sidra-sid");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(krate.join("src")).unwrap();
    std::fs::write(
        krate.join("Cargo.toml"),
        format!("[package]\nname = \"sidra-sid\"\n\n[dependencies]\n{deps}"),
    )
    .unwrap();
    std::fs::write(krate.join("src").join(file), source).unwrap();
    dir
}

#[test]
fn a_libm_dependency_in_a_core_crate_is_rejected() {
    let dir = fixture("libm", "libm = \"0.2\"\n", "lib.rs", "");

    let err = determinism::check_determinism(&dir).unwrap_err();

    assert!(err.contains("sidra-sid") && err.contains("libm"), "{err}");
}

#[test]
fn a_resampler_crate_in_a_core_crate_is_rejected() {
    let dir = fixture("rubato", "rubato = \"0.16\"\n", "lib.rs", "");

    let err = determinism::check_determinism(&dir).unwrap_err();

    assert!(err.contains("rubato"), "{err}");
}

#[test]
fn a_float_math_call_outside_the_math_module_is_rejected() {
    for call in ["x.exp()", "a.mul_add(b, c)", "f64::tanh(x)"] {
        let dir = fixture("call", "", "filter.rs", &format!("fn f() {{ {call}; }}\n"));

        let err = determinism::check_determinism(&dir).unwrap_err();

        assert!(err.contains("filter.rs"), "{call}: {err}");
    }
}

#[test]
fn the_math_module_itself_may_name_the_functions() {
    let dir = fixture(
        "math",
        "",
        "math.rs",
        "/// Like `x.exp()`, without libm.\npub fn exp() {}\n",
    );

    determinism::check_determinism(&dir).unwrap();
}

#[test]
fn the_core_crates_use_only_their_own_float_math() {
    determinism::check_determinism(root()).unwrap();
}
