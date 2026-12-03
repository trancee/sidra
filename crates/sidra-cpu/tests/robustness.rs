//! S1/S3: JAM opcodes halt observably, every other opcode completes, and no input or line
//! activity (RESET included) panics.

use proptest::prelude::*;
use sidra_cpu::{Bus, Cpu, Regs};

/// Memory, the address of every access, and the lines: bit 0 IRQ, bit 1 NMI, bit 2 RDY low.
struct Ram(Vec<u8>, Vec<u16>, u8);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.1.push(addr);
        self.0[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.1.push(addr);
        self.0[addr as usize] = value;
    }

    fn irq(&self) -> bool {
        self.2 & 1 != 0
    }

    fn nmi(&self) -> bool {
        self.2 & 2 != 0
    }

    fn rdy(&self) -> bool {
        self.2 & 4 == 0
    }
}

fn xorshift(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn jam_halts_and_keeps_reading_the_next_address() {
    // $02 is a JAM opcode (docs/64doc.txt).
    let mut ram = Ram(vec![0; 0x10000], Vec::new(), 0);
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
fn reset_restarts_a_jammed_cpu() {
    let mut ram = Ram(vec![0xEA; 0x10000], Vec::new(), 0);
    ram.0[0x0200] = 0x02;
    ram.0[0xFFFC..0xFFFE].copy_from_slice(&[0x00, 0x03]);
    let mut cpu = Cpu::new(Regs {
        pc: 0x0200,
        ..Regs::default()
    });
    for _ in 0..4 {
        cpu.step(&mut ram);
    }

    cpu.reset();
    for _ in 0..8 {
        cpu.step(&mut ram);
    }

    assert_eq!(cpu.halted(), None);
    assert_eq!(cpu.regs.pc, 0x0301);
}

#[test]
fn implemented_opcode_does_not_halt() {
    let mut ram = Ram(vec![0xEA; 0x10000], Vec::new(), 0);
    let mut cpu = Cpu::new(Regs::default());

    for _ in 0..10 {
        cpu.step(&mut ram);
    }

    assert_eq!(cpu.halted(), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_memory_registers_and_lines_step_without_panicking(
        seed in any::<u64>(),
        a in any::<u8>(), x in any::<u8>(), y in any::<u8>(),
        s in any::<u8>(), p in any::<u8>(), pc in any::<u16>(),
    ) {
        let mut state = seed | 1;
        let memory = (0..0x10000).map(|_| xorshift(&mut state) as u8).collect();
        let mut ram = Ram(memory, Vec::new(), 0);
        let mut cpu = Cpu::new(Regs { a, x, y, s, p, pc });

        for _ in 0..1000 {
            // Each line is active about one cycle in eight.
            let r = xorshift(&mut state);
            ram.2 = u8::from(r & 7 == 0) | u8::from(r >> 3 & 7 == 0) << 1 | u8::from(r >> 6 & 7 == 0) << 2;
            // RESET about one cycle in 64.
            if r >> 9 & 63 == 0 {
                cpu.reset();
            }
            cpu.step(&mut ram);
        }

        // Exactly one bus access per cycle.
        prop_assert_eq!(ram.1.len(), 1000);
    }
}

/// The opcodes that jam the CPU (`docs/64doc.txt` opcode matrix, "JAM").
const JAM: [u8; 12] = [
    0x02, 0x12, 0x22, 0x32, 0x42, 0x52, 0x62, 0x72, 0x92, 0xB2, 0xD2, 0xF2,
];

#[test]
fn every_opcode_but_jam_completes_without_halting() {
    for opcode in (0..=255).filter(|o| !JAM.contains(o)) {
        let mut ram = Ram(vec![0xEA; 0x10000], Vec::new(), 0);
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
