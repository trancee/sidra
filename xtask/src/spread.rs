//! T2 spread reruns: the rerun-to-rerun tolerance of the reference oracles (spec §4.3, §5 M0).

use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// One `spread-*.csv` row, keyed by column name.
pub type Row = BTreeMap<String, String>;

/// Columns that identify a row or classify it; they must match exactly between runs.
const EXACT: [&str; 7] = [
    "tune",
    "subtune",
    "format",
    "model",
    "sids",
    "drift_fit",
    "degenerate",
];

/// Parses a `spread-*.csv` file (no quoting; `metrics.py` never writes commas inside a value).
pub fn parse(csv: &str) -> Result<Vec<Row>, String> {
    let mut lines = csv.lines();
    let header: Vec<&str> = lines.next().ok_or("empty CSV")?.split(',').collect();
    lines
        .filter(|line| !line.is_empty())
        .map(|line| {
            let values: Vec<&str> = line.split(',').collect();
            if values.len() != header.len() || line.contains('"') {
                return Err(format!("malformed CSV row: {line}"));
            }
            Ok(header
                .iter()
                .zip(values)
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect())
        })
        .collect()
}

fn key(row: &Row) -> (String, String) {
    (row["tune"].clone(), row["subtune"].clone())
}

fn number(row: &Row, column: &str) -> Result<f64, String> {
    let (tune, subtune) = key(row);
    row[column].parse().map_err(|_| {
        format!(
            "{tune}#{subtune}: {column}={:?} is not a number",
            row[column]
        )
    })
}

fn by_key(rows: &[Row]) -> BTreeMap<(String, String), &Row> {
    rows.iter().map(|row| (key(row), row)).collect()
}

/// Twice the largest rerun-to-rerun spread (max − min over the runs) of each metric column.
pub fn tolerance(runs: &[Vec<Row>]) -> Result<BTreeMap<String, f64>, String> {
    let first = runs.first().ok_or("no runs")?;
    let keyed: Vec<_> = runs.iter().map(|run| by_key(run)).collect();
    let mut tol = BTreeMap::new();
    for row in first {
        for column in row.keys().filter(|c| !EXACT.contains(&c.as_str())) {
            let (tune, subtune) = key(row);
            let mut others = Vec::new();
            for run in &keyed {
                others.push(
                    *run.get(&key(row))
                        .ok_or(format!("{tune}#{subtune} is missing from a run"))?,
                );
            }
            // Columns a row doesn't have (env_v7_db of a 2SID tune in a multi-SID file) are empty.
            let empty = others.iter().filter(|o| o[column].is_empty()).count();
            if empty == others.len() {
                continue;
            }
            if empty > 0 {
                return Err(format!("{tune}#{subtune}: {column} is empty in some runs"));
            }
            let values = others
                .iter()
                .map(|o| number(o, column))
                .collect::<Result<Vec<_>, _>>()?;
            let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let entry = tol.entry(column.clone()).or_insert(0.0_f64);
            *entry = entry.max(2.0 * (hi - lo));
        }
    }
    Ok(tol)
}

/// Checks that every committed row is within `tol` of the same row in every run: metric columns by
/// absolute difference, the [`EXACT`] columns by equality. Lists every violation.
pub fn check(
    committed: &[Row],
    runs: &[Vec<Row>],
    tol: &BTreeMap<String, f64>,
) -> Result<(), String> {
    let mut bad = Vec::new();
    for (i, run) in runs.iter().enumerate() {
        let keyed = by_key(run);
        if keyed.len() != committed.len() {
            bad.push(format!(
                "run {} has {} rows, the committed files {}",
                i + 1,
                keyed.len(),
                committed.len()
            ));
        }
        for row in committed {
            let (tune, subtune) = key(row);
            let Some(other) = keyed.get(&key(row)) else {
                bad.push(format!("{tune}#{subtune} is missing from run {}", i + 1));
                continue;
            };
            for (column, value) in row {
                let theirs = other.get(column).map(String::as_str).unwrap_or("");
                // Classification columns, and cells a row doesn't have, must be equal.
                if EXACT.contains(&column.as_str()) || value.is_empty() || theirs.is_empty() {
                    if value != theirs {
                        bad.push(format!(
                            "{tune}#{subtune} {column}: {value:?} != {theirs:?} (run {})",
                            i + 1
                        ));
                    }
                    continue;
                }
                let limit = *tol
                    .get(column)
                    .ok_or(format!("no tolerance for {column}"))?;
                let delta = (number(row, column)? - number(other, column)?).abs();
                if delta > limit + 1e-9 {
                    bad.push(format!(
                        "{tune}#{subtune} {column}: {value} vs {theirs} (run {}) differs by {delta:.3} > {limit:.3}",
                        i + 1
                    ));
                }
            }
        }
    }
    if bad.is_empty() {
        Ok(())
    } else {
        Err(bad.join("\n"))
    }
}

/// A 3× oracle rerun: `steps(dir)` renders and measures once, writing `spread-*.csv` into `dir`.
pub struct Rerun<'a> {
    pub runs: usize,
    /// Run `i` (1-based) writes into `cache/rerun-i`.
    pub cache: PathBuf,
    /// The directory holding the committed `spread-*.csv`.
    pub committed: PathBuf,
    pub tolerance_file: PathBuf,
    /// TOML tables written ahead of `[tolerance]` (machine and oracle versions).
    pub provenance: String,
    pub steps: &'a dyn Fn(&Path) -> Vec<Command>,
}

/// Runs `cmd` in its own process group; when `cancel` is set, kills the whole group (Q11).
pub(crate) fn run_cancellable(cmd: &mut Command, cancel: &AtomicBool) -> Result<(), String> {
    let mut child = cmd
        .process_group(0)
        .spawn()
        .map_err(|e| format!("{cmd:?}: {e}"))?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("{cmd:?} failed: {status}"))
            };
        }
        if cancel.load(Ordering::SeqCst) {
            let _ = Command::new("kill")
                .args(["-TERM", "--", &format!("-{}", child.id())])
                .status();
            let _ = child.wait();
            return Err("cancelled".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Reruns the oracles `plan.runs` times, then writes the tolerance file and checks the committed
/// spread files against the reruns. Nothing is written when cancelled or when a step fails.
pub fn rerun(plan: &Rerun, cancel: &AtomicBool) -> Result<(), String> {
    for i in 1..=plan.runs {
        let dir = plan.cache.join(format!("rerun-{i}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for mut cmd in (plan.steps)(&dir) {
            run_cancellable(&mut cmd, cancel)?;
        }
    }
    record(plan)
}

/// Derives the tolerance from the committed spread files pooled with the cached reruns (the
/// baseline is one more oracle sample), writes it with the provenance, then checks the committed
/// spread files against the reruns.
pub fn record(plan: &Rerun) -> Result<(), String> {
    let committed = spread_files(&plan.committed)?;
    let runs = reruns(plan)?;
    let pooled: Vec<_> = std::iter::once(committed.clone())
        .chain(runs.iter().cloned())
        .collect();
    let tol = tolerance(&pooled)?;
    let mut table = toml::Table::new();
    for (column, value) in &tol {
        table.insert(column.clone(), ((value * 1e6).round() / 1e6).into());
    }
    let mut doc = toml::Table::new();
    doc.insert("tolerance".into(), table.into());
    let text = format!(
        "# Written by `cargo xtask spread rerun|record`: per T2 metric, 2 × the largest spread of any\n\
         # row over the committed spread-*.csv and {} oracle reruns (spec §5 M0).\n{}\n{}",
        plan.runs,
        plan.provenance,
        toml::to_string(&doc).map_err(|e| e.to_string())?
    );
    std::fs::write(&plan.tolerance_file, text)
        .map_err(|e| format!("{}: {e}", plan.tolerance_file.display()))?;
    check(&committed, &runs, &tol)
}

/// The groups of `spread-<group>.csv` (spec §4.3).
const GROUPS: [&str; 3] = ["6581", "8580", "multisid"];

/// All rows of the three spread files in `dir`.
fn spread_files(dir: &Path) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for group in GROUPS {
        let path = dir.join(format!("spread-{group}.csv"));
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        rows.extend(parse(&text)?);
    }
    Ok(rows)
}

fn reruns(plan: &Rerun) -> Result<Vec<Vec<Row>>, String> {
    (1..=plan.runs)
        .map(|i| spread_files(&plan.cache.join(format!("rerun-{i}"))))
        .collect()
}

/// Checks the committed spread files against the cached reruns with the recorded tolerance.
pub fn check_recorded(plan: &Rerun) -> Result<(), String> {
    let path = &plan.tolerance_file;
    let doc: toml::Table = std::fs::read_to_string(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .parse()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let tol = doc
        .get("tolerance")
        .and_then(|t| t.as_table())
        .ok_or(format!("{}: no [tolerance] table", path.display()))?
        .iter()
        .map(|(k, v)| {
            v.as_float()
                .map(|f| (k.clone(), f))
                .ok_or(format!("{}: tolerance.{k} is not a float", path.display()))
        })
        .collect::<Result<_, String>>()?;
    check(&spread_files(&plan.committed)?, &reruns(plan)?, &tol)
}

fn stdout(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".into())
}

/// The `[machine]` and `[oracles]` tables recorded with the tolerance.
pub fn provenance(root: &Path) -> Result<String, String> {
    let pins = crate::oracles::load(&root.join("verification/oracles.toml"))?;
    let (os, version) = if cfg!(target_os = "macos") {
        ("macOS".to_string(), stdout("sw_vers", &["-productVersion"]))
    } else {
        (stdout("uname", &["-s"]), stdout("uname", &["-r"]))
    };
    let cpu = if cfg!(target_os = "macos") {
        stdout("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else {
        stdout(
            "sh",
            &["-c", "grep -m1 'model name' /proc/cpuinfo | cut -d: -f2"],
        )
    };
    let mut machine = toml::Table::new();
    machine.insert("date".into(), stdout("date", &["-u", "+%Y-%m-%d"]).into());
    machine.insert("os".into(), format!("{os} {version}").into());
    machine.insert("arch".into(), std::env::consts::ARCH.into());
    machine.insert("cpu".into(), cpu.into());
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get() as i64);
    machine.insert("cores".into(), cores.into());
    let mut oracles = toml::Table::new();
    for artifact in [&pins.sidplayfp, &pins.libsidplayfp, &pins.vice] {
        oracles.insert(artifact.name.clone(), artifact.version.clone().into());
    }
    oracles.insert("python".into(), pins.python.interpreter.into());
    oracles.insert("packages".into(), pins.python.packages.into());
    let mut doc = toml::Table::new();
    doc.insert("machine".into(), machine.into());
    doc.insert("oracles".into(), oracles.into());
    toml::to_string(&doc).map_err(|e| e.to_string())
}

/// The real steps of one run: clear the render cache, `render.sh`, then `metrics.py --out dir`.
fn oracle_steps(root: &Path, dir: &Path) -> Vec<Command> {
    let mut clear = Command::new("rm");
    clear.arg("-rf").arg(root.join(".cache/t2/render"));
    let mut render = Command::new(root.join("scripts/t2-calibrate/render.sh"));
    render.current_dir(root);
    let mut metrics = Command::new(root.join(".tools/venv/bin/python"));
    metrics
        .arg(root.join("scripts/t2-calibrate/metrics.py"))
        .arg("--out")
        .arg(dir)
        .current_dir(root);
    vec![clear, render, metrics]
}

/// `cargo xtask spread <rerun|record|check>`.
pub fn command(root: &Path, mode: &str, cancel: &AtomicBool) -> Result<(), String> {
    let steps = |dir: &Path| oracle_steps(root, dir);
    let mut plan = Rerun {
        runs: 3,
        cache: root.join(".cache/t2"),
        committed: root.join("scripts/t2-calibrate"),
        tolerance_file: root.join("verification/spread-tolerance.toml"),
        provenance: String::new(),
        steps: &steps,
    };
    match mode {
        "rerun" => {
            plan.provenance = provenance(root)?;
            rerun(&plan, cancel)
        }
        "record" => {
            plan.provenance = provenance(root)?;
            record(&plan)
        }
        "check" => check_recorded(&plan),
        _ => Err("usage: cargo xtask spread <rerun|record|check>".into()),
    }
}
