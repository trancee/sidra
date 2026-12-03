//! S1: per-cycle bus traces against the tables in `docs/64doc.txt`.

use sidra_cpu::{Bus, Cpu, Regs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rw {
    R,
    W,
}

struct TraceBus {
    mem: Vec<u8>,
    log: Vec<(u16, Rw, u8)>,
}

impl Bus for TraceBus {
    fn read(&mut self, addr: u16) -> u8 {
        let value = self.mem[addr as usize];
        self.log.push((addr, Rw::R, value));
        value
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.mem[addr as usize] = value;
        self.log.push((addr, Rw::W, value));
    }
}

/// Patterned memory with the zero-page pointers used by the indirect modes:
/// ($10) = $1340 and ($F1) = $1350 for (zp,X); ($80) = $12F0 for (zp),Y.
fn fixture() -> Vec<u8> {
    let mut mem: Vec<u8> = (0..0x10000u32).map(|a| (a ^ (a >> 8)) as u8).collect();
    for (addr, value) in [
        (0x10, 0x40),
        (0x11, 0x13),
        (0xF1, 0x50),
        (0xF2, 0x13),
        (0x80, 0xF0),
        (0x81, 0x12),
    ] {
        mem[addr] = value;
    }
    mem
}

/// Runs the instruction at $0200 to its last cycle and returns the bus log.
fn trace(program: &[u8], regs: Regs) -> Vec<(u16, Rw, u8)> {
    let mut mem = fixture();
    mem[0x0200..0x0200 + program.len()].copy_from_slice(program);
    let mut bus = TraceBus {
        mem,
        log: Vec::new(),
    };
    let mut cpu = Cpu::new(Regs { pc: 0x0200, ..regs });
    cpu.step(&mut bus);
    while !cpu.at_boundary() {
        cpu.step(&mut bus);
    }
    bus.log
}

#[test]
fn lda_immediate_fetches_opcode_then_value() {
    let log = trace(&[0xA9, 0x42], Regs::default());

    assert_eq!(log, [(0x0200, Rw::R, 0xA9), (0x0201, Rw::R, 0x42)]);
}

#[derive(Clone, Copy, Debug)]
enum M {
    Imm,
    Zp,
    Zpx,
    Zpy,
    Abs,
    Absx,
    Absy,
    Izx,
    Izy,
}

use M::*;

/// Legal read instructions in scope, from the opcode matrix in `docs/64doc.txt`.
/// Opcodes by addressing mode.
type Modes = &'static [(u8, M)];

const READS: &[(&str, Modes)] = &[
    (
        "ORA",
        &[
            (0x09, Imm),
            (0x05, Zp),
            (0x15, Zpx),
            (0x0D, Abs),
            (0x1D, Absx),
            (0x19, Absy),
            (0x01, Izx),
            (0x11, Izy),
        ],
    ),
    (
        "AND",
        &[
            (0x29, Imm),
            (0x25, Zp),
            (0x35, Zpx),
            (0x2D, Abs),
            (0x3D, Absx),
            (0x39, Absy),
            (0x21, Izx),
            (0x31, Izy),
        ],
    ),
    (
        "EOR",
        &[
            (0x49, Imm),
            (0x45, Zp),
            (0x55, Zpx),
            (0x4D, Abs),
            (0x5D, Absx),
            (0x59, Absy),
            (0x41, Izx),
            (0x51, Izy),
        ],
    ),
    (
        "ADC",
        &[
            (0x69, Imm),
            (0x65, Zp),
            (0x75, Zpx),
            (0x6D, Abs),
            (0x7D, Absx),
            (0x79, Absy),
            (0x61, Izx),
            (0x71, Izy),
        ],
    ),
    (
        "LDA",
        &[
            (0xA9, Imm),
            (0xA5, Zp),
            (0xB5, Zpx),
            (0xAD, Abs),
            (0xBD, Absx),
            (0xB9, Absy),
            (0xA1, Izx),
            (0xB1, Izy),
        ],
    ),
    (
        "CMP",
        &[
            (0xC9, Imm),
            (0xC5, Zp),
            (0xD5, Zpx),
            (0xCD, Abs),
            (0xDD, Absx),
            (0xD9, Absy),
            (0xC1, Izx),
            (0xD1, Izy),
        ],
    ),
    (
        "SBC",
        &[
            (0xE9, Imm),
            (0xE5, Zp),
            (0xF5, Zpx),
            (0xED, Abs),
            (0xFD, Absx),
            (0xF9, Absy),
            (0xE1, Izx),
            (0xF1, Izy),
        ],
    ),
    (
        "LDX",
        &[
            (0xA2, Imm),
            (0xA6, Zp),
            (0xB6, Zpy),
            (0xAE, Abs),
            (0xBE, Absy),
        ],
    ),
    (
        "LDY",
        &[
            (0xA0, Imm),
            (0xA4, Zp),
            (0xB4, Zpx),
            (0xAC, Abs),
            (0xBC, Absx),
        ],
    ),
    ("CPX", &[(0xE0, Imm), (0xE4, Zp), (0xEC, Abs)]),
    ("CPY", &[(0xC0, Imm), (0xC4, Zp), (0xCC, Abs)]),
    ("BIT", &[(0x24, Zp), (0x2C, Abs)]),
];

/// Legal write instructions in scope and the register each one stores.
const WRITES: &[(&str, char, Modes)] = &[
    (
        "STA",
        'a',
        &[
            (0x85, Zp),
            (0x95, Zpx),
            (0x8D, Abs),
            (0x9D, Absx),
            (0x99, Absy),
            (0x81, Izx),
            (0x91, Izy),
        ],
    ),
    ("STX", 'x', &[(0x86, Zp), (0x96, Zpy), (0x8E, Abs)]),
    ("STY", 'y', &[(0x84, Zp), (0x94, Zpx), (0x8C, Abs)]),
];

/// Implied instructions in scope: TAX TAY TXA TYA TSX TXS INX INY DEX DEY CLC SEC CLI SEI CLV CLD SED NOP.
const IMPLIED: &[u8] = &[
    0xAA, 0xA8, 0x8A, 0x98, 0xBA, 0x9A, 0xE8, 0xC8, 0xCA, 0x88, 0x18, 0x38, 0x58, 0x78, 0xB8, 0xD8,
    0xF8, 0xEA,
];

fn program(opcode: u8, mode: M) -> Vec<u8> {
    match mode {
        Imm => vec![opcode, 0x42],
        Zp | Zpx | Zpy | Izx => vec![opcode, 0xF0],
        Izy => vec![opcode, 0x80],
        Abs | Absx | Absy => vec![opcode, 0xF0, 0x12],
    }
}

/// Addresses of each cycle per `docs/64doc.txt`, with both index registers at $20 (page
/// crossing) or $01 (no crossing). The last address is the effective-address access.
fn addresses(mode: M, crossing: bool, write: bool) -> Vec<u16> {
    let mut seq = match (mode, crossing) {
        (Imm, _) => vec![0x0200, 0x0201],
        (Zp, _) => vec![0x0200, 0x0201, 0x00F0],
        (Zpx | Zpy, true) => vec![0x0200, 0x0201, 0x00F0, 0x0010],
        (Zpx | Zpy, false) => vec![0x0200, 0x0201, 0x00F0, 0x00F1],
        (Abs, _) => vec![0x0200, 0x0201, 0x0202, 0x12F0],
        (Absx | Absy, true) => vec![0x0200, 0x0201, 0x0202, 0x1210, 0x1310],
        (Absx | Absy, false) => vec![0x0200, 0x0201, 0x0202, 0x12F1],
        (Izx, true) => vec![0x0200, 0x0201, 0x00F0, 0x0010, 0x0011, 0x1340],
        (Izx, false) => vec![0x0200, 0x0201, 0x00F0, 0x00F1, 0x00F2, 0x1350],
        (Izy, true) => vec![0x0200, 0x0201, 0x0080, 0x0081, 0x1210, 0x1310],
        (Izy, false) => vec![0x0200, 0x0201, 0x0080, 0x0081, 0x12F1],
    };
    // Indexed writes always read the (possibly unfixed) address first.
    if write && !crossing && matches!(mode, Absx | Absy | Izy) {
        seq.insert(seq.len() - 1, 0x12F1);
    }
    seq
}

fn regs(index: u8) -> Regs {
    Regs {
        a: 0xA5,
        x: index,
        y: index,
        s: 0xFD,
        p: 0x24,
        pc: 0,
    }
}

#[test]
fn read_instructions_follow_the_64doc_cycle_tables() {
    let mem = fixture();
    for (name, opcodes) in READS {
        for &(opcode, mode) in *opcodes {
            for crossing in [true, false] {
                let prog = program(opcode, mode);
                let expected: Vec<_> = addresses(mode, crossing, false)
                    .into_iter()
                    .map(|a| {
                        let pc_byte = (a as usize).checked_sub(0x0200).and_then(|i| prog.get(i));
                        (a, Rw::R, *pc_byte.unwrap_or(&mem[a as usize]))
                    })
                    .collect();

                let log = trace(&prog, regs(if crossing { 0x20 } else { 0x01 }));

                assert_eq!(
                    log, expected,
                    "{name} {opcode:#04x} {mode:?} crossing={crossing}"
                );
            }
        }
    }
}

#[test]
fn write_instructions_follow_the_64doc_cycle_tables() {
    let mem = fixture();
    for (name, reg, opcodes) in WRITES {
        for &(opcode, mode) in *opcodes {
            for crossing in [true, false] {
                let prog = program(opcode, mode);
                let r = regs(if crossing { 0x20 } else { 0x01 });
                let stored = match reg {
                    'a' => r.a,
                    'x' => r.x,
                    _ => r.y,
                };
                let addrs = addresses(mode, crossing, true);
                let last = addrs.len() - 1;
                let expected: Vec<_> = addrs
                    .into_iter()
                    .enumerate()
                    .map(|(i, a)| {
                        if i == last {
                            (a, Rw::W, stored)
                        } else {
                            let pc_byte =
                                (a as usize).checked_sub(0x0200).and_then(|i| prog.get(i));
                            (a, Rw::R, *pc_byte.unwrap_or(&mem[a as usize]))
                        }
                    })
                    .collect();

                let log = trace(&prog, r);

                assert_eq!(
                    log, expected,
                    "{name} {opcode:#04x} {mode:?} crossing={crossing}"
                );
            }
        }
    }
}

#[test]
fn implied_instructions_read_the_next_byte_and_discard_it() {
    for &opcode in IMPLIED {
        let log = trace(&[opcode, 0x77], regs(0x20));

        assert_eq!(
            log,
            [(0x0200, Rw::R, opcode), (0x0201, Rw::R, 0x77)],
            "{opcode:#04x}"
        );
    }
}
