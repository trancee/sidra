//! Klaus Dormann's 6502 test suites: listing parsing, loading and trap-detecting runs.

use sidra_cpu::{Bus, Cpu, Regs};

/// An AS65 listing (`.lst`): the source column starts at 24, labels flush with it.
pub struct Listing<'a> {
    text: &'a str,
}

impl<'a> Listing<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text }
    }

    /// The value of `name` (a code label's address or an `=` constant): the first source line
    /// that starts with it is its definition.
    pub fn label(&self, name: &str) -> Option<u16> {
        self.lines().find_map(|(address, source)| {
            let label = source.split_whitespace().next()?;
            (label == name).then_some(address?)
        })
    }

    /// The `jmp *` trap the first `success` macro invocation expands to.
    pub fn success(&self) -> Option<u16> {
        let mut lines = self.lines();
        lines.find(|(_, source)| {
            source.starts_with(' ') && source.split_whitespace().next() == Some("success")
        })?;
        lines.find_map(|(address, _)| address)
    }

    /// The address of the first assembled byte.
    fn origin(&self) -> Option<u16> {
        self.text
            .lines()
            .find(|line| line.get(4..7) == Some(" : "))
            .and_then(|line| u16::from_str_radix(&line[..4], 16).ok())
    }

    /// Each line's address column (if any) and its source column.
    fn lines(&self) -> impl Iterator<Item = (Option<u16>, &'a str)> {
        self.text.lines().map(|line| {
            let address = line.get(..4).and_then(|a| u16::from_str_radix(a, 16).ok());
            (address, line.get(24..).unwrap_or(""))
        })
    }
}

/// How a suite signals that it finished.
#[derive(Clone, Copy, Debug)]
pub enum End {
    /// A `jmp *` reached only when every test passed.
    Trap(u16),
    /// The code reaches `at` either way; the byte at `error` is zero when every test passed.
    Done { at: u16, error: u16 },
}

/// A suite image ready to run: 64 KiB of memory, the entry point and its end condition.
pub struct Program {
    pub memory: Vec<u8>,
    pub entry: u16,
    pub end: End,
    /// The interrupt feedback port: bit 0 drives IRQ, bit 1 NMI (set = asserted). It reads
    /// back the last value written and starts cleared, as a port does after reset.
    pub port: Option<u16>,
}

impl Program {
    /// Replaces the branch-to-self trap at `at` with two NOPs, so the run continues past it.
    pub fn nop_trap(&mut self, at: u16) -> Result<(), String> {
        let at = at as usize;
        match self.memory.get_mut(at..at + 2) {
            Some(trap) if trap[0] & 0x1F == 0x10 && trap[1] == 0xFE => {
                trap.copy_from_slice(&[0xEA, 0xEA]);
                Ok(())
            }
            _ => Err(format!("${at:04X} is not a branch-to-self trap")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    /// Stuck (a self-loop or JAM) or finished with an error, at `pc`.
    Fail {
        pc: u16,
    },
    Timeout,
}

/// Runs `program` for at most `budget` cycles.
pub fn run(program: Program, budget: u64) -> Verdict {
    let mut board = Board {
        memory: program.memory,
        port: program.port,
    };
    if let Some(port) = board.port {
        board.memory[port as usize] = 0;
    }
    let mut cpu = Cpu::new(Regs {
        pc: program.entry,
        ..Regs::default()
    });
    let mut last = None;
    for _ in 0..budget {
        if cpu.at_boundary() {
            let pc = cpu.regs.pc;
            match program.end {
                End::Trap(at) if pc == at => return Verdict::Pass,
                End::Done { at, error } if pc == at => {
                    return match board.memory[error as usize] {
                        0 => Verdict::Pass,
                        _ => Verdict::Fail { pc },
                    };
                }
                // A jammed CPU's PC is one past the JAM opcode.
                _ if cpu.halted().is_some() => {
                    return Verdict::Fail {
                        pc: pc.wrapping_sub(1),
                    };
                }
                _ if last == Some(pc) => return Verdict::Fail { pc },
                _ => last = Some(pc),
            }
        }
        cpu.step(&mut board);
    }
    Verdict::Timeout
}

struct Board {
    memory: Vec<u8>,
    port: Option<u16>,
}

impl Board {
    fn line(&self, bit: u8) -> bool {
        self.port
            .is_some_and(|port| self.memory[port as usize] & bit != 0)
    }
}

impl Bus for Board {
    fn read(&mut self, addr: u16) -> u8 {
        self.memory[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.memory[addr as usize] = value;
    }

    fn irq(&self) -> bool {
        self.line(1)
    }

    fn nmi(&self) -> bool {
        self.line(2)
    }
}

/// Cycles a suite may take before it is reported as timed out (the functional test needs ~100M).
pub const BUDGET: u64 = 200_000_000;

/// Loads `<dir>/<name>.bin` at the first address `<name>.lst` assembles to, taking the entry,
/// end condition and feedback port from the listing.
pub fn load(dir: &std::path::Path, name: &str) -> Result<Program, String> {
    let read = |ext: &str| {
        let path = dir.join(format!("{name}.{ext}"));
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let (bin, lst) = (read("bin")?, read("lst")?);
    let text = String::from_utf8_lossy(&lst);
    let listing = Listing::new(&text);
    let origin = listing.origin().ok_or(format!("{name}.lst: no code"))?;
    let mut memory = vec![0; 0x10000];
    let base = origin as usize;
    memory
        .get_mut(base..base + bin.len())
        .ok_or(format!("{name}.bin: does not fit at ${base:04X}"))?
        .copy_from_slice(&bin);
    let end = match (
        listing.success(),
        listing.label("DONE"),
        listing.label("ERROR"),
    ) {
        (Some(trap), _, _) => End::Trap(trap),
        (None, Some(at), Some(error)) => End::Done { at, error },
        _ => return Err(format!("{name}.lst: no success trap or DONE/ERROR")),
    };
    Ok(Program {
        memory,
        entry: listing.label("start").unwrap_or(origin),
        end,
        port: listing.label("I_port"),
    })
}

fn describe(verdict: Verdict) -> String {
    match verdict {
        Verdict::Pass => "pass".into(),
        Verdict::Fail { pc } => format!("fail at ${pc:04X}"),
        Verdict::Timeout => format!("timeout after {BUDGET} cycles"),
    }
}

/// Runs suite `name` and describes the result, `Err` on a failure. With `nmos_traps` (traps the
/// listing documents as failing on a real NMOS 6502) the suite must stop at the first, then pass
/// once every one of them is skipped.
pub fn check(dir: &std::path::Path, name: &str, nmos_traps: &[u16]) -> Result<String, String> {
    let verdict = run(load(dir, name)?, BUDGET);
    let Some(&first) = nmos_traps.first() else {
        return match verdict {
            Verdict::Pass => Ok(describe(verdict)),
            _ => Err(describe(verdict)),
        };
    };
    if verdict != (Verdict::Fail { pc: first }) {
        return Err(format!(
            "{} (expected the NMOS trap at ${first:04X})",
            describe(verdict)
        ));
    }
    let mut program = load(dir, name)?;
    for &trap in nmos_traps {
        program.nop_trap(trap)?;
    }
    let skipped: Vec<_> = nmos_traps.iter().map(|t| format!("${t:04X}")).collect();
    let skipped = skipped.join(", ");
    match run(program, BUDGET) {
        Verdict::Pass => Ok(format!(
            "pass (NMOS: stops at ${first:04X}; passes with {skipped} skipped)"
        )),
        verdict => Err(format!("{} with {skipped} skipped", describe(verdict))),
    }
}
