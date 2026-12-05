//! `cargo xtask verify`: preflight of the pinned oracles and suites, then the tiers (spec §4.7).

use crate::oracles;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

const HINT: &str = "run `cargo xtask oracles`";

fn tool_output(tool: &Path, arg: &str) -> Result<String, String> {
    if !tool.is_file() {
        return Err(format!("missing {}; {HINT}", tool.display()));
    }
    let out = Command::new(tool)
        .arg(arg)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{}: {e}", tool.display()))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn expect_line(tool: &Path, out: &str, line: usize, want: &str) -> Result<(), String> {
    let got = out.lines().nth(line).unwrap_or_default();
    if got.contains(want) {
        Ok(())
    } else {
        Err(format!(
            "{}: expected {want:?}, got {got:?}; {HINT}",
            tool.display()
        ))
    }
}

/// Fails unless every committed suite in `suites.toml` exists and has no local changes.
fn check_committed_suites(root: &Path) -> Result<(), String> {
    let doc = crate::read_toml(&root.join("verification/suites.toml"))?;
    for (suite, entry) in &doc {
        if entry.get("committed").and_then(toml::Value::as_bool) != Some(true) {
            continue;
        }
        let path = entry
            .get("path")
            .and_then(toml::Value::as_str)
            .ok_or_else(|| format!("[{suite}] is missing `path`"))?;
        if !root.join(path).is_dir() {
            return Err(format!("{suite}: missing committed suite {path}"));
        }
        let out = Command::new("git")
            .args(["status", "--porcelain", "--", path])
            .current_dir(root)
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if !out.status.success() || !out.stdout.is_empty() {
            return Err(format!(
                "{suite}: committed suite {path} differs from git:\n{}",
                String::from_utf8_lossy(&out.stdout)
            ));
        }
    }
    Ok(())
}

/// Every T1 exclusion in `suites.toml` is either out of scope, which the scope decision
/// approves, or an exemption of an in-scope test with the user's dated approval (spec §4.1).
fn check_exclusions(root: &Path) -> Result<(), String> {
    let suites = crate::read_toml(&root.join("verification/suites.toml"))?;
    for (suite, table) in &suites {
        let excluded = table.get("excluded").and_then(|e| e.as_table());
        for (name, reason) in excluded.into_iter().flatten() {
            let reason = reason.as_str().unwrap_or_default();
            if !reason.starts_with("out of scope: ") && !approved_exemption(reason) {
                return Err(format!(
                    "suites.toml: {suite} excludes \"{name}\" without \"out of scope: <reason>\" \
                     or \"exemption: <reason> (user-approved YYYY-MM-DD)\": {reason}"
                ));
            }
        }
    }
    Ok(())
}

fn approved_exemption(reason: &str) -> bool {
    let Some(date) = reason
        .strip_prefix("exemption: ")
        .and_then(|r| r.strip_suffix(')'))
        .and_then(|r| r.rsplit_once(" (user-approved "))
        .map(|(_, date)| date.as_bytes())
    else {
        return false;
    };
    date.len() == 10
        && date.iter().enumerate().all(|(i, &b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

/// Checks every oracle and suite against `oracles.toml` and `suites.toml`. Fetches missing
/// testprogs and suite files, but never builds a tool.
pub fn preflight(root: &Path) -> Result<(), String> {
    let pins = oracles::load(&root.join("verification/oracles.toml"))?;
    let tools = root.join(".tools");
    for artifact in [&pins.libsidplayfp, &pins.sidplayfp, &pins.vice] {
        let tarball = tools
            .join("src")
            .join(format!("{}-{}.tar.gz", artifact.name, artifact.version));
        if !tarball.is_file() {
            return Err(format!("missing {}; {HINT}", tarball.display()));
        }
        oracles::verify_artifact(artifact, &tarball)?;
    }
    let cache = root.join(".cache");
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    oracles::fetch_testprogs(&pins.testprogs, &cache)?;
    oracles::fetch_suites(root)?;
    check_committed_suites(root)?;
    check_exclusions(root)?;

    let sidplayfp = tools.join(format!(
        "sidplayfp-{}/bin/sidplayfp",
        pins.sidplayfp.version
    ));
    let out = tool_output(&sidplayfp, "--version")?;
    expect_line(
        &sidplayfp,
        &out,
        0,
        &format!("sidplayfp {}", pins.sidplayfp.version),
    )?;
    expect_line(
        &sidplayfp,
        &out,
        1,
        &format!("libsidplayfp {}", pins.libsidplayfp.version),
    )?;

    let vice = tools.join(format!("vice-{}/bin", pins.vice.version));
    let vsid = vice.join("vsid");
    if !vsid.is_file() {
        return Err(format!("missing {}; {HINT}", vsid.display()));
    }
    // The headless vsid cannot print its version; c1541 comes from the same build.
    let c1541 = vice.join("c1541");
    let out = tool_output(&c1541, "-version")?;
    expect_line(&c1541, &out, 0, &format!("(VICE {})", pins.vice.version))
}

/// A verification tier (spec §4) and the milestone that implements it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tier {
    pub name: &'static str,
    pub milestone: &'static str,
}

pub const TIERS: [Tier; 4] = [
    Tier {
        name: "t0",
        milestone: "M3",
    },
    Tier {
        name: "t1",
        milestone: "M1",
    },
    Tier {
        name: "t2",
        milestone: "M5",
    },
    Tier {
        name: "browser",
        milestone: "M9",
    },
];

/// Selects the tiers named by `arg`; an empty `arg` selects all of them.
pub fn tiers(arg: &str) -> Result<Vec<Tier>, String> {
    if arg.is_empty() {
        return Ok(TIERS.to_vec());
    }
    TIERS
        .iter()
        .find(|t| t.name == arg)
        .map(|t| vec![*t])
        .ok_or_else(|| format!("unknown tier {arg:?} (expected t0, t1, t2 or browser)"))
}

fn clear_partials(dir: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "part") {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Runs `tiers`, recording each result in `.cache/verify/<tier>.txt` (written as `.part`, then
/// renamed). Cancelling (Q11) removes every partial result and returns `Err("cancelled")`; a
/// failing tier still records every result, then the whole report is returned as the `Err`.
pub fn run(root: &Path, tiers: &[Tier], cancel: &AtomicBool) -> Result<Vec<String>, String> {
    let dir = root.join(".cache/verify");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    clear_partials(&dir)?;
    let mut report = Vec::new();
    let mut passed = true;
    for tier in tiers {
        if cancel.load(Ordering::SeqCst) {
            clear_partials(&dir)?;
            return Err("cancelled".into());
        }
        let (lines, ok) = match tier.name {
            "t0" => crate::t0::run(root, &crate::t0::build_sidra(root)?)?,
            "t1" => crate::t1::run(root)?,
            "t2" => crate::t2::run(root, &crate::t0::build_sidra(root)?, cancel)?,
            _ => (
                vec![format!(
                    "verify {}: skipped (not implemented until {})",
                    tier.name, tier.milestone
                )],
                true,
            ),
        };
        let part = dir.join(format!("{}.part", tier.name));
        let body: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(&part, body).map_err(|e| e.to_string())?;
        std::fs::rename(&part, dir.join(format!("{}.txt", tier.name)))
            .map_err(|e| e.to_string())?;
        report.extend(lines);
        passed &= ok;
    }
    match passed {
        true => Ok(report),
        false => Err(format!("a tier failed:\n{}", report.join("\n"))),
    }
}
