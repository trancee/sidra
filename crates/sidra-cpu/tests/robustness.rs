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
