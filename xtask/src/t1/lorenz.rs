//! Wolfgang Lorenz's C64 Emulator Test Suite 2.15 (spec §4.1): each program runs on its own
//! from `READY.` on a cold-booted C64. A test that passes chains to the next one through the
//! KERNAL `LOAD` vector.

use std::path::Path;

use sidra_cpu::{Cpu, Regs};
use sidra_machine::IDLE_LOOP;
use sidra_machine::cia::CiaModel;
use sidra_machine::vic::Revision;
use sidra_sid::Model;

pub use super::C64;

/// Cycles a single program may take: the slowest run about a minute on a PAL C64 (≈ 60M).
pub const LIMIT: u64 = 200_000_000;

/// The KERNAL `LOAD` vector a passing test jumps to for the next one.
const LOAD: u16 = 0xFFD5;
/// The KERNAL `GETIN` vector a failing test polls for a key to continue.
const GETIN: u16 = 0xFFE4;
/// The KERNAL `CHROUT` vector every test prints through.
const CHROUT: u16 = 0xFFD2;
/// BASIC's statement loop: it first runs when the typed `RUN` executes, so the key-wait loop
/// is reached again only once the program has ended.
const NEWSTT: u16 = 0xA7AE;

/// How a program ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    /// Waiting for a key after an error, with everything printed so far.
    Fail(String),
    /// Back at `READY.` (the last program, `finish`, ends there), with everything printed.
    Ready(String),
    /// Still running after the cycle limit.
    Timeout,
}

/// A PAL C64 (6569, 6526 CIAs) cold-booted to `READY.` with the ROMs in `dir`. Its CPU has
/// the ANE constant of Lorenz's own C64, which his `trap` results record.
pub fn boot(dir: &Path) -> Result<C64, String> {
    let cpu = Cpu::new(Regs::default()).with_ane_magic(0xEE);
    super::boot(
        dir,
        cpu,
        CiaModel::Mos6526,
        Revision::Mos6569,
        Model::Mos6581,
    )
}

/// Loads `prg` into a copy of `booted` as `LOAD"…",8` would, types `RUN`, and runs it until
/// it reaches a trap or `limit` cycles have passed.
pub fn run(booted: &C64, prg: &[u8], limit: u64) -> Verdict {
    let mut c64 = booted.clone();
    if let Err(e) = c64.autostart(prg) {
        return Verdict::Fail(e.to_string());
    }
    let mut printed = String::new();
    let mut end = None;
    let mut started = false;
    c64.run_until(limit, |c64| {
        let regs = &c64.cpu.regs;
        // `trap16`/`trap17` run code under the KERNAL, where these addresses are RAM.
        if c64.kernal_mapped() {
            match regs.pc {
                NEWSTT => started = true,
                IDLE_LOOP if started => end = Some(IDLE_LOOP),
                CHROUT => printed.extend(ascii(regs.a)),
                LOAD | GETIN => end = Some(regs.pc),
                _ => {}
            }
        }
        end.is_some()
    });
    match end {
        Some(LOAD) => Verdict::Pass,
        Some(IDLE_LOOP) => Verdict::Ready(printed),
        Some(_) => Verdict::Fail(printed),
        None => Verdict::Timeout,
    }
}

/// A printed PETSCII character as ASCII: RETURN as a newline, control codes dropped.
fn ascii(petscii: u8) -> Option<char> {
    match petscii {
        0x0D => Some('\n'),
        0x20..=0x5F => Some(char::from(petscii)),
        0xC1..=0xDA => Some(char::from(petscii - 0x80)),
        _ => None,
    }
}

/// Runs every program in the `[lorenz]` suite of `verification/suites.toml` with the ROMs in
/// `files/ROM/`, spread over the available cores, and reports one line per program, excluded
/// ones included. The flag is false when any program failed.
pub fn check(root: &Path) -> Result<(Vec<String>, bool), String> {
    let suites = crate::read_toml(&root.join("verification/suites.toml"))?;
    // The preflight pins the committed `suites.toml`; a workspace without the suite runs none.
    let Some(lorenz) = suites.get("lorenz").and_then(|l| l.as_table()) else {
        return Ok((Vec::new(), true));
    };
    let dir = root.join(
        lorenz
            .get("path")
            .and_then(|p| p.as_str())
            .ok_or("suites.toml: missing lorenz.path")?,
    );
    let empty = toml::Table::new();
    let excluded = lorenz
        .get("excluded")
        .and_then(|e| e.as_table())
        .unwrap_or(&empty);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        // Programs have bare names; the sources are `.asm` and the notes a `.txt`.
        .filter(|name| !name.contains(['.', ' ']) && !excluded.contains_key(name))
        .collect();
    names.sort();
    let booted = boot(&root.join("files/ROM"))?;
    let results = run_all(&booted, &dir, &names)?;
    let mut ok = true;
    let mut lines: Vec<String> = names
        .iter()
        .zip(results)
        .map(|(name, verdict)| {
            let result = match (name.as_str(), verdict) {
                (_, Verdict::Pass) => "pass".to_string(),
                ("finish", Verdict::Ready(out)) if out.contains("COMPLETED") => "pass".into(),
                (_, Verdict::Timeout) => format!("FAIL (still running after {LIMIT} cycles)"),
                (_, Verdict::Fail(out) | Verdict::Ready(out)) => {
                    format!("FAIL: {}", out.trim().replace('\n', " | "))
                }
            };
            ok &= result == "pass";
            format!("verify t1: lorenz {name}: {result}")
        })
        .collect();
    for (name, reason) in excluded {
        let reason = reason.as_str().unwrap_or_default();
        lines.push(format!("verify t1: lorenz {name}: excluded ({reason})"));
    }
    Ok((lines, ok))
}

/// Runs `names` from `dir` on one thread per core, each from its own copy of `booted`.
fn run_all(booted: &C64, dir: &Path, names: &[String]) -> Result<Vec<Verdict>, String> {
    let prgs = names
        .iter()
        .map(|name| std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut verdicts = vec![Verdict::Timeout; prgs.len()];
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(prg) = prgs.get(i) else { break done };
                        done.push((i, run(booted, prg, LIMIT)));
                    }
                })
            })
            .collect();
        for worker in workers {
            for (i, verdict) in worker.join().expect("a Lorenz worker panicked") {
                verdicts[i] = verdict;
            }
        }
    });
    Ok(verdicts)
}
