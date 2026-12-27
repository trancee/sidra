//! T2: sidra's audio against the pinned reSIDfp renders, or the VICE vsid mix where sidra agrees
//! with it better, gated per subtune relative to the reSID-vs-reSIDfp spread (spec §4.3).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::spread::Row;

pub mod replay;

/// `verification/t2-known.toml`: gates sidra fails until an issue is fixed, and tunes T2
/// cannot judge.
#[derive(Clone, Debug, Default)]
pub struct List {
    subtunes: BTreeMap<(String, String), String>,
    medians: BTreeMap<String, String>,
    /// Tune → (issue, reason).
    excluded: BTreeMap<String, (String, String)>,
    /// (tune, subtune) → issue, from `verification/t2-replay.toml`.
    replayed: BTreeMap<(String, String), String>,
}

impl List {
    /// Parses `[[known]]` entries, each `tune` + `subtune` or `median` (a metric), plus `issue`,
    /// and `[[excluded]]` entries, each `tune`, `issue` and `reason`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let doc: toml::Table = text.parse().map_err(|e| format!("{e}"))?;
        let mut list = Self::default();
        let entries = doc.get("excluded").and_then(|e| e.as_array());
        for (i, entry) in entries.into_iter().flatten().enumerate() {
            let str_ = |key: &str| {
                entry
                    .get(key)
                    .and_then(|v| v.as_str())
                    .map(str::to_owned)
                    .ok_or_else(|| format!("t2-known: excluded {}: missing `{key}`", i + 1))
            };
            list.excluded
                .insert(str_("tune")?, (str_("issue")?, str_("reason")?));
        }
        let entries = doc.get("known").and_then(|e| e.as_array());
        for (i, entry) in entries.into_iter().flatten().enumerate() {
            let missing = |key: &str| format!("t2-known: known {}: missing `{key}`", i + 1);
            let str_ = |key: &str| {
                entry
                    .get(key)
                    .and_then(|v| v.as_str())
                    .map(str::to_owned)
                    .ok_or_else(|| missing(key))
            };
            if let Some(metric) = entry.get("median").and_then(|v| v.as_str()) {
                list.medians.insert(metric.to_owned(), str_("issue")?);
                continue;
            }
            let tune = str_("tune")?;
            let subtune = entry
                .get("subtune")
                .and_then(|v| v.as_integer())
                .ok_or_else(|| missing("subtune"))?;
            list.subtunes
                .insert((tune, subtune.to_string()), str_("issue")?);
        }
        Ok(list)
    }

    /// Adds the `[[replay]]` entries of `verification/t2-replay.toml`, each `tune`, `subtune`,
    /// `issue` and `reason`: subtunes rendered as a vsid replay ([`replay`]).
    pub fn with_replays(mut self, text: &str) -> Result<Self, String> {
        let doc: toml::Table = text.parse().map_err(|e| format!("{e}"))?;
        let entries = doc.get("replay").and_then(|e| e.as_array());
        for (i, entry) in entries.into_iter().flatten().enumerate() {
            let missing = |key: &str| format!("t2-replay: replay {}: missing `{key}`", i + 1);
            let str_ = |key: &str| {
                entry
                    .get(key)
                    .and_then(|v| v.as_str())
                    .map(str::to_owned)
                    .ok_or_else(|| missing(key))
            };
            str_("reason")?;
            let subtune = entry
                .get("subtune")
                .and_then(|v| v.as_integer())
                .ok_or_else(|| missing("subtune"))?;
            self.replayed
                .insert((str_("tune")?, subtune.to_string()), str_("issue")?);
        }
        Ok(self)
    }
}

/// A metric that must be at least (`true`) or at most (`false`) a limit.
struct Gate {
    metric: &'static str,
    at_least: bool,
    /// How far past the subtune's spread sidra may be.
    margin: f64,
    /// The 6581 floor, the same for every subtune.
    floor: f64,
}

const GATES: [Gate; 4] = [
    Gate {
        metric: "snr_db",
        at_least: true,
        margin: 3.0,
        floor: 1.5,
    },
    Gate {
        metric: "lsd_db",
        at_least: false,
        margin: 0.5,
        floor: 5.4,
    },
    Gate {
        metric: "env_act_max_db",
        at_least: false,
        margin: 1.0,
        floor: 5.0,
    },
    Gate {
        metric: "env_act_p95_max_db",
        at_least: false,
        margin: 2.0,
        floor: 14.5,
    },
];

/// The corpus medians: metric, at least (`true`) or at most, and the limit.
const MEDIANS: [(&str, bool, f64); 2] = [("snr_db", true, 10.7), ("lsd_db", false, 2.75)];

fn number(row: &Row, metric: &str) -> Result<f64, String> {
    let value = row.get(metric).map_or("", String::as_str);
    value.parse().map_err(|_| {
        format!(
            "{} #{}: {metric}={value:?} is not a number",
            row["tune"], row["subtune"]
        )
    })
}

fn passes(at_least: bool, value: f64, limit: f64) -> bool {
    if at_least {
        value >= limit
    } else {
        value <= limit
    }
}

fn op(at_least: bool) -> &'static str {
    if at_least { "≥" } else { "≤" }
}

/// The gates `ours` misses, relative to `spread` and against the floors.
fn misses(spread: &Row, ours: &Row) -> Result<Vec<String>, String> {
    let mut misses = Vec::new();
    for gate in &GATES {
        let value = number(ours, gate.metric)?;
        let sign = if gate.at_least { -1.0 } else { 1.0 };
        let relative = number(spread, gate.metric)? + sign * gate.margin;
        for (limit, what) in [(relative, "spread"), (gate.floor, "floor")] {
            if !passes(gate.at_least, value, limit) {
                misses.push(format!(
                    "{} {value:.2} not {} {limit:.2} ({what})",
                    gate.metric,
                    op(gate.at_least)
                ));
            }
        }
    }
    Ok(misses)
}

/// The verdict on one gate, given its misses and whether it is a known failure.
fn verdict(misses: &[String], known: Option<&String>, ok: String) -> (bool, String) {
    match (misses.is_empty(), known) {
        (true, None) => (true, ok),
        (true, Some(issue)) => (
            false,
            format!("passes; remove it from the known failures ({issue})"),
        ),
        (false, Some(issue)) => (
            true,
            format!("known failure ({issue}): {}", misses.join(", ")),
        ),
        (false, None) => (false, misses.join(", ")),
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    match n {
        0 => f64::NAN,
        _ if n % 2 == 1 => values[n / 2],
        _ => (values[n / 2 - 1] + values[n / 2]) / 2.0,
    }
}

/// `our` with its gated metrics taken against whichever reference it agrees with better, by SNR:
/// reSIDfp, or VICE vsid (`vice_*` columns), whose PSID driver timing sidra follows (spec §3.7).
/// vsid has no stems: its envelopes are the reSIDfp stems' at a loudness-matched gain.
fn against_closer_reference(our: &Row) -> Result<(Row, &'static str), String> {
    if number(our, "vice_snr_db")? <= number(our, "snr_db")? {
        return Ok((our.clone(), "reSIDfp"));
    }
    let mut row = our.clone();
    for metric in GATES.map(|gate| gate.metric) {
        row.insert(metric.into(), our[&format!("vice_{metric}")].clone());
    }
    Ok((row, "vsid"))
}

/// The non-degenerate PSID rows of `spread`.
fn candidates(spread: &[Row]) -> impl Iterator<Item = &Row> {
    spread
        .iter()
        .filter(|row| row["format"] == "PSID" && row["degenerate"].is_empty())
}

/// Judges sidra's metrics `ours` against the non-degenerate PSID rows of `spread`: one line
/// per gated subtune or excluded tune, then one per corpus median. The flag is false when any
/// gate failed.
pub fn judge(spread: &[Row], ours: &[Row], list: &List) -> Result<(Vec<String>, bool), String> {
    let key = |row: &Row| (row["tune"].clone(), row["subtune"].clone());
    let ours: BTreeMap<_, _> = ours.iter().map(|row| (key(row), row)).collect();
    let mut lines = Vec::new();
    let mut passed = true;
    let mut scored = Vec::new();
    let mut reported = std::collections::BTreeSet::new();
    for row in candidates(spread) {
        if let Some((issue, reason)) = list.excluded.get(&row["tune"]) {
            if reported.insert(&row["tune"]) {
                lines.push(format!(
                    "verify t2: {}: excluded ({issue}): {reason}",
                    row["tune"]
                ));
            }
            continue;
        }
        let key = key(row);
        let known = list.subtunes.get(&key);
        let (ok, text, reference) = match ours.get(&key) {
            None => (false, "no metrics from sidra".to_owned(), String::new()),
            Some(our) => {
                let (our, reference) = against_closer_reference(our)?;
                let ok = format!(
                    "snr {:.2} dB, lsd {:.2} dB: ok",
                    number(&our, "snr_db")?,
                    number(&our, "lsd_db")?
                );
                let (ok, text) = verdict(&misses(row, &our)?, known, ok);
                scored.push(our);
                let reference = match list.replayed.get(&key) {
                    Some(issue) => format!(" (vsid replay, {issue}; {reference})"),
                    None => format!(" ({reference})"),
                };
                (ok, text, reference)
            }
        };
        passed &= ok;
        lines.push(format!(
            "verify t2: {} #{}{reference}: {text}",
            key.0, key.1
        ));
    }
    for (metric, at_least, limit) in MEDIANS {
        let values = scored.iter().map(|row| number(row, metric));
        let value = median(values.collect::<Result<_, _>>()?);
        let line = format!("median {metric} {value:.2} not {} {limit}", op(at_least));
        let misses = match passes(at_least, value, limit) {
            true => vec![],
            false => vec![line],
        };
        let ok = format!("median {metric} {value:.2}: ok");
        let (ok, text) = verdict(&misses, list.medians.get(metric), ok);
        passed &= ok;
        let text = match text.contains("median") {
            true => text,
            false => format!("median {metric}: {text}"),
        };
        lines.push(format!("verify t2: {text}"));
    }
    Ok((lines, passed))
}

/// One render of a gated subtune: the mix, or a solo stem with every other voice muted.
#[derive(Debug)]
pub struct Render {
    pub tune: PathBuf,
    pub song: String,
    /// The 1-based voices to mute.
    pub mute: Vec<usize>,
    /// `<tune>-<n>-sidra-<mix|v<k>>`.
    pub name: String,
    /// The vsid dump the render replays ([`replay`]); sidra's machine plays it otherwise.
    pub replay: Option<PathBuf>,
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The mix and solo stems of every subtune `judge` gates, with the scripts that render their
/// missing references: `render.sh` (reSIDfp mix and stems) and `render-vice.sh` (vsid mix).
pub fn renders(
    root: &Path,
    spread: &[Row],
    corpus: &[Row],
    list: &List,
) -> Result<(Vec<Render>, Vec<&'static str>), String> {
    let corpus: BTreeMap<_, _> = corpus.iter().map(|r| (r["tune"].as_str(), r)).collect();
    let reference = root.join(".cache/t2/render");
    let dumps = root.join(".cache/t2/vsid-dump");
    let mut renders = Vec::new();
    let (mut residfp, mut vice) = (true, true);
    let gated = candidates(spread).filter(|row| !list.excluded.contains_key(&row["tune"]));
    for row in gated {
        let (tune, song) = (&row["tune"], &row["subtune"]);
        vice &= reference
            .join(format!("{tune}-{song}-vice-mix.wav"))
            .is_file();
        let entry = corpus
            .get(tune.as_str())
            .ok_or_else(|| format!("{tune}: not in .cache/t2/corpus.csv"))?;
        let voices: usize = entry["sids"]
            .parse::<usize>()
            .map_err(|e| format!("{tune}: sids: {e}"))?
            * 3;
        let replay = list
            .replayed
            .contains_key(&(tune.clone(), song.clone()))
            .then(|| dumps.join(format!("{tune}-{song}.txt")));
        let parts = std::iter::once(("mix".to_owned(), vec![])).chain((1..=voices).map(|v| {
            let others = (1..=voices).filter(|&o| o != v).collect();
            (format!("v{v}"), others)
        }));
        for (part, mute) in parts {
            residfp &= reference
                .join(format!("{tune}-{song}-residfp-{part}.wav"))
                .is_file();
            renders.push(Render {
                tune: root.join(&entry["path"]),
                song: song.clone(),
                mute,
                name: format!("{tune}-{song}-sidra-{part}"),
                replay: replay.clone(),
            });
        }
    }
    let scripts = [(residfp, "render.sh"), (vice, "render-vice.sh")];
    let missing = scripts.into_iter().filter(|(complete, _)| !complete);
    Ok((renders, missing.map(|(_, script)| script).collect()))
}

fn clear(dir: &Path, all: bool) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if all || path.extension().is_some_and(|e| e == "part") {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Replays `render`'s vsid `dump` into `part` with the ROMs `roms`.
fn replay_one(
    roms: &sidra_machine::Roms,
    render: &Render,
    dump: &Path,
    part: &Path,
) -> Result<(), String> {
    let tune = sidra_sidfile::SidFile::parse(
        &std::fs::read(&render.tune).map_err(|e| format!("{}: {e}", render.tune.display()))?,
    )
    .map_err(|e| format!("{}: {e}", render.tune.display()))?;
    let song = render
        .song
        .parse()
        .map_err(|e| format!("{}: song {}: {e}", render.tune.display(), render.song))?;
    let wav = replay::render(roms, &tune, song, &read(dump)?, &render.mute)?;
    std::fs::write(part, wav).map_err(|e| format!("{}: {e}", part.display()))
}

/// The ROMs in `root/files/ROM`.
fn roms(root: &Path) -> Result<sidra_machine::Roms, String> {
    let read = |name: &str| {
        let path = root.join("files/ROM").join(name);
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    sidra_machine::Roms::new(
        &read("basic.901226-01.bin")?,
        &read("kernal.901227-03.bin")?,
        &read("characters.901225-01.bin")?,
    )
    .map_err(|e| e.to_string())
}

/// Renders every render into `dir`, in parallel, each to a `.part` file renamed when
/// complete: with `sidra`, or as a replay of its vsid dump with the ROMs `roms`.
fn render_all(
    root: &Path,
    sidra: &Path,
    roms: Option<&sidra_machine::Roms>,
    dir: &Path,
    renders: &[Render],
    cancel: &AtomicBool,
) -> Result<(), String> {
    let next = Mutex::new(0);
    let error = Mutex::new(None);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = {
                        let mut next = next.lock().unwrap();
                        *next += 1;
                        *next - 1
                    };
                    let Some(render) = renders.get(i) else { break };
                    if cancel.load(Ordering::SeqCst) || error.lock().unwrap().is_some() {
                        break;
                    }
                    let part = dir.join(format!("{}.part", render.name));
                    if let (Some(dump), Some(roms)) = (&render.replay, roms) {
                        let done = replay_one(roms, render, dump, &part).and_then(|()| {
                            let wav = dir.join(format!("{}.wav", render.name));
                            std::fs::rename(&part, &wav)
                                .map_err(|e| format!("{}: {e}", wav.display()))
                        });
                        if let Err(e) = done {
                            error.lock().unwrap().get_or_insert(e);
                        }
                        continue;
                    }
                    let mut command = Command::new(sidra);
                    command
                        .arg("render")
                        .arg(&render.tune)
                        .args(["-s", &render.song, "--duration", &SECONDS.to_string()])
                        // The references are forced to PAL (`-vpf`, spec §4.2); the rate is
                        // pinned so a user's config cannot change it.
                        .args(["--clock", "pal", "--mono", "--rate", "48000", "--roms"])
                        .arg(root.join("files/ROM"))
                        .arg("-o")
                        .arg(&part)
                        .stdin(Stdio::null());
                    for voice in &render.mute {
                        command.args(["--mute", &voice.to_string()]);
                    }
                    let done =
                        crate::spread::run_cancellable(&mut command, cancel).and_then(|()| {
                            let wav = dir.join(format!("{}.wav", render.name));
                            std::fs::rename(&part, &wav)
                                .map_err(|e| format!("{}: {e}", wav.display()))
                        });
                    if let Err(e) = done {
                        error.lock().unwrap().get_or_insert(e);
                    }
                }
            });
        }
    });
    match error.into_inner().unwrap() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Seconds of each subtune compared, as in the references (spec §4.3).
pub const SECONDS: u64 = 60;

/// Renders every gated subtune of `scripts/t2-calibrate/spread-6581.csv` (mix and solo voice
/// stems) with the `sidra` binary at `sidra` into `.cache/t2/sidra/`, renders any missing
/// reSIDfp references with `render.sh` and vsid ones with `render-vice.sh`, scores them with `metrics.py --sidra` and judges the
/// metrics against `verification/t2-known.toml`. Reports one line per subtune and median; the
/// flag is false when any failed. Cancelling kills the running processes, removes partial
/// renders and returns `Err("cancelled")`.
pub fn run(root: &Path, sidra: &Path, cancel: &AtomicBool) -> Result<(Vec<String>, bool), String> {
    let spread = crate::spread::parse(&read(&root.join("scripts/t2-calibrate/spread-6581.csv"))?)?;
    let list = List::parse(&read(&root.join("verification/t2-known.toml"))?)?
        .with_replays(&read(&root.join("verification/t2-replay.toml"))?)?;
    let python = root.join(".tools/venv/bin/python");
    let corpus = root.join(".cache/t2/corpus.csv");
    let mut work = if corpus.is_file() {
        renders(
            root,
            &spread,
            &crate::spread::parse(&read(&corpus)?)?,
            &list,
        )?
    } else {
        // render.sh writes the corpus; render-vice.sh reads it.
        (vec![], vec!["render.sh", "render-vice.sh"])
    };
    if !work.1.is_empty() {
        for script in &work.1 {
            let script = root.join("scripts/t2-calibrate").join(script);
            crate::spread::run_cancellable(Command::new(script).stdin(Stdio::null()), cancel)?;
        }
        work = renders(
            root,
            &spread,
            &crate::spread::parse(&read(&corpus)?)?,
            &list,
        )?;
    }
    let mut dumps: Vec<_> = (work.0.iter())
        .filter_map(|r| Some((r.replay.as_ref()?, r)))
        .filter(|(dump, _)| !dump.is_file())
        .collect();
    dumps.dedup_by_key(|(dump, _)| *dump);
    if !dumps.is_empty() {
        let pins = crate::oracles::load(&root.join("verification/oracles.toml"))?;
        let vsid = root.join(format!(".tools/vice-{}/bin/vsid", pins.vice.version));
        for (dump, render) in dumps {
            let parent = dump.parent().unwrap_or(root);
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            replay::vsid_dump(root, &vsid, &render.tune, &render.song, dump, cancel)?;
        }
    }
    let roms = match work.0.iter().any(|r| r.replay.is_some()) {
        true => Some(roms(root)?),
        false => None,
    };
    let dir = root.join(".cache/t2/sidra");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    clear(&dir, true)?;
    let rendered = render_all(root, sidra, roms.as_ref(), &dir, &work.0, cancel);
    if cancel.load(Ordering::SeqCst) {
        clear(&dir, false)?;
        return Err("cancelled".into());
    }
    rendered?;
    let metrics = root.join(".cache/t2/sidra-metrics.csv");
    crate::spread::run_cancellable(
        Command::new(python)
            .arg(root.join("scripts/t2-calibrate/metrics.py"))
            .arg("--sidra")
            .arg(&dir)
            .arg("--out")
            .arg(&metrics)
            .stdin(Stdio::null()),
        cancel,
    )?;
    judge(&spread, &crate::spread::parse(&read(&metrics)?)?, &list)
}
