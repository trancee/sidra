//! S1–S5: the per-cycle scheduler, its signal lines, the SID catch-up hook and the observer,
//! driven through probe chips.

use sidra_cpu::{Cpu, Regs};
use sidra_machine::{Chip, Chips, Config, Lines, Machine, Observer, PowerLine, Roms, Sid, Video};

const START: u16 = 0x0200;

/// A chip that records the cycle of every tick and drives lines from a per-cycle script.
struct Probe {
    ticks: Vec<u64>,
    /// The cycles the TOD pin was high.
    tod: Vec<u64>,
    drive: fn(u64, &mut Lines),
    accesses: Vec<(u16, Option<u8>)>,
}

impl Probe {
    fn new(drive: fn(u64, &mut Lines)) -> Self {
        Self {
            ticks: Vec::new(),
            tod: Vec::new(),
            drive,
            accesses: Vec::new(),
        }
    }

    fn idle() -> Self {
        Self::new(|_, _| {})
    }
}

impl Video for Probe {}

impl Chip for Probe {
    fn tick(&mut self, cycle: u64, lines: &mut Lines) {
        self.ticks.push(cycle);
        if lines.tod {
            self.tod.push(cycle);
        }
        (self.drive)(cycle, lines);
    }

    fn read(&mut self, addr: u16) -> u8 {
        self.accesses.push((addr, None));
        addr as u8
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.accesses.push((addr, Some(value)));
    }
}

/// A SID that records every catch-up and access in order.
#[derive(Default)]
struct SidProbe(Vec<SidEvent>);

#[derive(Debug, PartialEq, Eq)]
enum SidEvent {
    CatchUp(u64),
    Read(u8, u8),
    Write(u8, u8, u8),
}
use SidEvent::*;

impl Sid for SidProbe {
    fn catch_up(&mut self, cycle: u64) {
        self.0.push(CatchUp(cycle));
    }

    fn read(&mut self, chip: u8, reg: u8) -> u8 {
        self.0.push(Read(chip, reg));
        0x5A
    }

    fn write(&mut self, chip: u8, reg: u8, value: u8) {
        self.0.push(Write(chip, reg, value));
    }
}

type Probed<O = ()> = Machine<Probe, Probe, Probe, SidProbe, O>;

/// A KERNAL that is all `NOP`s apart from the vectors: NMI to `$0380`, IRQ to `$0300`.
fn roms() -> Roms {
    let mut kernal = [NOP; 0x2000];
    kernal[0x1FFA..].copy_from_slice(&[0x80, 0x03, 0, 0, 0x00, 0x03]);
    Roms::new(&[0; 0x2000], &kernal, &[0; 0x1000]).unwrap()
}

/// A machine with the CPU at `START`, `program` there and the given probes.
fn machine<O: Observer>(
    program: &[u8],
    vic: Probe,
    cia1: Probe,
    cia2: Probe,
    observer: O,
) -> Probed<O> {
    machine_with(program, vic, cia1, cia2, observer, Config::default())
}

fn machine_with<O: Observer>(
    program: &[u8],
    vic: Probe,
    cia1: Probe,
    cia2: Probe,
    observer: O,
    config: Config,
) -> Probed<O> {
    let cpu = Cpu::new(Regs {
        pc: START,
        s: 0xFF,
        p: 0x24,
        ..Regs::default()
    });
    let chips = Chips {
        vic,
        cia1,
        cia2,
        sid: SidProbe::default(),
    };
    let mut m = Machine::new(cpu, roms(), config, chips, observer).unwrap();
    let at = START as usize;
    m.ram_mut()[at..at + program.len()].copy_from_slice(program);
    m
}

const NOP: u8 = 0xEA;

#[test]
fn every_component_advances_once_per_cycle() {
    let mut m = machine(&[NOP; 32], Probe::idle(), Probe::idle(), Probe::idle(), ());

    m.run(20);

    let expected: Vec<u64> = (0..20).collect();
    assert_eq!(m.cycle(), 20);
    assert_eq!(m.cpu.regs.pc, START + 10, "ten 2-cycle NOPs");
    assert_eq!(m.vic().ticks, expected);
    assert_eq!(m.cia1().ticks, expected);
    assert_eq!(m.cia2().ticks, expected);
}

const JMP: u8 = 0x4C;
const CLI: u8 = 0x58;
const INC_ZP: u8 = 0xE6;
const RTI: u8 = 0x40;
const IRQS: usize = 0x11;
const NMIS: usize = 0x10;

/// `CLI` then a `JMP` loop; the IRQ handler counts into `$11`, the NMI handler into `$10`.
fn interrupt_machine(vic: Probe, cia1: Probe, cia2: Probe) -> Probed {
    let [lo, hi] = (START + 1).to_le_bytes();
    let mut m = machine(&[CLI, JMP, lo, hi], vic, cia1, cia2, ());
    let ram = m.ram_mut();
    ram[0x0300..0x0303].copy_from_slice(&[INC_ZP, IRQS as u8, RTI]);
    ram[0x0380..0x0383].copy_from_slice(&[INC_ZP, NMIS as u8, RTI]);
    m
}

#[test]
fn irq_is_the_or_of_vic_and_cia1() {
    let cases = [
        (Probe::idle(), Probe::idle(), 0),
        (
            Probe::new(|c, l| l.irq_vic = (20..30).contains(&c)),
            Probe::idle(),
            1,
        ),
        (
            Probe::idle(),
            Probe::new(|c, l| l.irq_cia1 = (20..30).contains(&c)),
            1,
        ),
    ];
    for (vic, cia1, irqs) in cases {
        let mut m = interrupt_machine(vic, cia1, Probe::idle());

        m.run(200);

        assert_eq!(m.ram_mut()[IRQS], irqs);
        assert_eq!(m.ram_mut()[NMIS], 0);
    }
}

#[test]
fn nmi_is_the_or_of_cia2_and_restore_on_its_edge() {
    let mut m = interrupt_machine(
        Probe::idle(),
        Probe::idle(),
        Probe::new(|c, l| l.nmi_cia2 = (20..30).contains(&c)),
    );
    m.run(100);
    m.set_restore(true);
    m.run(100);
    m.set_restore(false);
    m.run(100);
    m.set_restore(true);
    m.run(100);

    assert_eq!(m.ram_mut()[NMIS], 3, "CIA2 pulse and two RESTORE presses");
    assert_eq!(m.ram_mut()[IRQS], 0);
}

#[test]
fn cia2_holding_nmi_masks_a_restore_press() {
    let mut m = interrupt_machine(
        Probe::idle(),
        Probe::idle(),
        Probe::new(|c, l| l.nmi_cia2 = c >= 20),
    );
    m.run(100);
    m.set_restore(true);
    m.run(100);

    assert_eq!(
        m.ram_mut()[NMIS],
        1,
        "the wired-OR line never rises, so there is one edge"
    );
}

#[test]
fn ba_low_stalls_read_cycles_for_as_long_as_it_lasts() {
    let mut free = machine(&[NOP; 32], Probe::idle(), Probe::idle(), Probe::idle(), ());
    let mut stalled = machine(
        &[NOP; 32],
        Probe::new(|c, l| l.ba = !(10..20).contains(&c)),
        Probe::idle(),
        Probe::idle(),
        (),
    );

    free.run(40);
    stalled.run(40);

    assert_eq!(free.cpu.regs.pc, START + 20);
    assert_eq!(
        stalled.cpu.regs.pc,
        START + 15,
        "ten lost cycles, five NOPs"
    );
}

#[test]
fn ba_low_lets_a_write_cycle_through_and_stalls_the_next_read() {
    const STA_ZP: u8 = 0x85;
    let mut m = machine(
        &[STA_ZP, 0x10, NOP],
        Probe::new(|c, l| l.ba = !(2..13).contains(&c)),
        Probe::idle(),
        Probe::idle(),
        (),
    );
    m.ram_mut()[0x10] = 0xFF;

    m.run(3);
    let written = m.ram_mut()[0x10];
    m.run(10);
    let stalled_at = m.cpu.regs.pc;
    m.run(2);

    assert_eq!(written, 0, "STA's write cycle ran while BA was low");
    assert_eq!(stalled_at, START + 2, "the NOP fetch waits for BA");
    assert_eq!(m.cpu.regs.pc, START + 3);
}

const LDA_IMM: u8 = 0xA9;
const LDA_ABS: u8 = 0xAD;
const STA_ABS: u8 = 0x8D;

#[test]
fn the_sid_catches_up_before_every_access_and_when_a_run_returns() {
    // LDA #$11 (cycles 0–1), STA $D400 (2–5, write in 5), LDA $D7FB (6–9, read in 9).
    let program = [
        LDA_IMM, 0x11, STA_ABS, 0x00, 0xD4, LDA_ABS, 0xFB, 0xD7, NOP, NOP,
    ];
    let mut m = machine(&program, Probe::idle(), Probe::idle(), Probe::idle(), ());

    m.run(12);

    assert_eq!(
        m.sid().0,
        [
            CatchUp(5),
            Write(0, 0x00, 0x11),
            CatchUp(9),
            Read(0, 0x1B),
            CatchUp(12)
        ]
    );
    assert_eq!(m.cpu.regs.a, 0x5A, "the read value comes from the SID");
}

/// Records SID writes, and every I/O access when `ALL` is set.
#[derive(Default)]
struct Recorder<const ALL: bool> {
    sid: Vec<(u64, u8, u8, u8)>,
    io: Vec<(u64, u16, u8, bool)>,
}

impl<const ALL: bool> Observer for Recorder<ALL> {
    fn sid_write(&mut self, cycle: u64, chip: u8, reg: u8, value: u8) {
        self.sid.push((cycle, chip, reg, value));
    }

    fn io(&mut self, cycle: u64, addr: u16, value: u8, write: bool) {
        if ALL {
            self.io.push((cycle, addr, value, write));
        }
    }
}

/// LDA #$0F (0–1), STA $D418 (write in 5), LDA $DC0D (read in 9), STA $DD00 (write in 13),
/// LDA $D3FF (read in 17), STA $D800 (colour RAM, write in 21), LDA $D7FF (SID read in 25),
/// STA $D020 (write in 29), STA $DC00 (write in 33), LDA $DD0D (read in 37).
const IO_PROGRAM: [u8; 29] = [
    LDA_IMM, 0x0F, STA_ABS, 0x18, 0xD4, LDA_ABS, 0x0D, 0xDC, STA_ABS, 0x00, 0xDD, LDA_ABS, 0xFF,
    0xD3, STA_ABS, 0x00, 0xD8, LDA_ABS, 0xFF, 0xD7, STA_ABS, 0x20, 0xD0, STA_ABS, 0x00, 0xDC,
    LDA_ABS, 0x0D, 0xDD,
];

#[test]
fn the_observer_sees_sid_writes_and_optionally_all_io() {
    let mut sid_only = machine(
        &IO_PROGRAM,
        Probe::idle(),
        Probe::idle(),
        Probe::idle(),
        Recorder::<false>::default(),
    );
    let mut all = machine(
        &IO_PROGRAM,
        Probe::idle(),
        Probe::idle(),
        Probe::idle(),
        Recorder::<true>::default(),
    );

    sid_only.run(38);
    all.run(38);

    assert_eq!(sid_only.observer().sid, [(5, 0, 0x18, 0x0F)]);
    assert_eq!(sid_only.observer().io, []);
    assert_eq!(all.observer().sid, [(5, 0, 0x18, 0x0F)]);
    assert_eq!(
        all.observer().io,
        [
            (5, 0xD418, 0x0F, true),
            (9, 0xDC0D, 0x0D, false),
            (13, 0xDD00, 0x0D, true),
            (17, 0xD3FF, 0xFF, false),
            (25, 0xD7FF, 0x5A, false),
            (29, 0xD020, 0x5A, true),
            (33, 0xDC00, 0x5A, true),
            (37, 0xDD0D, 0x0D, false),
        ]
    );
}

/// The cycles of the TOD pulses both CIAs saw in one second of `power_line`.
fn power_line_ticks(power_line: PowerLine) -> Vec<u64> {
    let config = Config {
        power_line,
        ..Config::default()
    };
    // A `JMP` to itself keeps the CPU busy.
    let program = [JMP, START as u8, (START >> 8) as u8];
    let mut m = machine_with(
        &program,
        Probe::idle(),
        Probe::idle(),
        Probe::idle(),
        (),
        config,
    );

    m.run(u64::from(power_line.clock_hz));

    assert_eq!(m.cia1().tod, m.cia2().tod);
    m.cia1().tod.clone()
}

/// The distinct gaps between consecutive pulses.
fn gaps(ticks: &[u64]) -> Vec<u64> {
    let mut gaps: Vec<u64> = ticks.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_unstable();
    gaps.dedup();
    gaps
}

#[test]
fn the_tod_pin_pulses_at_the_power_line_rate_evenly_spaced() {
    // VICE c64.h: PAL 985248 Hz on a 50 Hz power line, NTSC 1022730 Hz on 60 Hz.
    let pal = power_line_ticks(PowerLine::PAL);
    let ntsc = power_line_ticks(PowerLine::NTSC);

    assert_eq!((pal.len(), gaps(&pal)), (50, vec![19704, 19705]));
    assert_eq!((ntsc.len(), gaps(&ntsc)), (60, vec![17045, 17046]));
    assert_eq!(Config::default().power_line, PowerLine::PAL);
}
