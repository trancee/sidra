//! C64 host machine: bus, PLA, CIAs, VIC-II timing, PSID driver and boot.

#![no_std]

extern crate alloc;

use alloc::boxed::Box;
use alloc::vec;

use sidra_cpu::{Bus, Cpu};

/// The per-cycle signal lines. Each chip drives its own outputs when it ticks; `true` means
/// asserted (low on the pin), except `ba`, which is `true` while the bus is available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lines {
    pub ba: bool,
    pub irq_vic: bool,
    pub irq_cia1: bool,
    pub nmi_cia2: bool,
    pub restore: bool,
}

impl Default for Lines {
    fn default() -> Self {
        Self {
            ba: true,
            irq_vic: false,
            irq_cia1: false,
            nmi_cia2: false,
            restore: false,
        }
    }
}

/// A chip clocked every φ2 cycle (the VIC-II and both CIAs), with its register file.
pub trait Chip {
    /// Advances one cycle, updating the lines this chip drives.
    fn tick(&mut self, cycle: u64, lines: &mut Lines);
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, value: u8);
}

/// A SID clocked lazily: [`Sid::catch_up`] brings it to `cycle` before any access.
pub trait Sid {
    fn catch_up(&mut self, cycle: u64);
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, value: u8);
}

/// Watches bus traffic. Both hooks default to nothing, so `()` (or any hook left out) inlines to
/// nothing in the monomorphised machine.
pub trait Observer {
    /// Every SID write, as `(cycle, addr, value)`.
    fn sid_write(&mut self, _cycle: u64, _addr: u16, _value: u8) {}

    /// Every I/O access (VIC-II, SID, CIAs), reads included.
    fn io(&mut self, _cycle: u64, _addr: u16, _value: u8, _write: bool) {}
}

impl Observer for () {}

/// The C64, stepped strictly per φ2 cycle: each cycle the VIC-II, CIA1, CIA2 and the `$01` port
/// tick, then the CPU makes its one bus access.
pub struct Machine<V, C1, C2, S, O = ()> {
    pub cpu: Cpu,
    ram: Box<[u8]>,
    vic: V,
    cia1: C1,
    cia2: C2,
    sid: S,
    observer: O,
    lines: Lines,
    cycle: u64,
}

impl<V: Chip, C1: Chip, C2: Chip, S: Sid, O: Observer> Machine<V, C1, C2, S, O> {
    pub fn new(cpu: Cpu, vic: V, cia1: C1, cia2: C2, sid: S, observer: O) -> Self {
        Self {
            cpu,
            ram: vec![0; 0x10000].into_boxed_slice(),
            vic,
            cia1,
            cia2,
            sid,
            observer,
            lines: Lines::default(),
            cycle: 0,
        }
    }

    /// φ2 cycles since power-on.
    pub fn cycle(&self) -> u64 {
        self.cycle
    }

    pub fn ram_mut(&mut self) -> &mut [u8] {
        &mut self.ram
    }

    pub fn vic(&self) -> &V {
        &self.vic
    }

    pub fn cia1(&self) -> &C1 {
        &self.cia1
    }

    pub fn cia2(&self) -> &C2 {
        &self.cia2
    }

    pub fn sid(&self) -> &S {
        &self.sid
    }

    pub fn observer(&self) -> &O {
        &self.observer
    }

    /// Presses or releases the RESTORE key, which drives NMI alongside CIA2.
    pub fn set_restore(&mut self, pressed: bool) {
        self.lines.restore = pressed;
    }

    /// Runs `cycles` φ2 cycles.
    pub fn run(&mut self, cycles: u64) {
        for _ in 0..cycles {
            let cycle = self.cycle;
            self.vic.tick(cycle, &mut self.lines);
            self.cia1.tick(cycle, &mut self.lines);
            self.cia2.tick(cycle, &mut self.lines);
            self.cpu.step(&mut Wires {
                ram: &mut self.ram,
                vic: &mut self.vic,
                cia1: &mut self.cia1,
                cia2: &mut self.cia2,
                sid: &mut self.sid,
                observer: &mut self.observer,
                lines: self.lines,
                cycle,
            });
            self.cycle += 1;
        }
        self.sid.catch_up(self.cycle);
    }
}

/// The CPU's view of the machine for one cycle.
struct Wires<'a, V, C1, C2, S, O> {
    ram: &'a mut [u8],
    vic: &'a mut V,
    cia1: &'a mut C1,
    cia2: &'a mut C2,
    sid: &'a mut S,
    observer: &'a mut O,
    lines: Lines,
    cycle: u64,
}

/// Where an address goes until the PLA arrives: chips by page in `$D000–$DDFF`, RAM elsewhere.
enum Target {
    Ram,
    Vic,
    Sid,
    Cia1,
    Cia2,
}

fn target(addr: u16) -> Target {
    match addr >> 8 {
        0xD0..=0xD3 => Target::Vic,
        0xD4..=0xD7 => Target::Sid,
        0xDC => Target::Cia1,
        0xDD => Target::Cia2,
        _ => Target::Ram,
    }
}

impl<V: Chip, C1: Chip, C2: Chip, S: Sid, O: Observer> Bus for Wires<'_, V, C1, C2, S, O> {
    fn read(&mut self, addr: u16) -> u8 {
        let value = match target(addr) {
            Target::Ram => return self.ram[addr as usize],
            Target::Vic => self.vic.read(addr),
            Target::Sid => {
                self.sid.catch_up(self.cycle);
                self.sid.read(addr)
            }
            Target::Cia1 => self.cia1.read(addr),
            Target::Cia2 => self.cia2.read(addr),
        };
        self.observer.io(self.cycle, addr, value, false);
        value
    }

    fn write(&mut self, addr: u16, value: u8) {
        match target(addr) {
            Target::Ram => return self.ram[addr as usize] = value,
            Target::Vic => self.vic.write(addr, value),
            Target::Sid => {
                self.sid.catch_up(self.cycle);
                self.sid.write(addr, value);
                self.observer.sid_write(self.cycle, addr, value);
            }
            Target::Cia1 => self.cia1.write(addr, value),
            Target::Cia2 => self.cia2.write(addr, value),
        }
        self.observer.io(self.cycle, addr, value, true);
    }

    fn rdy(&self) -> bool {
        self.lines.ba
    }

    fn irq(&self) -> bool {
        self.lines.irq_vic || self.lines.irq_cia1
    }

    fn nmi(&self) -> bool {
        self.lines.nmi_cia2 || self.lines.restore
    }
}
