//! S1/S3: unimplemented opcodes halt observably, and no input makes the core panic.

use proptest::prelude::*;
use sidra_cpu::{Bus, Cpu, Regs};

struct Ram(Vec<u8>, Vec<u16>);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.1.push(addr);
        self.0[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.1.push(addr);
        self.0[addr as usize] = value;
    }
}

#[test]
fn unimplemented_opcode_halts_and_keeps_reading_the_next_address() {
    // $02 is a JAM opcode (docs/64doc.txt); it stays unimplemented until the illegal-opcode slice.
    let mut ram = Ram(vec![0; 0x10000], Vec::new());
    ram.0[0x0200] = 0x02;
    let mut cpu = Cpu::new(Regs {
        pc: 0x0200,
        ..Regs::default()
    });

    for _ in 0..4 {
        cpu.step(&mut ram);
    }

    assert_eq!(cpu.halted(), Some(0x02));
    assert_eq!(cpu.regs.pc, 0x0201);
    assert_eq!(ram.1, [0x0200, 0x0201, 0x0201, 0x0201]);
}

#[test]
fn implemented_opcode_does_not_halt() {
    let mut ram = Ram(vec![0xEA; 0x10000], Vec::new());
    let mut cpu = Cpu::new(Regs::default());

    for _ in 0..10 {
        cpu.step(&mut ram);
    }

    assert_eq!(cpu.halted(), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_memory_and_registers_step_without_panicking(
        seed in any::<u64>(),
        a in any::<u8>(), x in any::<u8>(), y in any::<u8>(),
        s in any::<u8>(), p in any::<u8>(), pc in any::<u16>(),
    ) {
        let mut state = seed | 1;
        let memory = (0..0x10000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state as u8
            })
            .collect();
        let mut ram = Ram(memory, Vec::new());
        let mut cpu = Cpu::new(Regs { a, x, y, s, p, pc });

        for _ in 0..1000 {
            cpu.step(&mut ram);
        }

        // Exactly one bus access per cycle.
        prop_assert_eq!(ram.1.len(), 1000);
    }
}

/// The 151 documented opcodes (`docs/64doc.txt` opcode matrix, unstarred entries).
#[rustfmt::skip]
const LEGAL: [u8; 151] = [
    0x00, 0x01, 0x05, 0x06, 0x08, 0x09, 0x0A, 0x0D, 0x0E, 0x10, 0x11, 0x15, 0x16, 0x18, 0x19, 0x1D, 0x1E,
    0x20, 0x21, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2A, 0x2C, 0x2D, 0x2E, 0x30, 0x31, 0x35, 0x36, 0x38, 0x39, 0x3D, 0x3E,
    0x40, 0x41, 0x45, 0x46, 0x48, 0x49, 0x4A, 0x4C, 0x4D, 0x4E, 0x50, 0x51, 0x55, 0x56, 0x58, 0x59, 0x5D, 0x5E,
    0x60, 0x61, 0x65, 0x66, 0x68, 0x69, 0x6A, 0x6C, 0x6D, 0x6E, 0x70, 0x71, 0x75, 0x76, 0x78, 0x79, 0x7D, 0x7E,
    0x81, 0x84, 0x85, 0x86, 0x88, 0x8A, 0x8C, 0x8D, 0x8E, 0x90, 0x91, 0x94, 0x95, 0x96, 0x98, 0x99, 0x9A, 0x9D,
    0xA0, 0xA1, 0xA2, 0xA4, 0xA5, 0xA6, 0xA8, 0xA9, 0xAA, 0xAC, 0xAD, 0xAE, 0xB0, 0xB1, 0xB4, 0xB5, 0xB6, 0xB8, 0xB9, 0xBA, 0xBC, 0xBD, 0xBE,
    0xC0, 0xC1, 0xC4, 0xC5, 0xC6, 0xC8, 0xC9, 0xCA, 0xCC, 0xCD, 0xCE, 0xD0, 0xD1, 0xD5, 0xD6, 0xD8, 0xD9, 0xDD, 0xDE,
    0xE0, 0xE1, 0xE4, 0xE5, 0xE6, 0xE8, 0xE9, 0xEA, 0xEC, 0xED, 0xEE, 0xF0, 0xF1, 0xF5, 0xF6, 0xF8, 0xF9, 0xFD, 0xFE,
];

#[test]
fn every_legal_opcode_executes_without_halting() {
    for opcode in LEGAL {
        let mut ram = Ram(vec![0xEA; 0x10000], Vec::new());
        ram.0[0x0200] = opcode;
        let mut cpu = Cpu::new(Regs {
            pc: 0x0200,
            s: 0xFD,
            ..Regs::default()
        });

        cpu.step(&mut ram);
        while !cpu.at_boundary() {
            cpu.step(&mut ram);
        }

        assert_eq!(cpu.halted(), None, "{opcode:#04x}");
    }
}
