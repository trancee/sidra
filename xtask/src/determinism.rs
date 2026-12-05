//! Determinism checks (spec §2.4, ADR 0002).

use std::path::Path;
use std::process::Command;

const PROBE: &str = "sidra-det-probe";

/// Builds the `sidra-det-probe` cdylib for wasm32 and returns its `det_hash()`, run under
/// node's built-in WebAssembly.
pub fn wasm_hash(root: &Path) -> Result<u64, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let target_dir = root.join("target/det-probe");
    let status = Command::new(cargo)
        .args([
            "build",
            "--quiet",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "-p",
            PROBE,
        ])
        .arg("--target-dir")
        .arg(&target_dir)
        .current_dir(root)
        .status()
        .map_err(|e| format!("cargo build {PROBE}: {e}"))?;
    if !status.success() {
        return Err(format!("cargo build {PROBE} for wasm32 failed"));
    }
    let wasm = target_dir.join("wasm32-unknown-unknown/release/sidra_det_probe.wasm");
    let script = "const fs = require('fs');\
        WebAssembly.instantiate(fs.readFileSync(process.argv[1]))\
        .then(m => console.log(BigInt.asUintN(64, m.instance.exports.det_hash()).toString()));";
    let output = Command::new("node")
        .args(["-e", script])
        .arg(&wasm)
        .output()
        .map_err(|e| format!("node: {e}"))?;
    if !output.status.success() {
        return Err(format!("node: {}", String::from_utf8_lossy(&output.stderr)));
    }
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .map_err(|e| format!("node output: {e}"))
}

/// Crates that would bring a platform or third-party float math library, or a resampler whose
/// arithmetic sidra does not own (spec §3.13), into the core.
const FORBIDDEN_CRATES: [&str; 7] = [
    "libm",
    "micromath",
    "num-traits",
    "rubato",
    "samplerate",
    "soxr",
    "dasp",
];

/// Float methods that call platform `libm` or may fuse into an FMA.
const FORBIDDEN_METHODS: [&str; 22] = [
    "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10", "powf", "powi", "sqrt", "cbrt",
    "hypot", "sin", "cos", "tan", "atan", "atan2", "sinh", "cosh", "tanh", "mul_add",
];

/// The one file allowed to implement them.
const MATH_MODULE: &str = "sidra-sid/src/math.rs";

pub(crate) fn rust_files(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
}

/// The first forbidden float-math call in `source`, as written.
fn forbidden_call(source: &str) -> Option<String> {
    FORBIDDEN_METHODS.iter().find_map(|name| {
        [
            format!(".{name}("),
            format!("f64::{name}("),
            format!("f32::{name}("),
        ]
        .into_iter()
        .find(|call| source.contains(call.as_str()))
    })
}

/// Rejects float-math dependencies in the core crates under `root/crates/`, and float-math
/// calls in their sources outside `sidra_sid::math` (spec §2.4).
pub fn check_determinism(root: &Path) -> Result<(), String> {
    for krate in crate::CORE_CRATES {
        let dir = root.join("crates").join(krate);
        let Ok(text) = std::fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        let manifest: toml::Table = text.parse().map_err(|e| format!("{krate}: {e}"))?;
        for table in ["dependencies", "build-dependencies"] {
            let deps = manifest.get(table).and_then(|d| d.as_table());
            if let Some(dep) = deps
                .into_iter()
                .flat_map(|d| d.keys())
                .find(|d| FORBIDDEN_CRATES.contains(&d.as_str()))
            {
                return Err(format!(
                    "{krate}: `{dep}` brings outside float arithmetic into the core; \
                     use sidra_sid::math or sidra_player::Resampler"
                ));
            }
        }
        let mut files = Vec::new();
        rust_files(&dir.join("src"), &mut files);
        for file in files {
            if file.ends_with(MATH_MODULE) {
                continue;
            }
            let source =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            if let Some(call) = forbidden_call(&source) {
                return Err(format!(
                    "{}: `{call}` is platform float math; use sidra_sid::math",
                    file.display()
                ));
            }
        }
    }
    Ok(())
}
