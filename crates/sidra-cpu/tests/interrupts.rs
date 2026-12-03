//! S1/S2: interrupt polling, sequencing and RDY stalls, driven by scripted IRQ, NMI and RDY lines.

use std::ops::Range;

use sidra_cpu::{Bus, Cpu, Regs, flag::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Access {
    R(u16),
    W(u16, u8),
}
use Access::*;

const IRQ_HANDLER: u16 = 0x0300;
const NMI_HANDLER: u16 = 0x0380;

/// A flat 64K machine whose IRQ, NMI and RDY lines follow a per-cycle script. Cycle `n` is the
/// `n`th call to [`Cpu::step`], counting from 0.
struct Scripted {
    mem: Vec<u8>,
    now: usize,
    irq: Range<usize>,
    nmi: Vec<Range<usize>>,
    rdy_low: Range<usize>,
    log: Vec<Access>,
}

impl Bus for Scripted {
    fn read(&mut self, addr: u16) -> u8 {
        self.log.push(R(addr));
        self.mem[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.log.push(W(addr, value));
        self.mem[addr as usize] = value;
    }

    fn rdy(&self) -> bool {
        !self.rdy_low.contains(&self.now)
    }

    fn irq(&self) -> bool {
        self.irq.contains(&self.now)
    }

    fn nmi(&self) -> bool {
        self.nmi.iter().any(|r| r.contains(&self.now))
    }
}

impl Scripted {
    /// `program` at $0200, NOP-filled handlers with vectors pointing at them.
    fn new(program: &[u8]) -> Self {
        let mut mem = vec![0xEA; 0x10000];
        mem[0x0200..0x0200 + program.len()].copy_from_slice(program);
        mem[0xFFFA..0xFFFC].copy_from_slice(&NMI_HANDLER.to_le_bytes());
        mem[0xFFFE..].copy_from_slice(&IRQ_HANDLER.to_le_bytes());
        Self {
            mem,
            now: 0,
            irq: 0..0,
            nmi: Vec::new(),
            rdy_low: 0..0,
            log: Vec::new(),
        }
    }

    fn irq(mut self, cycles: Range<usize>) -> Self {
        self.irq = cycles;
        self
    }

    fn nmi(mut self, cycles: Range<usize>) -> Self {
        self.nmi.push(cycles);
        self
    }

    fn rdy_low(mut self, cycles: Range<usize>) -> Self {
        self.rdy_low = cycles;
        self
    }

    /// Runs `cycles` steps from $0200 with `p` and S = $FF.
    fn run(mut self, p: u8, cycles: usize) -> (Cpu, Vec<Access>) {
        let mut cpu = Cpu::new(Regs {
            pc: 0x0200,
            s: 0xFF,
            p,
            ..Regs::default()
        });
        for now in 0..cycles {
            self.now = now;
            cpu.step(&mut self);
        }
        (cpu, self.log)
    }
}

/// The cycle on which the first interrupt sequence (BRK included) starts, and its vector.
fn first_sequence(log: &[Access]) -> Option<(usize, u16)> {
    log.iter().enumerate().find_map(|(n, a)| match a {
        R(v @ (0xFFFA | 0xFFFE)) => Some((n - 5, *v)),
        _ => None,
    })
}

#[test]
fn irq_takes_seven_cycles_and_pushes_pc_and_status_with_b_clear() {
    // NOP; IRQ held from the NOP's opcode fetch, its penultimate cycle.
    let (cpu, log) = Scripted::new(&[0xEA]).irq(0..20).run(0, 10);
    assert_eq!(
        log[2..10],
        [
            R(0x0201),
            R(0x0201),
            W(0x01FF, 0x02),
            W(0x01FE, 0x01),
            W(0x01FD, 0x20),
            R(0xFFFE),
            R(0xFFFF),
            R(IRQ_HANDLER),
        ]
    );
    assert_eq!((cpu.regs.s, cpu.regs.p & I), (0xFC, I));
}

#[test]
fn irq_is_polled_at_the_end_of_the_penultimate_cycle() {
    // LDA abs (4 cycles): an IRQ from cycle 2 (penultimate) is taken after it...
    let (_, log) = Scripted::new(&[0xAD, 0x00, 0x10]).irq(2..30).run(0, 20);
    assert_eq!(first_sequence(&log), Some((4, 0xFFFE)));
    // ...but one from cycle 3 (the last) waits for the following NOP.
    let (_, log) = Scripted::new(&[0xAD, 0x00, 0x10]).irq(3..30).run(0, 20);
    assert_eq!(first_sequence(&log), Some((6, 0xFFFE)));
}

#[test]
fn cli_sei_and_plp_change_recognition_one_instruction_late() {
    // CLI with IRQ held: the following NOP still runs (it would be cycle 2 with no delay).
    let (_, log) = Scripted::new(&[0x58]).irq(0..30).run(I, 20);
    assert_eq!(first_sequence(&log), Some((4, 0xFFFE)));
    // SEI with IRQ arriving on its opcode fetch: taken right after, pushing P with I set.
    let (_, log) = Scripted::new(&[0x78]).irq(0..30).run(0, 20);
    assert_eq!(first_sequence(&log), Some((2, 0xFFFE)));
    assert_eq!(log[6], W(0x01FD, 0x24));
    // PLP pulling $EA (I clear) from $0100: the following NOP still runs.
    let (_, log) = Scripted::new(&[0x28]).irq(0..30).run(I, 20);
    assert_eq!(first_sequence(&log), Some((6, 0xFFFE)));
}

#[test]
fn rti_changes_recognition_immediately() {
    // RTI pulls P = $EA (I clear) and PC = $EAEA: the IRQ is taken straight after it.
    let (_, log) = Scripted::new(&[0x40]).irq(0..30).run(I, 20);
    assert_eq!(first_sequence(&log), Some((6, 0xFFFE)));
    assert_eq!(log[6], R(0xEAEA));
}

#[test]
fn a_taken_branch_without_a_page_cross_delays_interrupts_by_one_instruction() {
    // BNE +0 (taken, same page; 3 cycles): an IRQ from cycle 1 (its penultimate) waits for the
    // NOP after the branch.
    let (_, log) = Scripted::new(&[0xD0, 0x00]).irq(1..30).run(0, 20);
    assert_eq!(first_sequence(&log), Some((5, 0xFFFE)));
    // The same for an NMI.
    let (_, log) = Scripted::new(&[0xD0, 0x00]).nmi(1..30).run(0, 20);
    assert_eq!(first_sequence(&log), Some((5, 0xFFFA)));
    // Not taken (BEQ, 2 cycles): an IRQ from cycle 0 is taken right after.
    let (_, log) = Scripted::new(&[0xF0, 0x00]).irq(0..30).run(0, 20);
    assert_eq!(first_sequence(&log), Some((2, 0xFFFE)));
    // Taken across a page ($02F0 + 2 + $20 = $0312; 4 cycles): an IRQ from cycle 2 is taken
    // right after.
    let mut machine = Scripted::new(&[]).irq(2..30);
    machine.mem[0x02F0..0x02F2].copy_from_slice(&[0xD0, 0x20]);
    let mut cpu = Cpu::new(Regs {
        pc: 0x02F0,
        s: 0xFF,
        ..Regs::default()
    });
    for now in 0..20 {
        machine.now = now;
        cpu.step(&mut machine);
    }
    assert_eq!(first_sequence(&machine.log), Some((4, 0xFFFE)));
}

#[test]
fn an_nmi_by_cycle_4_hijacks_a_brk_which_still_pushes_b() {
    // NMI on cycle 3 (the 4th): BRK pushes P with B set, then reads the NMI vector.
    let (cpu, log) = Scripted::new(&[0x00]).nmi(3..4).run(0, 8);
    assert_eq!(first_sequence(&log), Some((0, 0xFFFA)));
    assert_eq!(log[4], W(0x01FD, 0x30));
    assert_eq!(cpu.regs.pc, NMI_HANDLER + 1);
    // NMI on cycle 4: too late, so BRK completes, one handler instruction runs, then the NMI.
    let (_, log) = Scripted::new(&[0x00]).nmi(4..5).run(0, 20);
    assert_eq!(
        log[5..9],
        [R(0xFFFE), R(0xFFFF), R(IRQ_HANDLER), R(IRQ_HANDLER + 1)]
    );
    assert_eq!(log[9..16][5], R(0xFFFA));
}

#[test]
fn an_nmi_by_cycle_4_of_an_irq_sequence_takes_its_vector() {
    // The IRQ sequence runs on cycles 2-8 and pushes P on cycle 6.
    let (_, log) = Scripted::new(&[0xEA]).irq(0..30).nmi(5..6).run(0, 10);
    assert_eq!(first_sequence(&log), Some((2, 0xFFFA)));
    assert_eq!(log[6], W(0x01FD, 0x20));
}

#[test]
fn nmi_is_edge_triggered() {
    let vectors = |log: &[Access]| log.iter().filter(|a| **a == R(0xFFFA)).count();
    // Held low: one NMI.
    let (_, log) = Scripted::new(&[]).nmi(0..60).run(0, 60);
    assert_eq!(vectors(&log), 1);
    // Two separate pulses: two NMIs.
    let (_, log) = Scripted::new(&[]).nmi(0..10).nmi(20..30).run(0, 60);
    assert_eq!(vectors(&log), 2);
}

#[test]
fn rdy_low_repeats_a_read_cycle_until_it_rises() {
    // LDA $1000 with RDY low on cycles 1-2: the operand fetch is repeated.
    let (cpu, log) = Scripted::new(&[0xAD, 0x00, 0x10]).rdy_low(1..3).run(0, 6);
    assert_eq!(
        log,
        [
            R(0x0200),
            R(0x0201),
            R(0x0201),
            R(0x0201),
            R(0x0202),
            R(0x1000)
        ]
    );
    assert_eq!(cpu.regs.a, 0xEA);
}

#[test]
fn rdy_low_never_stalls_a_write_cycle() {
    // STA $1000 writes on cycle 3 despite RDY; the next opcode fetch then waits.
    let (_, log) = Scripted::new(&[0x8D, 0x00, 0x10]).rdy_low(3..6).run(0, 8);
    assert_eq!(
        log,
        [
            R(0x0200),
            R(0x0201),
            R(0x0202),
            W(0x1000, 0x00),
            R(0x0203),
            R(0x0203),
            R(0x0203),
            R(0x0204),
        ]
    );
}

#[test]
fn an_nmi_edge_during_a_rdy_stall_is_still_latched() {
    // NOP stalled on its opcode fetch for cycles 0-4; the NMI pulse is over before it runs.
    let (_, log) = Scripted::new(&[]).rdy_low(0..5).nmi(1..3).run(0, 20);
    assert_eq!(first_sequence(&log), Some((7, 0xFFFA)));
}

#[test]
fn irq_is_sampled_during_a_rdy_stall() {
    // NOP stalled on its last cycle (1) for cycles 1-4, IRQ from cycle 2: the stalled cycles
    // sample IRQ, so the poll before the released cycle 5 sees it and the NOP ends in the
    // sequence (irqdma test1 measured on a C64).
    let (_, log) = Scripted::new(&[]).rdy_low(1..5).irq(2..30).run(0, 20);
    assert_eq!(first_sequence(&log), Some((6, 0xFFFE)));
}

#[test]
fn a_stalled_operand_fetch_of_a_taken_branch_does_not_delay_the_irq() {
    // BEQ +0 taken (Z set), operand fetch stalled for cycles 1-3, IRQ from cycle 2: the IRQ is
    // taken after the branch (irqdma test5).
    let (_, log) = Scripted::new(&[0xF0, 0x00])
        .rdy_low(1..4)
        .irq(2..30)
        .run(Z, 20);
    assert_eq!(first_sequence(&log), Some((6, 0xFFFE)));
}

#[test]
fn a_stalled_last_cycle_of_a_taken_branch_still_delays_the_irq() {
    // BEQ +0 taken, its third cycle stalled for cycles 2-4, IRQ from cycle 3: one more
    // instruction (NOP) runs first, as without a stall.
    let (_, log) = Scripted::new(&[0xF0, 0x00])
        .rdy_low(2..5)
        .irq(3..30)
        .run(Z, 20);
    assert_eq!(first_sequence(&log), Some((8, 0xFFFE)));
}

#[test]
fn a_stalled_cli_lets_a_waiting_irq_in_straight_after_it() {
    // CLI with IRQ held, its last cycle stalled for cycles 1-3: no extra instruction runs
    // (irqdma test6/test7).
    let (_, log) = Scripted::new(&[0x58]).rdy_low(1..4).irq(0..30).run(I, 20);
    assert_eq!(first_sequence(&log), Some((5, 0xFFFE)));
}

#[test]
fn a_stalled_sei_keeps_an_irq_already_seen() {
    let (_, log) = Scripted::new(&[0x78]).rdy_low(1..4).irq(0..30).run(0, 20);
    assert_eq!(first_sequence(&log), Some((5, 0xFFFE)));
}

#[test]
fn a_stalled_sei_admits_no_new_irq_but_still_an_nmi() {
    let (_, log) = Scripted::new(&[0x78]).rdy_low(1..4).irq(2..30).run(0, 20);
    assert_eq!(first_sequence(&log), None);
    let (_, log) = Scripted::new(&[0x78]).rdy_low(1..4).nmi(2..3).run(0, 20);
    assert_eq!(first_sequence(&log), Some((5, 0xFFFA)));
}

#[test]
fn a_stalled_plp_clears_i_only_once_it_completes() {
    // PLP pulls $EA (I clear), its last cycle stalled for cycles 3-5: the usual one-instruction
    // latency follows.
    let (_, log) = Scripted::new(&[0x28]).rdy_low(3..6).irq(0..30).run(I, 20);
    assert_eq!(first_sequence(&log), Some((9, 0xFFFE)));
}

#[test]
fn reset_reads_the_stack_instead_of_pushing_and_jumps_through_fffc() {
    let mut bus = Scripted::new(&[]);
    bus.mem[0xFFFC..0xFFFE].copy_from_slice(&0x0400u16.to_le_bytes());
    let mut cpu = Cpu::new(Regs {
        pc: 0x0200,
        ..Regs::default()
    });
    cpu.reset();
    for _ in 0..8 {
        cpu.step(&mut bus);
        bus.now += 1;
    }
    let sequence = [
        0x0200, 0x0200, 0x0100, 0x01FF, 0x01FE, 0xFFFC, 0xFFFD, 0x0400,
    ];
    assert_eq!(bus.log, sequence.map(R));
    assert_eq!((cpu.regs.s, cpu.regs.pc, cpu.regs.p & I), (0xFD, 0x0401, I));
}
