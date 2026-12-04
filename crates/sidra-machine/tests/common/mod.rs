//! The stub KERNAL machine and synthetic PSID builder shared by the driver and session tests.
//! The stub has only what the PSID driver relies on: a reset to an idle loop, the `$FF48` IRQ
//! entry (push A, X and Y, then `JMP ($0314)`) and the NMI entry (`JMP ($0318)`).

#![allow(dead_code)]

use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::vic::{Standard, Vic};
use sidra_machine::{Chips, Config, IDLE_LOOP, Machine, Observer, PowerLine, Roms, Sid};

#[derive(Clone)]
pub struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

/// The cycle of every SID write.
#[derive(Clone, Default)]
pub struct SidWrites(pub Vec<u64>);

impl Observer for SidWrites {
    fn sid_write(&mut self, cycle: u64, _: u8, _: u8, _: u8) {
        self.0.push(cycle);
    }
}

pub type C64 = Machine<Vic, Cia, Cia, NoSid, SidWrites>;

pub fn stub_kernal() -> Vec<u8> {
    let mut k = vec![0; 0x2000];
    let mut put = |at: u16, bytes: &[u8]| {
        let at = usize::from(at - 0xE000);
        k[at..at + bytes.len()].copy_from_slice(bytes);
    };
    let [idle_lo, idle_hi] = IDLE_LOOP.to_le_bytes();
    put(IDLE_LOOP, &[0x4C, idle_lo, idle_hi]);
    // The reset sets up the ports, leaves every timer running from a latch of $1234 with the
    // CIA1 timer A interrupt on, and puts the raster compare on line $137, as a KERNAL might.
    let mut reset = vec![
        0xA2, 0xFF, 0x9A, 0xA9, 0x37, 0x85, 0x01, 0xA9, 0x2F, 0x85, 0x00,
    ];
    for timer in [0xDC04_u16, 0xDC06, 0xDD04, 0xDD06] {
        let [lo, hi] = timer.to_le_bytes();
        reset.extend([0xA9, 0x34, 0x8D, lo, hi, 0xA9, 0x12, 0x8D, lo + 1, hi]);
        let [lo, hi] = (timer + if timer & 2 == 0 { 0x0A } else { 0x09 }).to_le_bytes();
        reset.extend([0xA9, 0x11, 0x8D, lo, hi]);
    }
    for (reg, value) in [(0xDC0D_u16, 0x81), (0xD011, 0x9B), (0xD012, 0x37)] {
        let [lo, hi] = reg.to_le_bytes();
        reset.extend([0xA9, value, 0x8D, lo, hi]);
    }
    reset.extend([0x4C, idle_lo, idle_hi]);
    put(0xFCE2, &reset);
    put(0xFE43, &[0x6C, 0x18, 0x03]);
    // As long as the real entry: push A, X and Y, test the stacked B flag, `JMP ($0314)`.
    put(
        0xFF48,
        &[0x48, 0x8A, 0x48, 0x98, 0x48, 0xBA, 0xBD, 0x04, 0x01],
    );
    put(
        0xFF51,
        &[0x29, 0x10, 0xF0, 0x03, 0x6C, 0x16, 0x03, 0x6C, 0x14, 0x03],
    );
    put(0xFFFA, &[0x43, 0xFE, 0xE2, 0xFC, 0x48, 0xFF]);
    k
}

pub fn stub_roms() -> Roms {
    Roms::new(&[0; 0x2000], &stub_kernal(), &[0; 0x1000]).unwrap()
}

pub fn booted(standard: Standard) -> C64 {
    let roms = stub_roms();
    let config = Config {
        any_kernal: true,
        power_line: match standard {
            Standard::Pal => PowerLine::PAL,
            Standard::Ntsc => PowerLine::NTSC,
        },
        ..Config::default()
    };
    let chips = Chips {
        vic: Vic::new(standard.into()),
        cia1: Cia::new(CiaModel::Mos6526, Output::Irq),
        cia2: Cia::new(CiaModel::Mos6526, Output::Nmi),
        sid: NoSid,
    };
    let cpu = Cpu::new(Regs::default());
    let mut m = Machine::new(cpu, roms, config, chips, SidWrites::default()).unwrap();
    m.cold_boot(1_000).unwrap();
    m
}

/// A v2 PSID of `songs` songs loading `code` at `load`, with init and play inside it.
pub fn tune(load: u16, init: u16, play: u16, songs: u16, code: &[u8]) -> Vec<u8> {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(b"PSID");
    for (at, v) in [
        (0x04, 2),
        (0x06, 0x7C),
        (0x08, load),
        (0x0A, init),
        (0x0C, play),
        (0x0E, songs),
        (0x10, 1),
    ] {
        b[at..at + 2].copy_from_slice(&u16::to_be_bytes(v));
    }
    b.extend(code);
    b
}
