//! Oracle captures of fit stimuli, cached in `.cache/` by content hash (issue 17).

use super::Stimulus;
use sha2::{Digest, Sha256};
use sidra_sid::Model;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// The oracle's per-cycle response to a stimulus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    /// The chip's audio output, one 16-bit sample per φ2 cycle.
    pub output: Vec<i16>,
    /// `$D41B` and `$D41C` read back each cycle.
    pub osc3: Vec<u8>,
    pub env3: Vec<u8>,
}

fn model_arg(model: Model) -> &'static str {
    match model {
        Model::Mos6581 => "6581",
        Model::Mos8580 => "8580",
    }
}

/// Runs `stimulus` through the `harness` binary, or reads its earlier capture from `cache`.
/// The cache key hashes the harness binary, the model, the clock and the stimulus text, so a
/// rebuilt harness or a changed stimulus captures afresh.
pub fn capture(harness: &Path, stimulus: &Stimulus, cache: &Path) -> Result<Capture, String> {
    let text = stimulus.text();
    let args = [
        model_arg(stimulus.model).to_string(),
        stimulus.clock.to_string(),
    ];
    let binary = std::fs::read(harness).map_err(|e| format!("{}: {e}", harness.display()))?;
    let mut hash = Sha256::new();
    for part in [
        &binary[..],
        args[0].as_bytes(),
        args[1].as_bytes(),
        text.as_bytes(),
    ] {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    let key: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let file = cache.join(format!("{key}.bin"));
    let expected = stimulus.cycles() * 4;

    let bytes = match std::fs::read(&file) {
        Ok(bytes) if bytes.len() as u64 == expected => bytes,
        _ => {
            let bytes = run(harness, &args, &text)?;
            if bytes.len() as u64 != expected {
                return Err(format!(
                    "{}: {} bytes for {} cycles, expected {expected}",
                    harness.display(),
                    bytes.len(),
                    stimulus.cycles()
                ));
            }
            std::fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
            let partial = file.with_extension("part");
            std::fs::write(&partial, &bytes).map_err(|e| format!("{}: {e}", partial.display()))?;
            std::fs::rename(&partial, &file).map_err(|e| format!("{}: {e}", file.display()))?;
            bytes
        }
    };
    let (records, _) = bytes.as_chunks::<4>();
    Ok(Capture {
        output: records
            .iter()
            .map(|r| i16::from_le_bytes([r[0], r[1]]))
            .collect(),
        osc3: records.iter().map(|r| r[2]).collect(),
        env3: records.iter().map(|r| r[3]).collect(),
    })
}

fn run(harness: &Path, args: &[String], stdin: &str) -> Result<Vec<u8>, String> {
    let mut child = Command::new(harness)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("{}: {e}", harness.display()))?;
    let mut input = child.stdin.take().ok_or("harness stdin")?;
    let text = stdin.to_owned();
    let writer = std::thread::spawn(move || input.write_all(text.as_bytes()));
    let out = child
        .wait_with_output()
        .map_err(|e| format!("{}: {e}", harness.display()))?;
    // The harness may stop reading early (a short capture); its exit status decides.
    let _ = writer.join();
    if !out.status.success() {
        return Err(format!("{}: exited with {}", harness.display(), out.status));
    }
    Ok(out.stdout)
}

/// The harness binary `scripts/fit-oracle/build.sh` produces.
pub const HARNESS_BIN: &str = ".tools/fit-oracle/fit-oracle";
/// Where captures are cached, keyed by content hash.
pub const CACHE_DIR: &str = ".cache/fit-oracle";

/// The harness binary, built by `scripts/fit-oracle/build.sh` if absent.
pub fn harness(root: &Path) -> Result<std::path::PathBuf, String> {
    let harness = root.join(HARNESS_BIN);
    if !harness.is_file() {
        let status = Command::new(root.join("scripts/fit-oracle/build.sh"))
            .current_dir(root)
            .status()
            .map_err(|e| format!("scripts/fit-oracle/build.sh: {e}"))?;
        if !status.success() {
            return Err(format!("scripts/fit-oracle/build.sh: {status}"));
        }
    }
    Ok(harness)
}

/// `cargo xtask fit-capture`: builds the harness if absent, then captures every stimulus
/// group for both models at PAL and NTSC into the cache.
pub fn capture_all(root: &Path) -> Result<(), String> {
    let harness = harness(root)?;
    let cache = root.join(CACHE_DIR);
    for model in [Model::Mos6581, Model::Mos8580] {
        for clock in [super::PAL, super::NTSC] {
            for stimulus in super::stimuli(model, clock) {
                let captured = capture(&harness, &stimulus, &cache)?;
                println!(
                    "{model:?} {clock} Hz {}: {} cycles",
                    stimulus.group.key(),
                    captured.output.len()
                );
            }
        }
    }
    Ok(())
}
