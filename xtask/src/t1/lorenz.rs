//! Wolfgang Lorenz's C64 Emulator Test Suite 2.15 (spec §4.1): each program runs on its own
//! from `READY.` on a cold-booted C64. A test that passes chains to the next one through the
//! KERNAL `LOAD` vector.

use std::path::Path;

use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chips, Config, IDLE_LOOP, Machine, Roms, Sid};

/// The suite reads no SID register.
#[derive(Clone)]
pub struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

pub type C64 = Machine<Vic, Cia, Cia, NoSid>;

/// Cycles a single program may take: the slowest run about a minute on a PAL C64 (≈ 60M).
pub const LIMIT: u64 = 200_000_000;

/// Enough for the KERNAL's RAM test and BASIC's banner (about 2.5M cycles on PAL).
const BOOT_LIMIT: u64 = 5_000_000;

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

/// A PAL C64 (6569, 6526 CIAs) cold-booted to `READY.` with the ROMs in `dir`.
pub fn boot(dir: &Path) -> Result<C64, String> {
    let read = |name: &str| {
        std::fs::read(dir.join(name)).map_err(|e| format!("{}: {e}", dir.join(name).display()))
    };
    let roms = Roms::new(
        &read("basic.901226-01.bin")?,
        &read("kernal.901227-03.bin")?,
        &read("characters.901225-01.bin")?,
    )
    .map_err(|e| e.to_string())?;
    let chips = Chips {
        vic: Vic::new(Revision::Mos6569),
        cia1: Cia::new(CiaModel::Mos6526, Output::Irq),
        cia2: Cia::new(CiaModel::Mos6526, Output::Nmi),
        sid: NoSid,
    };
    let mut c64 = Machine::new(
        Cpu::new(Regs::default()),
        roms,
        Config::default(),
        chips,
        (),
    )
    .map_err(|e| format!("{e:?}"))?;
    c64.cold_boot(BOOT_LIMIT).map_err(|e| e.to_string())?;
    Ok(c64)
}

/// Loads `prg` into a copy of `booted` as `LOAD"…",8` would, types `RUN`, and runs it until
/// it reaches a trap or `limit` cycles have passed.
pub fn run(booted: &C64, prg: &[u8], limit: u64) -> Verdict {
    let mut c64 = booted.clone();
    load(c64.ram_mut(), prg);
    type_keys(c64.ram_mut(), b"RUN\r");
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

/// Copies `prg` to its load address and points BASIC's variable, array and free-space
/// pointers past it, as the KERNAL load and BASIC's relink do.
fn load(ram: &mut [u8], prg: &[u8]) {
    let start = usize::from(u16::from_le_bytes([prg[0], prg[1]]));
    let body = &prg[2..];
    ram[start..start + body.len()].copy_from_slice(body);
    let [lo, hi] = ((start + body.len()) as u16).to_le_bytes();
    for pointer in [0x2D, 0x2F, 0x31] {
        ram[pointer] = lo;
        ram[pointer + 1] = hi;
    }
}

/// Puts `keys` (PETSCII, at most 10) into the KERNAL keyboard buffer.
fn type_keys(ram: &mut [u8], keys: &[u8]) {
    ram[0x0277..0x0277 + keys.len()].copy_from_slice(keys);
    ram[0xC6] = keys.len() as u8;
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
