//! nestest in automation mode: the PRG at $8000 and $C000, run from $C000 against `nestest.log`.

use sidra_cpu::{Bus, Cpu, Regs};

/// The registers and cycle count `nestest.log` records before each instruction.
#[derive(PartialEq, Eq)]
struct State {
    pc: u16,
    a: u8,
    x: u8,
    y: u8,
    p: u8,
    s: u8,
    cyc: u64,
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:04X} A:{:02X} X:{:02X} Y:{:02X} P:{:02X} SP:{:02X} CYC:{}",
            self.pc, self.a, self.x, self.y, self.p, self.s, self.cyc
        )
    }
}

impl State {
    fn parse(line: &str) -> Option<Self> {
        let field = |key: &str| {
            line.split_whitespace()
                .find_map(|token| token.strip_prefix(key))
        };
        let hex = |key: &str| u8::from_str_radix(field(key)?, 16).ok();
        Some(Self {
            pc: u16::from_str_radix(line.get(..4)?, 16).ok()?,
            a: hex("A:")?,
            x: hex("X:")?,
            y: hex("Y:")?,
            p: hex("P:")?,
            s: hex("SP:")?,
            cyc: field("CYC:")?.parse().ok()?,
        })
    }
}

/// Flat 64K RAM holding the PRG at $C000; nestest never writes to ROM.
struct Flat(Vec<u8>);

impl Bus for Flat {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.0[addr as usize] = value;
    }
}

/// Runs `prg` on a core without decimal mode, like the 2A03, from the log's reset state (PC
/// $C000, P $24, SP $FD, 7 cycles) and compares every step with `log`. `Ok` holds the number of
/// matching steps; the first divergence reports the log line and our state.
pub fn trace(prg: &[u8], log: &str) -> Result<usize, String> {
    let mut memory = vec![0; 0x10000];
    memory[0xC000..].copy_from_slice(prg);
    let mut bus = Flat(memory);
    let mut cpu = Cpu::new(Regs {
        pc: 0xC000,
        p: 0x24,
        s: 0xFD,
        ..Regs::default()
    })
    .without_decimal();
    let mut cyc = 7;
    let mut steps = 0;
    for (index, line) in log.lines().enumerate() {
        let n = index + 1;
        let expected = State::parse(line).ok_or(format!("line {n}: cannot parse {line:?}"))?;
        let r = cpu.regs;
        let got = State {
            pc: r.pc,
            a: r.a,
            x: r.x,
            y: r.y,
            p: r.p,
            s: r.s,
            cyc,
        };
        if got != expected {
            return Err(format!("line {n} diverges\n  log: {line}\n  got: {got}"));
        }
        loop {
            cpu.step(&mut bus);
            cyc += 1;
            if cpu.at_boundary() {
                break;
            }
        }
        steps = n;
    }
    Ok(steps)
}

/// Fetches and hash-verifies the nestest files (`.cache/suites/nestest/`), then traces the ROM.
pub fn check(root: &std::path::Path) -> Result<String, String> {
    crate::oracles::fetch_suites(root)?;
    let suites = crate::read_toml(&root.join("verification/suites.toml"))?;
    let dir = suites
        .get("nestest")
        .and_then(|n| n.get("path"))
        .and_then(|p| p.as_str())
        .ok_or("suites.toml: missing nestest.path")?;
    let read = |name: &str| {
        let path = root.join(dir).join(name);
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let rom = read("nestest.nes")?;
    let log = String::from_utf8(read("nestest.log")?).map_err(|e| e.to_string())?;
    let steps = trace(prg(&rom)?, &log)?;
    Ok(format!("pass ({steps} steps)"))
}

/// The 16K PRG after the 16-byte iNES header (the pinned hash fixes the layout).
fn prg(rom: &[u8]) -> Result<&[u8], String> {
    rom.get(16..16 + 0x4000)
        .ok_or_else(|| "nestest.nes: truncated PRG".into())
}
