//! VICE testprogs (spec §4.1): every exitcode row of `testbench/x64sc-testlist.txt` under
//! `CPU/`, `CIA/`, `interrupts/` and `SID/` runs after a cold boot on the CIA models, VIC-II
//! and SID it names, and passes when its `$D7FF` exit code matches the row's expectation. Rows
//! without a CIA option run on both the 6526 and the 6526A; rows without a SID option on the
//! 6581.

use std::path::Path;

use sidra_cpu::{Cpu, Regs};
use sidra_machine::TestOutcome;
use sidra_machine::cia::CiaModel;
use sidra_machine::vic::Revision;
use sidra_sid::Model;

use super::C64;

/// The directories in scope, relative to the testprogs root.
const SCOPE: [&str; 4] = ["CPU/", "CIA/", "interrupts/", "SID/"];

/// What a row expects of its run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// Exit code 0.
    Pass,
    /// Any other exit code (`expect:error`).
    Error,
    /// No exit code within the limit (`expect:timeout`).
    Timeout,
}

/// One run of a testprog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Relative to the testprogs root, without the trailing slash.
    pub dir: String,
    /// Empty when the row runs a mounted image instead.
    pub prg: String,
    pub limit: u64,
    pub cia: CiaModel,
    pub vic: Revision,
    pub expect: Expect,
    /// The disk or cartridge image the row mounts, relative to the testprogs root.
    pub mount: Option<String>,
    pub sid: Model,
}

/// The in-scope exitcode rows of a testlist, one per CIA model a row runs on.
pub fn parse(testlist: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for (number, line) in testlist.lines().enumerate() {
        let at = |e: String| format!("testlist line {}: {e}", number + 1);
        let mut fields = line.splitn(5, ',');
        let (Some(dir), Some(prg), Some("exitcode"), Some(limit)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Some(dir) = dir.strip_prefix("../") else {
            continue;
        };
        if !SCOPE.iter().any(|scope| dir.starts_with(scope)) {
            continue;
        }
        let dir = dir.trim_end_matches('/');
        let limit = limit
            .parse()
            .map_err(|_| at(format!("bad cycle limit {limit}")))?;
        let mut cias = vec![CiaModel::Mos6526, CiaModel::Mos6526A];
        let mut vic = Revision::Mos6569;
        let mut expect = Expect::Pass;
        let mut mount = None;
        let mut sid = Model::Mos6581;
        let options = fields.next().unwrap_or_default();
        // A comment is the last option and may itself hold commas.
        let options = options.split_once("comment:").map_or(options, |(o, _)| o);
        for option in options.split(',').filter(|o| !o.is_empty()) {
            match option {
                "cia-old" => cias = vec![CiaModel::Mos6526],
                "cia-new" => cias = vec![CiaModel::Mos6526A],
                "vicii-pal" => vic = Revision::Mos6569,
                "vicii-ntsc" => vic = Revision::Mos6567R8,
                "vicii-ntscold" => vic = Revision::Mos6567R56A,
                "sid-old" => sid = Model::Mos6581,
                "sid-new" => sid = Model::Mos8580,
                "expect:error" => expect = Expect::Error,
                "expect:timeout" => expect = Expect::Timeout,
                _ if option.starts_with("mount") && option.contains(':') => {
                    let image = option.split_once(':').map_or("", |(_, image)| image);
                    mount = Some(format!("{dir}/{image}"));
                }
                _ => return Err(at(format!("unknown option {option}"))),
            }
        }
        rows.extend(cias.into_iter().map(|cia| Row {
            dir: dir.to_string(),
            prg: prg.to_string(),
            limit,
            cia,
            vic,
            expect,
            mount: mount.clone(),
            sid,
        }));
    }
    Ok(rows)
}

/// Runs `row` from the testprogs root `dir` on a copy of `booted` and reports `pass` or why
/// it failed.
pub fn run(booted: &C64, dir: &Path, row: &Row) -> String {
    let path = dir.join(&row.dir).join(&row.prg);
    let prg = match std::fs::read(&path) {
        Ok(prg) => prg,
        Err(e) => return format!("FAIL ({}: {e})", path.display()),
    };
    let mut c64 = booted.clone();
    if let Err(e) = c64.autostart(&prg) {
        return format!("FAIL ({e})");
    }
    let outcome = c64.run_test(row.limit);
    let got = match outcome {
        TestOutcome::Exit(0) => Expect::Pass,
        TestOutcome::Exit(_) => Expect::Error,
        TestOutcome::Timeout => Expect::Timeout,
    };
    if got == row.expect {
        return "pass".to_string();
    }
    let got = match outcome {
        TestOutcome::Exit(code) => format!("exit ${code:02X}"),
        TestOutcome::Timeout => format!("timeout after {} cycles", row.limit),
    };
    let expected = match row.expect {
        Expect::Pass => "a pass",
        Expect::Error => "an error",
        Expect::Timeout => "a timeout",
    };
    format!("FAIL ({got}, expected {expected})")
}

fn label(row: &Row) -> String {
    let cia = match row.cia {
        CiaModel::Mos6526 => "6526",
        CiaModel::Mos6526A => "6526A",
    };
    let vic = match row.vic {
        Revision::Mos6569 => "PAL",
        Revision::Mos6567R8 => "NTSC",
        Revision::Mos6567R56A => "NTSC-old",
    };
    if !row.dir.starts_with("SID/") {
        return format!("{}/{} [{cia}, {vic}]", row.dir, row.prg);
    }
    let sid = match row.sid {
        Model::Mos6581 => "6581",
        Model::Mos8580 => "8580",
    };
    format!("{}/{} [{cia}, {vic}, {sid}]", row.dir, row.prg)
}

/// Runs every in-scope row of the cached testlist; images and programs listed under
/// `[vice-testprogs] excluded` in `suites.toml` are reported once with their reason.
pub fn check(root: &Path) -> Result<(Vec<String>, bool), String> {
    let suites = crate::read_toml(&root.join("verification/suites.toml"))?;
    // The preflight pins the committed `suites.toml`; a workspace without the suite runs none.
    let Some(suite) = suites.get("vice-testprogs").and_then(|s| s.as_table()) else {
        return Ok((Vec::new(), true));
    };
    let empty = toml::Table::new();
    let excluded = suite
        .get("excluded")
        .and_then(|e| e.as_table())
        .unwrap_or(&empty);
    let oracles = crate::oracles::load(&root.join("verification/oracles.toml"))?;
    let dir = root.join(format!(
        ".cache/vice-testprogs-r{}",
        oracles.testprogs.revision
    ));
    let testlist = dir.join("testbench/x64sc-testlist.txt");
    let testlist =
        std::fs::read_to_string(&testlist).map_err(|e| format!("{}: {e}", testlist.display()))?;
    let mut ok = true;
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    for row in parse(&testlist)? {
        match &row.mount {
            _ if excluded.contains_key(&format!("{}/{}", row.dir, row.prg)) => {}
            Some(image) if excluded.contains_key(image) => {}
            Some(image) => {
                ok = false;
                lines.push(format!(
                    "verify t1: vice {}: FAIL (mounts {image}, which is not excluded)",
                    label(&row)
                ));
            }
            None if row.sid == Model::Mos8580 => lines.push(format!(
                "verify t1: vice {}: deferred (the 8580 gate is M7)",
                label(&row)
            )),
            None => rows.push(row),
        }
    }
    let mut machines: Vec<((CiaModel, Revision, Model), C64)> = Vec::new();
    for row in &rows {
        if !machines
            .iter()
            .any(|(key, _)| *key == (row.cia, row.vic, row.sid))
        {
            let c64 = super::boot(
                &root.join("files/ROM"),
                Cpu::new(Regs::default()),
                row.cia,
                row.vic,
                row.sid,
            )?;
            machines.push(((row.cia, row.vic, row.sid), c64));
        }
    }
    let booted = |row: &Row| {
        &machines
            .iter()
            .find(|(key, _)| *key == (row.cia, row.vic, row.sid))
            .expect("every combination is booted")
            .1
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut results = vec![String::new(); rows.len()];
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(row) = rows.get(i) else { break done };
                        done.push((i, run(booted(row), &dir, row)));
                    }
                })
            })
            .collect();
        for worker in workers {
            for (i, result) in worker.join().expect("a testprog worker panicked") {
                results[i] = result;
            }
        }
    });
    for (row, result) in rows.iter().zip(results) {
        ok &= result == "pass";
        lines.push(format!("verify t1: vice {}: {result}", label(row)));
    }
    for (image, reason) in excluded {
        let reason = reason.as_str().unwrap_or_default();
        lines.push(format!("verify t1: vice {image}: excluded ({reason})"));
    }
    Ok((lines, ok))
}
