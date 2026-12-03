//! The VIC-II takes the bus from the CPU: BA low stalls the CPU at its next read, while up to
//! three writes in a row still complete (Bauer, `docs/vic-ii.txt` §3.6.3). Each case runs the
//! same program with and without the DMA under test and counts the cycles it lost.

use std::collections::BTreeSet;

use sidra_cpu::{Cpu, Regs};
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chip, Chips, Config, Lines, Machine, Roms, Sid, Video};

struct Quiet;

impl Video for Quiet {}

impl Chip for Quiet {
    fn tick(&mut self, _: u64, _: &mut Lines) {}
    fn read(&mut self, _: u16) -> u8 {
        0
    }
    fn write(&mut self, _: u16, _: u8) {}
}

struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

const CODE: u16 = 0x1000;

/// Writes the VIC registers, waits for raster line `line`, shifts the phase by `pad` cycles
/// (0 or 2–14), runs `body` `count` times and jams. Returns the cycles until the jam.
fn cycles(setup: &[(u8, u8)], line: u8, pad: u8, body: &[u8], count: usize) -> u64 {
    let mut code = Vec::new();
    for &(reg, value) in setup {
        code.extend([0xA9, value, 0x8D, reg, 0xD0]);
    }
    let wait = CODE + code.len() as u16;
    code.extend([0xAD, 0x12, 0xD0, 0xC9, line, 0xD0, 0xF9]);
    debug_assert_eq!(wait + 7, CODE + code.len() as u16);
    if pad % 2 == 1 {
        code.extend([0x24, 0xFB]);
    }
    code.extend(std::iter::repeat_n(
        0xEA,
        usize::from(pad - 3 * (pad % 2)) / 2,
    ));
    for _ in 0..count {
        code.extend(body);
    }
    code.push(0x02);
    let cpu = Cpu::new(Regs {
        pc: CODE,
        s: 0xFF,
        p: 0x24,
        ..Regs::default()
    });
    // BRK returns to the instruction after its padding byte.
    let mut kernal = [0; 0x2000];
    kernal[0x1FFE..].copy_from_slice(&[0x00, 0x20]);
    let roms = Roms::new(&[0; 0x2000], &kernal, &[0; 0x1000]).unwrap();
    let chips = Chips {
        vic: Vic::new(Revision::Mos6569),
        cia1: Quiet,
        cia2: Quiet,
        sid: NoSid,
    };
    let mut m = Machine::new(cpu, roms, Config::default(), chips, ()).unwrap();
    let ram = m.ram_mut();
    ram[usize::from(CODE)..][..code.len()].copy_from_slice(&code);
    ram[0x2000] = 0x40;
    while m.cpu.halted().is_none() {
        assert!(m.cycle() < 100_000, "never jammed");
        m.run(1);
    }
    m.cycle()
}

/// The cycles stolen by the VIC writes `on` over the same number of writes `off`, over every
/// phase of `body`.
fn stolen(off: &[(u8, u8)], on: &[(u8, u8)], line: u8, body: &[u8], count: usize) -> BTreeSet<u64> {
    assert_eq!(off.len(), on.len(), "the setups must take equally long");
    std::iter::once(0)
        .chain(2..=14)
        .map(|pad| cycles(on, line, pad, body, count) - cycles(off, line, pad, body, count))
        .collect()
}

const NOP: &[u8] = &[0xEA];
const INC_ZP: &[u8] = &[0xE6, 0xFB];
const BRK: &[u8] = &[0x00, 0xEA];

/// DEN with YSCROLL 3 makes line $33 a badline; YSCROLL 7 moves it out of the window.
/// Register writes `(offset in $D000, value)`.
type Writes = &'static [(u8, u8)];

const BADLINE: (Writes, Writes) = (&[(0x11, 0x17)], &[(0x11, 0x13)]);

#[test]
fn a_badline_steals_43_cycles_from_reads() {
    assert_eq!(stolen(BADLINE.0, BADLINE.1, 0x32, NOP, 80), [43].into());
}

#[test]
fn writes_continue_for_up_to_three_cycles_after_ba_falls() {
    assert_eq!(
        stolen(BADLINE.0, BADLINE.1, 0x32, INC_ZP, 30),
        [41, 42, 43].into()
    );
    assert_eq!(
        stolen(BADLINE.0, BADLINE.1, 0x32, BRK, 15),
        [40, 41, 42, 43].into()
    );
}

#[test]
fn sprite_dma_steals_its_ba_window_on_every_line() {
    // Sprite 0 at Y = $40: 21 lines of 5 cycles; all eight: 21 lines of 19 cycles.
    let sprites = |enable| {
        let mut regs: Vec<_> = (0..8).map(|n| (2 * n + 1, 0x40)).collect();
        regs.push((0x15, enable));
        regs
    };
    assert_eq!(
        stolen(&sprites(0), &sprites(0x01), 0x3E, NOP, 750),
        [105].into()
    );
    assert_eq!(
        stolen(&sprites(0), &sprites(0xFF), 0x3E, NOP, 750),
        [399].into()
    );
}
