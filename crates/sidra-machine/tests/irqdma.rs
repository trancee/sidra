//! VICE testprogs `interrupts/irqdma` (Wilfred Bos/Gunnar Ruthenberg et al.): a raster IRQ
//! or CIA NMI arriving while the VIC-II takes the bus for badline and sprite DMA, compared
//! against tables recorded on a real PAL C64. Each program writes 0 to `$D7FF` on success.
//! The entries and CIA models follow `testbench/x64sc-testlist.txt`; they take minutes in a
//! debug build, so they are `#[ignore]`d: run with `cargo test --release -- --ignored`.

use std::path::PathBuf;

use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chips, Config, Machine, Roms, Sid};

struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

/// The testlist's cycle limit.
const LIMIT: u64 = 450_000_000;

/// Where [`BOOT`] runs, in the cassette buffer.
const STUB: u16 = 0x0334;

/// What the KERNAL reset leaves that the programs rely on: the processor port driving the
/// banking lines. Then `1 SYS 2061`; the programs bank the ROMs out and install their vectors.
const BOOT: [u8; 11] = [
    0xA9, 0x2F, 0x85, 0x00, // LDA #$2F; STA $00
    0xA9, 0x37, 0x85, 0x01, // LDA #$37; STA $01
    0x4C, 0x0D, 0x08, // JMP 2061
];

fn run(name: &str, model: CiaModel) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.cache/vice-testprogs-r46460/interrupts/irqdma");
    let prg = std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (load, body) = prg.split_at(2);
    let load = usize::from(u16::from_le_bytes([load[0], load[1]]));
    let cpu = Cpu::new(Regs {
        pc: STUB,
        s: 0xFF,
        p: 0x24,
        ..Regs::default()
    });
    let roms = Roms::new(&[0; 0x2000], &[0; 0x2000], &[0; 0x1000]).unwrap();
    let chips = Chips {
        vic: Vic::new(Revision::Mos6569),
        cia1: Cia::new(model, Output::Irq),
        cia2: Cia::new(model, Output::Nmi),
        sid: NoSid,
    };
    let config = Config {
        exit_register: true,
        ..Config::default()
    };
    let mut m = Machine::new(cpu, roms, config, chips, ()).unwrap();
    let ram = m.ram_mut();
    ram[load..load + body.len()].copy_from_slice(body);
    ram[usize::from(STUB)..][..BOOT.len()].copy_from_slice(&BOOT);
    let trace = std::env::var_os("IRQDMA_TRACE").is_some();
    while m.exit_code().is_none() && m.cycle() < LIMIT {
        m.run(1_000_000);
        if trace {
            let (cycle, pc) = (m.cycle(), m.cpu.regs.pc);
            let r = m.ram_mut();
            eprintln!(
                "{cycle} pc={pc:04x} data={:02x}{:02x} fails={:02x}{:02x} start={:02x}",
                r[0xFB], r[0xFA], r[0xFD], r[0xFC], r[0xF5]
            );
        }
    }
    assert_eq!(
        m.exit_code(),
        Some(0),
        "{name} on {model:?} after {} cycles",
        m.cycle()
    );
}

macro_rules! irqdma {
    ($($test:ident: $prg:literal $(, $model:ident)+;)*) => {$(
        #[test]
        #[ignore = "slow: minutes per program"]
        fn $test() {
            $(run($prg, CiaModel::$model);)+
        }
    )*};
}

irqdma! {
    test1: "test1.prg", Mos6526;
    test1b: "test1b.prg", Mos6526;
    test2: "test2.prg", Mos6526;
    test2b: "test2b.prg", Mos6526;
    test3: "test3.prg", Mos6526;
    test3b: "test3b.prg", Mos6526;
    test4: "test4.prg", Mos6526;
    test4b: "test4b.prg", Mos6526;
    test5: "test5.prg", Mos6526;
    test5b: "test5b.prg", Mos6526;
    test6: "test6.prg", Mos6526;
    test6b: "test6b.prg", Mos6526, Mos6526A;
    test7: "test7.prg", Mos6526;
    test7b: "test7b.prg", Mos6526;
    nmitest6: "nmitest6.prg", Mos6526, Mos6526A;
    nmitest6b: "nmitest6b.prg", Mos6526, Mos6526A;
}
