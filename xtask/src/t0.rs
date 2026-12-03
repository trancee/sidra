//! T0: sidra's SID-write stream against `vsid -sounddev dump` (spec §4.1).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use sidra_machine::PowerLine;
use sidra_machine::dump::{self, Record};
use sidra_sidfile::{Format, SidFile, VideoStandard};

/// How a subtune's two streams compare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Every write matches, `offset` cycles later in sidra's stream.
    Match { offset: i64 },
    /// The streams first differ at write `index`, counted in sidra's stream.
    Differs { index: usize },
}

/// Compares the writes before cycle `until` (in sidra's time) of `vice` and `ours`.
/// `vsid`'s driver sets the volume to 15 before init; sidra's driver doesn't (spec §3.7).
pub fn compare(vice: &[Record], ours: &[Record], until: u64) -> Outcome {
    let vice = match vice {
        [first, rest @ ..] if (first.reg, first.value) == (0x18, 0x0F) => rest,
        _ => vice,
    };
    let offset = match (vice.first(), ours.first()) {
        (Some(v), Some(o)) => o.cycle as i64 - v.cycle as i64,
        _ => 0,
    };
    let same = |(v, o): (&Record, &Record)| {
        v.reg == o.reg && v.value == o.value && v.cycle as i64 + offset == o.cycle as i64
    };
    let before = |cycle: i64| cycle < until as i64;
    let vice = &vice[..vice.partition_point(|v| before(v.cycle as i64 + offset))];
    let ours = &ours[..ours.partition_point(|o| before(o.cycle as i64))];
    match vice.iter().zip(ours).position(|pair| !same(pair)) {
        Some(index) => Outcome::Differs { index },
        None if vice.len() != ours.len() => Outcome::Differs {
            index: vice.len().min(ours.len()),
        },
        None => Outcome::Match { offset },
    }
}

/// At most this many subtunes of a tune are compared (spec §4.6).
pub const SAMPLE: u16 = 20;

/// The subtunes compared for a tune of `songs` subtunes starting at `start`: all of them, or
/// [`SAMPLE`] evenly spaced ones counted on from the start song, wrapping round.
pub fn sample(songs: u16, start: u16) -> Vec<u16> {
    if songs <= SAMPLE {
        return (1..=songs).collect();
    }
    let n = u32::from(songs);
    (0..u32::from(SAMPLE))
        .map(|i| ((u32::from(start) - 1 + i * n / u32::from(SAMPLE)) % n + 1) as u16)
        .collect()
}

/// A spec-vs-`vsid` difference in one subtune (spec §4.1): sidra's writes from index `start`
/// on aren't compared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exemption {
    pub reason: String,
    /// The spec section sidra follows where `vsid` doesn't.
    pub section: String,
    pub start: usize,
}

/// `verification/t0-exemptions.toml`.
#[derive(Clone, Debug, Default)]
pub struct List {
    exemptions: BTreeMap<(String, u16), Exemption>,
    /// sidra bugs, each tracked by an issue: the subtune may differ until it is fixed.
    known: BTreeMap<(String, u16), String>,
}

/// One subtune's T0 result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub passed: bool,
    pub text: String,
}

impl List {
    pub fn parse(text: &str) -> Result<Self, String> {
        let doc: toml::Table = text.parse().map_err(|e| format!("{e}"))?;
        let mut list = Self::default();
        for (table, i, entry) in ["exemption", "known"].into_iter().flat_map(|table| {
            doc.get(table)
                .and_then(|e| e.as_array())
                .into_iter()
                .flatten()
                .enumerate()
                .map(move |(i, entry)| (table, i, entry))
        }) {
            let missing = |key: &str| format!("t0-exemptions: {table} {}: missing `{key}`", i + 1);
            let str_ = |key: &str| {
                entry
                    .get(key)
                    .and_then(|v| v.as_str())
                    .map(str::to_owned)
                    .ok_or_else(|| missing(key))
            };
            let int = |key: &str| {
                entry
                    .get(key)
                    .and_then(|v| v.as_integer())
                    .ok_or_else(|| missing(key))
            };
            let key = (str_("tune")?, int("subtune")? as u16);
            if table == "known" {
                list.known.insert(key, str_("issue")?);
                continue;
            }
            list.exemptions.insert(
                key,
                Exemption {
                    reason: str_("reason")?,
                    section: str_("section")?,
                    start: int("start")? as usize,
                },
            );
        }
        Ok(list)
    }

    /// Judges `outcome` for subtune `subtune` of `tune` against the list.
    pub fn verdict(&self, tune: &str, subtune: u16, outcome: &Outcome) -> Verdict {
        let key = (tune.to_owned(), subtune);
        let (passed, text) = match (outcome, self.exemptions.get(&key), self.known.get(&key)) {
            (Outcome::Match { .. }, _, Some(issue)) => (
                false,
                format!("matches; remove it from the known failures ({issue})"),
            ),
            (Outcome::Match { offset }, ..) => (true, format!("ok (offset {offset})")),
            (Outcome::Differs { index }, Some(e), _) if *index >= e.start => (
                true,
                format!(
                    "exempt from write {} (§{}: {})",
                    e.start, e.section, e.reason
                ),
            ),
            (Outcome::Differs { index }, _, Some(issue)) => {
                (true, format!("known failure at write {index} ({issue})"))
            }
            (Outcome::Differs { index }, ..) => (false, format!("differs at write {index}")),
        };
        Verdict { passed, text }
    }

    pub fn exemption(&self, tune: &str, subtune: u16) -> Option<&Exemption> {
        self.exemptions.get(&(tune.to_owned(), subtune))
    }
}

/// How much of each subtune is compared (spec §4.1).
pub const SECONDS: u64 = 60;

/// Writes in the last frame may fall either side of the window's end in one stream only.
const MARGIN: u64 = 20_000;

/// One sampled subtune of a corpus tune.
struct Job {
    name: String,
    path: PathBuf,
    song: u16,
    clock_hz: u64,
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The sampled subtunes of every single-SID PSID in `files/`, in file-name order.
fn jobs(root: &Path) -> Result<Vec<Job>, String> {
    let dir = root.join("files");
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "sid"))
        .collect();
    paths.sort();
    let mut jobs = Vec::new();
    for path in paths {
        let tune = SidFile::parse(&read(&path)?).map_err(|e| format!("{}: {e}", path.display()))?;
        if tune.format != Format::Psid || tune.chips.len() > 1 {
            continue;
        }
        let clock_hz = u64::from(match tune.video_standard {
            VideoStandard::Ntsc => PowerLine::NTSC.clock_hz,
            _ => PowerLine::PAL.clock_hz,
        });
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for song in sample(tune.songs, tune.start_song) {
            jobs.push(Job {
                name: name.clone(),
                path: path.clone(),
                song,
                clock_hz,
            });
        }
    }
    Ok(jobs)
}

fn output(command: &mut Command) -> Result<String, String> {
    let out = command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("{command:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{command:?}: {}", out.status));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("{command:?}: {e}"))
}

/// `vsid`'s dump of `job`, from the cache when it is there.
fn reference(root: &Path, vsid: &Path, cache: &Path, job: &Job) -> Result<String, String> {
    let file = cache.join(format!("{}-{}.txt", job.name, job.song));
    if let Ok(text) = std::fs::read_to_string(&file) {
        return Ok(text);
    }
    let part = file.with_extension("part");
    let roms = root.join("files/ROM");
    let rom = |name: &str| roms.join(name);
    let _ = std::fs::remove_file(&part);
    // vsid exits with 1 when -limitcycles stops it, so only the dump tells whether it ran.
    let mut command = Command::new(vsid);
    command
        .args(["-default", "-console", "-kernal"])
        .arg(rom("kernal.901227-03.bin"))
        .arg("-basic")
        .arg(rom("basic.901226-01.bin"))
        .arg("-chargen")
        .arg(rom("characters.901225-01.bin"))
        .args(["-warp", "-tune", &job.song.to_string()])
        .args(["-limitcycles", &(SECONDS * job.clock_hz).to_string()])
        .args(["-sounddev", "dump", "-soundarg"])
        .arg(&part)
        .arg(&job.path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.status().map_err(|e| format!("{command:?}: {e}"))?;
    if !part.is_file() {
        return Err(format!("{command:?}: wrote no dump"));
    }
    std::fs::rename(&part, &file).map_err(|e| format!("{}: {e}", file.display()))?;
    std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))
}

fn check(root: &Path, sidra: &Path, vsid: &Path, cache: &Path, list: &List, job: &Job) -> Verdict {
    let streams = reference(root, vsid, cache, job).and_then(|vice| {
        let ours = output(
            Command::new(sidra)
                .arg("dump")
                .arg(&job.path)
                .args(["-s", &job.song.to_string(), "--vice-compat"])
                .args(["--duration", &SECONDS.to_string(), "--roms"])
                .arg(root.join("files/ROM")),
        )?;
        let parse = |text: &str| dump::read_vice(text).map_err(|e| format!("{e:?}"));
        Ok((parse(&vice)?, parse(&ours)?))
    });
    match streams {
        Ok((vice, ours)) => {
            let outcome = compare(&vice, &ours, SECONDS * job.clock_hz - MARGIN);
            list.verdict(&job.name, job.song, &outcome)
        }
        Err(e) => Verdict {
            passed: false,
            text: e,
        },
    }
}

/// Compares every sampled subtune of every single-SID PSID in `files/` with `vsid`'s dump,
/// cached in `.cache/t0/`, using the `sidra` binary at `sidra`. Reports one line per subtune;
/// the flag is false when any failed.
pub fn run(root: &Path, sidra: &Path) -> Result<(Vec<String>, bool), String> {
    let pins = crate::oracles::load(&root.join("verification/oracles.toml"))?;
    let vsid = root.join(format!(".tools/vice-{}/bin/vsid", pins.vice.version));
    let exemptions = root.join("verification/t0-exemptions.toml");
    let text = std::fs::read_to_string(&exemptions)
        .map_err(|e| format!("{}: {e}", exemptions.display()))?;
    let list = List::parse(&text)?;
    let cache = root.join(format!(".cache/t0/vice-{}", pins.vice.version));
    std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let jobs = jobs(root)?;
    let verdicts: Vec<Mutex<Option<Verdict>>> = jobs.iter().map(|_| Mutex::new(None)).collect();
    let next = Mutex::new(0);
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
                    let Some(job) = jobs.get(i) else { break };
                    let verdict = check(root, sidra, &vsid, &cache, &list, job);
                    *verdicts[i].lock().unwrap() = Some(verdict);
                }
            });
        }
    });
    let mut passed = true;
    let lines = jobs
        .iter()
        .zip(verdicts)
        .map(|(job, verdict)| {
            let verdict = verdict.into_inner().unwrap().expect("every job ran");
            passed &= verdict.passed;
            format!("verify t0: {} #{}: {}", job.name, job.song, verdict.text)
        })
        .collect();
    Ok((lines, passed))
}

/// Builds the release `sidra` CLI in the workspace at `root` and returns its path.
pub fn build_sidra(root: &Path) -> Result<PathBuf, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "--release", "--quiet", "--package", "sidra-cli"])
        .current_dir(root)
        .status()
        .map_err(|e| format!("cargo build: {e}"))?;
    if !status.success() {
        return Err(format!("cargo build of sidra-cli: {status}"));
    }
    Ok(root.join("target/release/sidra"))
}
