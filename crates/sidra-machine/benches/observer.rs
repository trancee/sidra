//! U11: the scheduler's cycle rate with the observer disabled, on SID writes and on all I/O.
//!
//! `cargo bench -p sidra-machine --bench observer` prints the result; add `-- --save` to
//! retain it with its environment in `verification/bench/machine-observer.json`.

use std::hint::black_box;
use std::process::Command;
use std::time::Instant;

use sidra_cpu::{Cpu, Regs};
use sidra_machine::{Chip, Chips, Config, Lines, Machine, Observer, Roms, Sid, Video};

const CYCLES: u64 = 20_000_000;
const RUNS: usize = 5;

struct Idle;

impl Video for Idle {}

impl Chip for Idle {
    fn tick(&mut self, cycle: u64, lines: &mut Lines) {
        black_box((cycle, lines));
    }

    fn read(&mut self, addr: u16) -> u8 {
        addr as u8
    }

    fn write(&mut self, addr: u16, value: u8) {
        black_box((addr, value));
    }
}

struct NullSid;

impl Sid for NullSid {
    fn catch_up(&mut self, cycle: u64) {
        black_box(cycle);
    }

    fn read(&mut self, _chip: u8, _reg: u8) -> u8 {
        0
    }

    fn write(&mut self, chip: u8, reg: u8, value: u8) {
        black_box((chip, reg, value));
    }
}

#[derive(Default)]
struct Count<const ALL: bool>(u64);

impl<const ALL: bool> Observer for Count<ALL> {
    fn sid_write(&mut self, cycle: u64, chip: u8, reg: u8, value: u8) {
        self.0 += black_box(cycle ^ u64::from(chip) ^ u64::from(reg) ^ u64::from(value)) & 1;
    }

    fn io(&mut self, cycle: u64, addr: u16, value: u8, _write: bool) {
        if ALL {
            self.0 += black_box(cycle ^ u64::from(addr) ^ u64::from(value)) & 1;
        }
    }
}

/// A player-like loop: `INX; STX $D400; LDA $DC0D; STA $D418; JMP $0200` (17 cycles, two SID
/// writes and a CIA read).
const PROGRAM: [u8; 13] = [
    0xE8, 0x8E, 0x00, 0xD4, 0xAD, 0x0D, 0xDC, 0x8D, 0x18, 0xD4, 0x4C, 0x00, 0x02,
];

/// Best-of-`RUNS` φ2 cycles per second.
fn rate<O: Observer>(observer: impl Fn() -> O) -> f64 {
    (0..RUNS)
        .map(|_| {
            let cpu = Cpu::new(Regs {
                pc: 0x0200,
                ..Regs::default()
            });
            let roms = Roms::new(&[0; 0x2000], &[0; 0x2000], &[0; 0x1000]).unwrap();
            let chips = Chips {
                vic: Idle,
                cia1: Idle,
                cia2: Idle,
                sid: NullSid,
            };
            let mut m = Machine::new(cpu, roms, Config::default(), chips, observer()).unwrap();
            m.ram_mut()[0x0200..0x0200 + PROGRAM.len()].copy_from_slice(&PROGRAM);
            let start = Instant::now();
            m.run(CYCLES);
            black_box(m.observer());
            CYCLES as f64 / start.elapsed().as_secs_f64()
        })
        .fold(0.0, f64::max)
}

fn output(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn cpu_model() -> String {
    if cfg!(target_os = "macos") {
        output("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else {
        std::fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("model name"))
                    .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_owned())
            })
            .unwrap_or_else(|| "unknown".to_owned())
    }
}

fn main() {
    let off = rate(|| ());
    let sid = rate(Count::<false>::default);
    let all = rate(Count::<true>::default);
    let report = format!(
        r#"{{
  "schema": "sidra-bench/1",
  "bench": "machine-observer",
  "unit": "phi2 cycles per second (best of {RUNS} runs of {CYCLES} cycles)",
  "results": {{ "observer_off": {off:.0}, "sid_writes": {sid:.0}, "all_io": {all:.0} }},
  "environment": {{
    "cpu": "{cpu}",
    "os": "{os}",
    "arch": "{arch}",
    "rustc": "{rustc}",
    "commit": "{commit}"
  }}
}}
"#,
        cpu = cpu_model(),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        rustc = output("rustc", &["-V"]),
        commit = output("git", &["rev-parse", "--short", "HEAD"]),
    );
    print!("{report}");
    if std::env::args().any(|a| a == "--save") {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../verification/bench");
        std::fs::create_dir_all(dir).expect("create verification/bench");
        std::fs::write(format!("{dir}/machine-observer.json"), report).expect("write the result");
    }
}
