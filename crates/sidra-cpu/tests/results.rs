//! S2: register and flag results after one instruction, from worked examples.

use sidra_cpu::{Bus, Cpu, Regs, flag::*};

struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.0[addr as usize] = value;
    }
}

/// Runs the program at $0200 for one instruction with `$10` = `operand`.
fn run(program: &[u8], operand: u8, regs: Regs) -> (Regs, Ram) {
    let mut ram = Ram(vec![0; 0x10000]);
    ram.0[0x0200..0x0200 + program.len()].copy_from_slice(program);
    ram.0[0x10] = operand;
    let mut cpu = Cpu::new(Regs { pc: 0x0200, ..regs });
    cpu.step(&mut ram);
    while !cpu.at_boundary() {
        cpu.step(&mut ram);
    }
    (cpu.regs, ram)
}

fn a_p(program: &[u8], a: u8, p: u8, operand: u8) -> (u8, u8) {
    let (r, _) = run(
        program,
        operand,
        Regs {
            a,
            p,
            ..Regs::default()
        },
    );
    (r.a, r.p)
}

const ADC_ZP: [u8; 2] = [0x65, 0x10];
const SBC_ZP: [u8; 2] = [0xE5, 0x10];

#[test]
fn adc_sets_carry_overflow_negative_and_zero() {
    // 0x50 + 0x50 = 0xA0: signed overflow, negative.
    assert_eq!(a_p(&ADC_ZP, 0x50, 0, 0x50), (0xA0, N | V));
    // 0xFF + 0x01 = 0x00 with carry out, zero.
    assert_eq!(a_p(&ADC_ZP, 0xFF, 0, 0x01), (0x00, C | Z));
    // 0x01 + 0x01 + carry in = 0x03.
    assert_eq!(a_p(&ADC_ZP, 0x01, C, 0x01), (0x03, 0));
    // 0x80 + 0x80 = 0x00: carry out, signed overflow, zero.
    assert_eq!(a_p(&ADC_ZP, 0x80, 0, 0x80), (0x00, C | V | Z));
}

#[test]
fn sbc_borrows_through_the_inverted_carry() {
    // 0x50 - 0xF0 = 0x60 with borrow (C clear).
    assert_eq!(a_p(&SBC_ZP, 0x50, C, 0xF0), (0x60, 0));
    // 0x50 - 0xB0 = 0xA0: signed overflow, borrow.
    assert_eq!(a_p(&SBC_ZP, 0x50, C, 0xB0), (0xA0, N | V));
    // 0x05 - 0x05 = 0x00, no borrow.
    assert_eq!(a_p(&SBC_ZP, 0x05, C, 0x05), (0x00, C | Z));
    // With borrow in: 0x05 - 0x01 - 1 = 0x03.
    assert_eq!(a_p(&SBC_ZP, 0x05, 0, 0x01), (0x03, C));
}

#[test]
fn decimal_adc_and_sbc_work_in_bcd() {
    assert_eq!(a_p(&ADC_ZP, 0x09, D, 0x01), (0x10, D)); // 09 + 01 = 10
    assert_eq!(a_p(&ADC_ZP, 0x99, D, 0x01), (0x00, D | C | N)); // 99 + 01 = 00, carry; N from the half-fixed $A0, Z from binary $9A
    assert_eq!(a_p(&ADC_ZP, 0x58, D | C, 0x46), (0x05, D | C | N | V)); // 58 + 46 + 1 = 105; N, V from the half-fixed $A5
    assert_eq!(a_p(&SBC_ZP, 0x10, D | C, 0x01), (0x09, D | C)); // 10 - 01 = 09
    assert_eq!(a_p(&SBC_ZP, 0x00, D | C, 0x01), (0x99, D | N)); // 00 - 01 = 99, borrow
}

#[test]
fn logic_operations_set_n_and_z_from_the_result() {
    assert_eq!(a_p(&[0x25, 0x10], 0xF0, 0, 0x0F), (0x00, Z)); // AND
    assert_eq!(a_p(&[0x05, 0x10], 0x80, 0, 0x01), (0x81, N)); // ORA
    assert_eq!(a_p(&[0x45, 0x10], 0xFF, C, 0xFF), (0x00, C | Z)); // EOR
}

#[test]
fn compares_set_carry_when_register_is_greater_or_equal() {
    assert_eq!(a_p(&[0xC5, 0x10], 0x40, 0, 0x40), (0x40, C | Z)); // CMP equal
    assert_eq!(a_p(&[0xC5, 0x10], 0x40, 0, 0x41), (0x40, N)); // CMP less
    assert_eq!(a_p(&[0xC5, 0x10], 0x40, 0, 0xC0), (0x40, N)); // unsigned less; 0x40 - 0xC0 wraps to 0x80
    let (r, _) = run(
        &[0xE4, 0x10],
        0x10,
        Regs {
            x: 0x20,
            ..Regs::default()
        },
    ); // CPX
    assert_eq!(r.p, C);
    let (r, _) = run(
        &[0xC4, 0x10],
        0x30,
        Regs {
            y: 0x20,
            ..Regs::default()
        },
    ); // CPY
    assert_eq!(r.p, N);
}

#[test]
fn bit_copies_bits_7_and_6_and_tests_a_and_memory() {
    assert_eq!(a_p(&[0x24, 0x10], 0x01, 0, 0xC0), (0x01, N | V | Z));
    assert_eq!(a_p(&[0x24, 0x10], 0x01, N | V, 0x01), (0x01, 0));
}

#[test]
fn loads_set_n_and_z_and_stores_leave_flags() {
    let (r, _) = run(&[0xA2, 0x80], 0, Regs::default()); // LDX #$80
    assert_eq!((r.x, r.p), (0x80, N));
    let (r, _) = run(
        &[0xA4, 0x10],
        0x00,
        Regs {
            y: 5,
            ..Regs::default()
        },
    ); // LDY $10
    assert_eq!((r.y, r.p), (0x00, Z));
    let (r, ram) = run(
        &[0x8C, 0x00, 0x30],
        0,
        Regs {
            y: 0x99,
            p: Z,
            ..Regs::default()
        },
    ); // STY $3000
    assert_eq!((ram.0[0x3000], r.p), (0x99, Z));
}

#[test]
fn transfers_and_counters_set_n_and_z_except_txs() {
    let (r, _) = run(
        &[0xAA],
        0,
        Regs {
            a: 0x80,
            ..Regs::default()
        },
    ); // TAX
    assert_eq!((r.x, r.p), (0x80, N));
    let (r, _) = run(
        &[0x9A],
        0,
        Regs {
            x: 0x00,
            ..Regs::default()
        },
    ); // TXS
    assert_eq!((r.s, r.p), (0x00, 0));
    let (r, _) = run(
        &[0xBA],
        0,
        Regs {
            s: 0x00,
            ..Regs::default()
        },
    ); // TSX
    assert_eq!((r.x, r.p), (0x00, Z));
    let (r, _) = run(
        &[0xE8],
        0,
        Regs {
            x: 0xFF,
            ..Regs::default()
        },
    ); // INX wraps
    assert_eq!((r.x, r.p), (0x00, Z));
    let (r, _) = run(
        &[0x88],
        0,
        Regs {
            y: 0x00,
            ..Regs::default()
        },
    ); // DEY wraps
    assert_eq!((r.y, r.p), (0xFF, N));
    let (r, _) = run(
        &[0x98],
        0,
        Regs {
            y: 0x7F,
            ..Regs::default()
        },
    ); // TYA
    assert_eq!((r.a, r.p), (0x7F, 0));
}

#[test]
fn flag_instructions_set_and_clear_single_bits() {
    let all = C | Z | I | D | V | N;
    for (opcode, before, after) in [
        (0x18, all, all & !C), // CLC
        (0x38, 0, C),          // SEC
        (0x58, all, all & !I), // CLI
        (0x78, 0, I),          // SEI
        (0xB8, all, all & !V), // CLV
        (0xD8, all, all & !D), // CLD
        (0xF8, 0, D),          // SED
        (0xEA, all, all),      // NOP
    ] {
        let (r, _) = run(
            &[opcode],
            0,
            Regs {
                p: before,
                ..Regs::default()
            },
        );
        assert_eq!(r.p, after, "{opcode:#04x}");
    }
}

#[test]
fn zero_page_indexing_wraps_within_page_zero() {
    // LDX #$01 : LDA ($FF,X) loads the effective address from $00 and $01 (docs/64doc.txt).
    let mut prog = vec![0xA1, 0xFF];
    prog.resize(16, 0);
    let mut ram = Ram(vec![0; 0x10000]);
    ram.0[..2].copy_from_slice(&[0x00, 0x40]);
    ram.0[0x0200..0x0210].copy_from_slice(&prog);
    ram.0[0x4000] = 0x5A;
    let mut cpu = Cpu::new(Regs {
        x: 1,
        pc: 0x0200,
        ..Regs::default()
    });
    cpu.step(&mut ram);
    while !cpu.at_boundary() {
        cpu.step(&mut ram);
    }

    assert_eq!(cpu.regs.a, 0x5A);
}

#[test]
fn shifts_and_rotates_move_bits_through_carry() {
    // Accumulator forms: (opcode, A, P) -> (A, P).
    assert_eq!(a_p(&[0x0A], 0x81, 0, 0), (0x02, C)); // ASL
    assert_eq!(a_p(&[0x0A], 0x40, 0, 0), (0x80, N)); // ASL into bit 7
    assert_eq!(a_p(&[0x4A], 0x01, N, 0), (0x00, C | Z)); // LSR clears N
    assert_eq!(a_p(&[0x2A], 0x80, C, 0), (0x01, C)); // ROL carry in and out
    assert_eq!(a_p(&[0x6A], 0x01, C, 0), (0x80, C | N)); // ROR carry in and out
    assert_eq!(a_p(&[0x6A], 0x02, 0, 0), (0x01, 0)); // ROR without carry
}

#[test]
fn memory_rmw_stores_the_result_and_sets_flags() {
    let (r, ram) = run(&[0xE6, 0x10], 0xFF, Regs::default()); // INC $10
    assert_eq!((ram.0[0x10], r.p), (0x00, Z));
    let (r, ram) = run(
        &[0xC6, 0x10],
        0x00,
        Regs {
            p: C,
            ..Regs::default()
        },
    ); // DEC $10
    assert_eq!((ram.0[0x10], r.p), (0xFF, N | C));
    let (r, ram) = run(&[0x06, 0x10], 0xC0, Regs::default()); // ASL $10
    assert_eq!((ram.0[0x10], r.p), (0x80, N | C));
    let (r, ram) = run(
        &[0x7E, 0x0F, 0x00],
        0x01,
        Regs {
            x: 1,
            ..Regs::default()
        },
    ); // ROR $000F,X
    assert_eq!((ram.0[0x10], r.p), (0x00, C | Z));
}

/// Runs `count` instructions from $0200 on a RAM image built from `pokes`.
fn run_n(pokes: &[(u16, &[u8])], regs: Regs, count: usize) -> (Regs, Ram) {
    let mut ram = Ram(vec![0; 0x10000]);
    for (addr, bytes) in pokes {
        let start = *addr as usize;
        ram.0[start..start + bytes.len()].copy_from_slice(bytes);
    }
    let mut cpu = Cpu::new(Regs { pc: 0x0200, ..regs });
    for _ in 0..count {
        cpu.step(&mut ram);
        while !cpu.at_boundary() {
            cpu.step(&mut ram);
        }
    }
    (cpu.regs, ram)
}

#[test]
fn pulled_status_forces_bit_5_on_and_b_off() {
    // PLP of $10 (B only) and of $EF (everything but B).
    let (r, _) = run_n(
        &[(0x0200, &[0x28]), (0x01FE, &[0x10])],
        Regs {
            s: 0xFD,
            ..Regs::default()
        },
        1,
    );
    assert_eq!((r.p, r.s), (0x20, 0xFE));
    let (r, _) = run_n(
        &[(0x0200, &[0x28]), (0x01FE, &[0xEF])],
        Regs {
            s: 0xFD,
            ..Regs::default()
        },
        1,
    );
    assert_eq!(r.p, 0xEF);
}

#[test]
fn pla_sets_n_and_z() {
    let (r, _) = run_n(
        &[(0x0200, &[0x68]), (0x01FE, &[0x00])],
        Regs {
            s: 0xFD,
            a: 1,
            ..Regs::default()
        },
        1,
    );
    assert_eq!((r.a, r.p, r.s), (0x00, Z, 0xFE));
}

#[test]
fn jsr_then_rts_returns_after_the_call() {
    // $0200 JSR $0300 ; $0300 RTS -> PC $0203, S restored.
    let (r, ram) = run_n(
        &[(0x0200, &[0x20, 0x00, 0x03]), (0x0300, &[0x60])],
        Regs {
            s: 0xFF,
            ..Regs::default()
        },
        1,
    );
    assert_eq!(
        (r.pc, r.s, ram.0[0x01FF], ram.0[0x01FE]),
        (0x0300, 0xFD, 0x02, 0x02)
    );
    let (r, _) = run_n(
        &[(0x0200, &[0x20, 0x00, 0x03]), (0x0300, &[0x60])],
        Regs {
            s: 0xFF,
            ..Regs::default()
        },
        2,
    );
    assert_eq!((r.pc, r.s), (0x0203, 0xFF));
}

#[test]
fn brk_sets_i_and_jumps_through_fffe_and_rti_restores() {
    // BRK at $0200 with vector $0400; RTI there returns to $0202 with the old P.
    let pokes: &[(u16, &[u8])] = &[
        (0x0200, &[0x00]),
        (0xFFFE, &[0x00, 0x04]),
        (0x0400, &[0x40]),
    ];
    let (r, ram) = run_n(
        pokes,
        Regs {
            s: 0xFF,
            p: C,
            ..Regs::default()
        },
        1,
    );
    assert_eq!(
        (r.pc, r.p, r.s, ram.0[0x01FD]),
        (0x0400, C | I, 0xFC, C | 0x30)
    );
    let (r, _) = run_n(
        pokes,
        Regs {
            s: 0xFF,
            p: C,
            ..Regs::default()
        },
        2,
    );
    assert_eq!((r.pc, r.p, r.s), (0x0202, C | 0x20, 0xFF));
}

#[test]
fn branches_and_jumps_land_on_the_target() {
    // BNE -2 with Z clear loops on itself; BEQ falls through.
    let (r, _) = run_n(&[(0x0200, &[0xD0, 0xFE])], Regs::default(), 1);
    assert_eq!(r.pc, 0x0200);
    let (r, _) = run_n(&[(0x0200, &[0xF0, 0xFE])], Regs::default(), 1);
    assert_eq!(r.pc, 0x0202);
    // JMP ($12FF) takes its high byte from $1200.
    let (r, _) = run_n(
        &[
            (0x0200, &[0x6C, 0xFF, 0x12]),
            (0x12FF, &[0x34]),
            (0x1200, &[0x56]),
            (0x1300, &[0x78]),
        ],
        Regs::default(),
        1,
    );
    assert_eq!(r.pc, 0x5634);
}
