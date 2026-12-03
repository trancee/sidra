//! S3: the illegal opcodes whose result depends on RDY (VIC-II DMA), with a scripted RDY line.

use sidra_cpu::{Bus, Cpu, Regs};

/// Memory with RDY held low during one cycle (counted from 0 at the opcode fetch).
struct ScriptedRdy {
    mem: Vec<u8>,
    cycle: usize,
    low: usize,
    writes: Vec<(u16, u8)>,
}

impl Bus for ScriptedRdy {
    fn read(&mut self, addr: u16) -> u8 {
        self.cycle += 1;
        self.mem[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.cycle += 1;
        self.writes.push((addr, value));
        self.mem[addr as usize] = value;
    }

    fn rdy(&self) -> bool {
        self.cycle != self.low
    }
}

/// Runs one instruction at $0200, with ($80) = $12F0, and RDY low in cycle `low`.
fn run(program: &[u8], regs: Regs, low: usize) -> (Regs, Vec<(u16, u8)>) {
    run_on(Cpu::new, program, regs, low)
}

/// [`run`] on the CPU `new` builds.
fn run_on(
    new: impl Fn(Regs) -> Cpu,
    program: &[u8],
    regs: Regs,
    low: usize,
) -> (Regs, Vec<(u16, u8)>) {
    let mut bus = ScriptedRdy {
        mem: vec![0; 0x10000],
        cycle: 0,
        low,
        writes: Vec::new(),
    };
    bus.mem[0x0200..0x0200 + program.len()].copy_from_slice(program);
    bus.mem[0x80] = 0xF0;
    bus.mem[0x81] = 0x12;
    let mut cpu = new(Regs { pc: 0x0200, ..regs });
    cpu.step(&mut bus);
    while !cpu.at_boundary() {
        cpu.step(&mut bus);
    }
    (cpu.regs, bus.writes)
}

const NEVER: usize = usize::MAX;

/// A = $FF and X = Y = $F1 with base $12F0, so `& (H + 1)` turns $F1 into $11.
fn regs(index_x: u8, index_y: u8) -> Regs {
    Regs {
        a: 0xFF,
        x: index_x,
        y: index_y,
        s: 0xFD,
        ..Regs::default()
    }
}

#[test]
fn store_high_drops_the_and_when_rdy_is_low_in_the_cycle_before_the_write() {
    // (name, program, registers, cycle before the write)
    let cases: [(&str, &[u8], Regs, usize); 5] = [
        ("SHA abs,Y", &[0x9F, 0xF0, 0x12], regs(0xF1, 0x01), 3),
        ("SHX abs,Y", &[0x9E, 0xF0, 0x12], regs(0xF1, 0x01), 3),
        ("SHY abs,X", &[0x9C, 0xF0, 0x12], regs(0x01, 0xF1), 3),
        ("TAS abs,Y", &[0x9B, 0xF0, 0x12], regs(0xF1, 0x01), 3),
        ("SHA (zp),Y", &[0x93, 0x80], regs(0xF1, 0x01), 4),
    ];
    for (name, program, r, before_write) in cases {
        let (_, with_and) = run(program, r, NEVER);
        let (_, dropped) = run(program, r, before_write);
        let (_, earlier) = run(program, r, before_write - 1);

        assert_eq!(with_and, [(0x12F1, 0x11)], "{name} RDY high");
        assert_eq!(dropped, [(0x12F1, 0xF1)], "{name} RDY low before the write");
        assert_eq!(earlier, [(0x12F1, 0x11)], "{name} RDY low earlier");
    }
}

/// VICE testprogs `CPU/shxy/readme.txt`: the high byte after a page crossing is always
/// `V & (H + 1)`, "regardless of whether the value written is V or V & (H+1)".
#[test]
fn store_high_page_crossing_keeps_the_anded_high_byte_when_rdy_drops_the_and() {
    // SHX $12F0,Y with Y = $20 and X = $F1: $F1 & $13 = $11 replaces the high byte.
    let (_, anded) = run(&[0x9E, 0xF0, 0x12], regs(0xF1, 0x20), NEVER);
    let (_, dropped) = run(&[0x9E, 0xF0, 0x12], regs(0xF1, 0x20), 3);

    assert_eq!(anded, [(0x1110, 0x11)]);
    assert_eq!(dropped, [(0x1110, 0xF1)]);
}

/// VICE x64sc (`6510dtvcore.c`) and testprogs `CPU/ane`: `$EF` in regular cycles, with bit 0
/// dropping to `$EE` when RDY stalls the operand fetch.
#[test]
fn ane_drops_bit_0_of_the_constant_when_rdy_is_low_during_the_operand_fetch() {
    let regs = Regs {
        a: 0x00,
        x: 0xFF,
        ..Regs::default()
    };

    let (high, _) = run(&[0x8B, 0xFF], regs, NEVER);
    let (low, _) = run(&[0x8B, 0xFF], regs, 1);

    assert_eq!(high.a, 0xEF);
    assert_eq!(low.a, 0xEE);
}

/// Lorenz's C64: `trap1`–`trap17` record ANE with bits 0 and 4 of the constant clear, so
/// `($C6 | $EE) & $B1 & $1B = 0`, stalled or not.
#[test]
fn ane_takes_a_chosen_constant() {
    let lorenz = |regs| Cpu::new(regs).with_ane_magic(0xEE);
    let regs = Regs {
        a: 0xC6,
        x: 0xB1,
        ..Regs::default()
    };

    let (high, _) = run_on(lorenz, &[0x8B, 0x1B], regs, NEVER);
    let (low, _) = run_on(lorenz, &[0x8B, 0x1B], regs, 1);

    assert_eq!(high.a, 0x00);
    assert_eq!(low.a, 0x00);
}

#[test]
fn lxa_uses_the_same_constant_when_rdy_is_low_during_the_operand_fetch() {
    let regs = Regs::default();

    let (high, _) = run(&[0xAB, 0xFF], regs, NEVER);
    let (low, _) = run(&[0xAB, 0xFF], regs, 1);

    assert_eq!((high.a, high.x), (0xEE, 0xEE));
    assert_eq!((low.a, low.x), (0xEE, 0xEE));
}
