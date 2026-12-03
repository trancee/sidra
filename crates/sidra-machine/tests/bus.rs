//! S1–S6: PLA banking, the `$01` port, the SID mapping table, the `$D7FF` exit register, ROM
//! validation and colour RAM, observed through programs the CPU runs.

use sidra_cpu::{Cpu, Regs};
use sidra_machine::{
    Chip, Chips, Config, ConfigError, Lines, Machine, Rom, RomError, Roms, Sid, Video,
};

const BASIC: usize = 0x2000;
const KERNAL: usize = 0x2000;
const CHARGEN: usize = 0x1000;

#[test]
fn rom_images_of_the_wrong_size_are_errors_naming_the_rom() {
    let basic = vec![0; BASIC];
    let kernal = vec![0; KERNAL];
    let chargen = vec![0; CHARGEN];

    assert!(Roms::new(&basic, &kernal, &chargen).is_ok());
    assert_eq!(
        Roms::new(&basic[1..], &kernal, &chargen).err(),
        Some(RomError {
            rom: Rom::Basic,
            len: BASIC - 1
        })
    );
    assert_eq!(
        Roms::new(&basic, &[0; KERNAL + 1], &chargen).err(),
        Some(RomError {
            rom: Rom::Kernal,
            len: KERNAL + 1
        })
    );
    assert_eq!(
        Roms::new(&basic, &kernal, &[]).err(),
        Some(RomError {
            rom: Rom::Chargen,
            len: 0
        })
    );
}

/// A chip that answers reads with the low address byte and records reads (with their cycle)
/// and writes.
#[derive(Default)]
struct Probe {
    phi1: Option<u8>,
    now: u64,
    reads: Vec<(u64, u16)>,
    writes: Vec<(u16, u8)>,
}

impl Video for Probe {}

impl Chip for Probe {
    fn tick(&mut self, cycle: u64, lines: &mut Lines) {
        self.now = cycle;
        if let Some(byte) = self.phi1 {
            lines.phi1 = byte;
        }
    }

    fn read(&mut self, addr: u16) -> u8 {
        self.reads.push((self.now, addr));
        addr as u8
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.writes.push((addr, value));
    }
}

/// A SID bank that records accesses as `(chip, reg, value)`; reads answer `$50 + chip`.
#[derive(Default)]
struct SidProbe {
    reads: Vec<(u8, u8)>,
    writes: Vec<(u8, u8, u8)>,
}

impl Sid for SidProbe {
    fn catch_up(&mut self, _cycle: u64) {}

    fn read(&mut self, chip: u8, reg: u8) -> u8 {
        self.reads.push((chip, reg));
        0x50 + chip
    }

    fn write(&mut self, chip: u8, reg: u8, value: u8) {
        self.writes.push((chip, reg, value));
    }
}

type Probed = Machine<Probe, Probe, Probe, SidProbe>;

const START: u16 = 0x0200;
const BASIC_BYTE: u8 = 0xBA;
const KERNAL_BYTE: u8 = 0xEE;
const CHARGEN_BYTE: u8 = 0xC6;

fn roms() -> Roms {
    Roms::new(
        &[BASIC_BYTE; BASIC],
        &[KERNAL_BYTE; KERNAL],
        &[CHARGEN_BYTE; CHARGEN],
    )
    .unwrap()
}

/// A machine with `program` at `START`, where the CPU begins, followed by `JMP *`.
/// The RAM byte at `addr` before any program runs.
fn power_on(addr: usize) -> u8 {
    machine(Config::default(), &[]).ram_mut()[addr]
}

fn machine(config: Config, program: &[u8]) -> Probed {
    machine_with(config, Probe::default(), program)
}

fn machine_with(config: Config, vic: Probe, program: &[u8]) -> Probed {
    let cpu = Cpu::new(Regs {
        pc: START,
        s: 0xFF,
        p: 0x24,
        ..Regs::default()
    });
    let chips = Chips {
        vic,
        cia1: Probe::default(),
        cia2: Probe::default(),
        sid: SidProbe::default(),
    };
    let mut m = Machine::new(cpu, roms(), config, chips, ()).unwrap();
    let end = START + program.len() as u16;
    let code = [program, &abs(JMP, end)].concat();
    let at = START as usize;
    m.ram_mut()[at..at + code.len()].copy_from_slice(&code);
    m
}

const LDA_IMM: u8 = 0xA9;
const LDA_ABS: u8 = 0xAD;
const LDA_ZP: u8 = 0xA5;
const STA_ZP: u8 = 0x85;
const STA_ABS: u8 = 0x8D;

fn abs(op: u8, addr: u16) -> [u8; 3] {
    let [lo, hi] = addr.to_le_bytes();
    [op, lo, hi]
}

/// Sets the DDR to `$2F` and the port to `value`.
fn bank(value: u8) -> Vec<u8> {
    vec![LDA_IMM, 0x2F, STA_ZP, 0x00, LDA_IMM, value, STA_ZP, 0x01]
}

/// Reads each address into zero page from `$10` on, then writes `$77` to each.
fn probe(addrs: &[u16]) -> Vec<u8> {
    let mut code = Vec::new();
    for (i, &addr) in addrs.iter().enumerate() {
        code.extend(abs(LDA_ABS, addr));
        code.extend([STA_ZP, 0x10 + i as u8]);
    }
    code.extend([LDA_IMM, 0x77]);
    for &addr in addrs {
        code.extend(abs(STA_ABS, addr));
    }
    code
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Ram,
    Basic,
    Kernal,
    Chargen,
    Io,
}
use Seen::*;

#[test]
fn every_port_value_selects_the_documented_memory_configuration() {
    // C64PRG10 p. 264, GAME = EXROM = 1: columns 1111, 011X, 101X and 001X, with CHAREN
    // choosing I/O (set) or the character ROM (clear) wherever the column says IO/C.
    let table: [(u8, [Seen; 5]); 8] = [
        (0b111, [Ram, Basic, Io, Ram, Kernal]),
        (0b110, [Ram, Ram, Io, Ram, Kernal]),
        (0b101, [Ram, Ram, Io, Ram, Ram]),
        (0b100, [Ram, Ram, Ram, Ram, Ram]),
        (0b011, [Ram, Basic, Chargen, Ram, Kernal]),
        (0b010, [Ram, Ram, Chargen, Ram, Kernal]),
        (0b001, [Ram, Ram, Chargen, Ram, Ram]),
        (0b000, [Ram, Ram, Ram, Ram, Ram]),
    ];
    let addrs = [0x8000, 0xA000, 0xD018, 0xC000, 0xE000];
    let ram = [0x18, 0x1A, 0x1D, 0x1C, 0x1E];
    for (lhc, expected) in table {
        let mut program = bank(0x30 | lhc);
        program.extend(probe(&addrs));
        let mut m = machine(Config::default(), &program);
        for (&addr, &byte) in addrs.iter().zip(&ram) {
            m.ram_mut()[addr as usize] = byte;
        }

        m.run(200);

        let seen: Vec<Seen> = (0..5)
            .map(|i| match m.ram_mut()[0x10 + i] {
                b if b == ram[i] => Ram,
                BASIC_BYTE => Basic,
                KERNAL_BYTE => Kernal,
                CHARGEN_BYTE => Chargen,
                0x18 => Io,
                b => panic!("unexpected byte {b:02X}"),
            })
            .collect();
        assert_eq!(seen, expected, "reads with LHC = {lhc:03b}");
        for (i, &addr) in addrs.iter().enumerate() {
            let under = m.ram_mut()[addr as usize];
            if expected[i] == Io {
                assert_eq!(under, ram[i], "I/O writes leave RAM alone");
            } else {
                assert_eq!(under, 0x77, "writes to {addr:04X} reach RAM");
            }
        }
        let vic_writes = if expected[2] == Io {
            vec![(0xD018, 0x77)]
        } else {
            vec![]
        };
        assert_eq!(
            m.vic().writes,
            vic_writes,
            "VIC writes with LHC = {lhc:03b}"
        );
    }
}

const JMP: u8 = 0x4C;
const NOP: u8 = 0xEA;

/// Code that takes exactly `n` ≥ 2 cycles: `LDY #o; LDX #0; DEX; BNE; DEY; BNE` loops
/// (1286o + 1), `LDX #i; DEX; BNE` loops (5i + 1), then `NOP`s (2) and at most one `LDA $FF`
/// (3). Short enough to stay in one page, so no branch pays a page-crossing cycle.
fn delay(mut n: u64) -> Vec<u8> {
    let mut code = Vec::new();
    while n >= 1286 + 8 {
        let o = ((n - 8) / 1286).min(255);
        code.extend([
            0xA0, o as u8, 0xA2, 0x00, 0xCA, 0xD0, 0xFD, 0x88, 0xD0, 0xF8,
        ]);
        n -= 1286 * o + 1;
    }
    while n >= 8 {
        let i = ((n - 3) / 5).min(256);
        code.extend([0xA2, i as u8, 0xCA, 0xD0, 0xFD]);
        n -= 5 * i + 1;
    }
    if n % 2 == 1 {
        code.extend([LDA_ZP, 0xFF]);
        n -= 3;
    }
    code.extend(std::iter::repeat_n(NOP, n as usize / 2));
    code
}

/// What `$00` and `$01` read after `setup` runs.
fn port_after(setup: &[u8]) -> (u8, u8) {
    let mut program = setup.to_vec();
    program.extend([LDA_ZP, 0x00, STA_ZP, 0x10, LDA_ZP, 0x01, STA_ZP, 0x11]);
    let mut m = machine(Config::default(), &program);

    m.run(100);

    (m.ram_mut()[0x10], m.ram_mut()[0x11])
}

#[test]
fn the_port_powers_on_as_inputs_reading_17() {
    assert_eq!(port_after(&[]), (0x00, 0x17));
    assert_eq!(
        port_after(&[LDA_IMM, 0xFF, STA_ZP, 0x01]),
        (0x00, 0x17),
        "data written to inputs is latched, not read back"
    );
}

#[test]
fn outputs_read_back_and_inputs_follow_the_board() {
    // VICE c64pla.c: LORAM, HIRAM, CHAREN and the cassette sense (bit 4) are pulled up, the
    // motor line (bit 5) reads 0 as an input, and the write line (bit 3) keeps its last level.
    let kernal_setup = bank(0x37);
    assert_eq!(port_after(&kernal_setup), (0x2F, 0x37));
    assert_eq!(port_after(&bank(0x00)), (0x2F, 0x10));
    let all_out = [LDA_IMM, 0xEF, STA_ZP, 0x00, LDA_IMM, 0xB7, STA_ZP, 0x01];
    assert_eq!(port_after(&all_out), (0xEF, 0xB7));
    let float_6_high_7_low = [
        LDA_IMM, 0xC0, STA_ZP, 0x00, LDA_IMM, 0x40, STA_ZP, 0x01, LDA_IMM, 0x00, STA_ZP, 0x00,
    ];
    assert_eq!(
        port_after(&float_6_high_7_low),
        (0x00, 0x57),
        "floating bits hold the level they drove"
    );
    let mut release = bank(0x3F);
    release.extend([LDA_IMM, 0x07, STA_ZP, 0x00]);
    assert_eq!(port_after(&release), (0x07, 0x1F));
}

/// Charges bits 6–7 as outputs, floats them with a `$00` write in cycle 14, then reads `$01`
/// in cycle `at`. Returns the read value and the cycle of the CIA1 read placed 3 cycles before.
fn faded(config: Config, at: u64) -> (u8, u64) {
    const FLOAT: u64 = 14;
    let mut program = vec![
        LDA_IMM, 0xC0, STA_ZP, 0x00, LDA_IMM, 0xC0, STA_ZP, 0x01, LDA_IMM, 0x00, STA_ZP, 0x00,
    ];
    program.extend(delay(at - (FLOAT + 7)));
    program.extend(abs(LDA_ABS, 0xDC00));
    program.extend([LDA_ZP, 0x01, STA_ZP, 0x10]);
    let mut m = machine(config, &program);

    m.run(at + 10);

    (m.ram_mut()[0x10], m.cia1().reads[0].0)
}

#[test]
fn floating_bits_6_and_7_keep_their_charge_for_the_fade_time() {
    // The $00 write that floats them lands in cycle 14; VICE drops the charge once
    // `set_clk < clk`, so the last charged read is in cycle 14 + 350000.
    let last = 14 + 350_000;
    assert_eq!(faded(Config::default(), last), (0xD7, last - 3));
    assert_eq!(faded(Config::default(), last + 1), (0x17, last - 2));

    let quick = Config {
        fade_cycles: 100,
        ..Config::default()
    };
    assert_eq!(faded(quick.clone(), 114), (0xD7, 111));
    assert_eq!(faded(quick, 115), (0x17, 112));
}

fn sids(extra: &[u16]) -> Config {
    Config {
        extra_sids: extra.to_vec(),
        ..Config::default()
    }
}

#[test]
fn sids_decode_32_byte_slots_and_mirror_the_main_sid_elsewhere_in_d400_d7ff() {
    let config = sids(&[0xD420, 0xD500, 0xDE00, 0xDFE0]);
    let writes = [
        0xD400, 0xD41F, 0xD420, 0xD43F, 0xD440, 0xD4FF, 0xD500, 0xD520, 0xD7E0, 0xDE00, 0xDE20,
        0xDFC0, 0xDFFF,
    ];
    let reads = [0xD45F, 0xD501, 0xDE1F, 0xDE20, 0xDFDF, 0xDFE5];
    let mut program = vec![LDA_IMM, 0x99];
    for addr in writes {
        program.extend(abs(STA_ABS, addr));
    }
    for (i, addr) in reads.into_iter().enumerate() {
        program.extend(abs(LDA_ABS, addr));
        program.extend([STA_ZP, 0x10 + i as u8]);
    }
    let vic = Probe {
        phi1: Some(0x35),
        ..Probe::default()
    };
    let mut m = machine_with(config, vic, &program);

    m.run(200);

    assert_eq!(
        m.sid().writes,
        [
            (0, 0x00, 0x99),
            (0, 0x1F, 0x99),
            (1, 0x00, 0x99),
            (1, 0x1F, 0x99),
            (0, 0x00, 0x99),
            (0, 0x1F, 0x99),
            (2, 0x00, 0x99),
            (0, 0x00, 0x99),
            (0, 0x00, 0x99),
            (3, 0x00, 0x99),
            (4, 0x1F, 0x99),
        ],
        "$DE20 and $DFC0 belong to no SID"
    );
    assert_eq!(m.sid().reads, [(0, 0x1F), (2, 0x01), (3, 0x1F), (4, 0x05)]);
    assert_eq!(
        &m.ram_mut()[0x10..0x16],
        [0x50, 0x52, 0x53, 0x35, 0x35, 0x54],
        "unmapped I/O reads the open bus"
    );
    assert_eq!(
        m.ram_mut()[0xDE20],
        power_on(0xDE20),
        "nor does the RAM below"
    );
}

#[test]
fn extra_sids_must_sit_where_psid_v3_allows() {
    let cpu = || Cpu::new(Regs::default());
    let chips = || Chips {
        vic: Probe::default(),
        cia1: Probe::default(),
        cia2: Probe::default(),
        sid: SidProbe::default(),
    };
    let build = |extra: &[u16]| Machine::new(cpu(), roms(), sids(extra), chips(), ()).err();

    for ok in [0xD420, 0xD7E0, 0xDE00, 0xDFE0] {
        assert_eq!(build(&[ok]), None, "${ok:04X}");
    }
    for bad in [
        0xD400, 0xD410, 0xD421, 0xD800, 0xDDE0, 0xDFF0, 0xE000, 0x0000,
    ] {
        assert_eq!(
            build(&[bad]),
            Some(ConfigError::SidAddress(bad)),
            "${bad:04X}"
        );
    }
    assert_eq!(
        build(&[0xD500, 0xDE00, 0xD500]),
        Some(ConfigError::DuplicateSid(0xD500))
    );
}

#[test]
fn d7ff_takes_the_exit_code_only_when_the_config_maps_it() {
    let mut program = vec![LDA_IMM, 0x2A];
    program.extend(abs(STA_ABS, 0xD7FF));
    program.extend(abs(LDA_ABS, 0xD7FF));
    let exit = Config {
        exit_register: true,
        ..Config::default()
    };
    let mut on = machine(exit.clone(), &program);
    let mut off = machine(Config::default(), &program);
    let mut banked_out = machine(exit, &[bank(0x30), program].concat());

    on.run(50);
    off.run(50);
    banked_out.run(50);

    assert_eq!(on.exit_code(), Some(0x2A));
    assert_eq!(
        on.sid().writes,
        [],
        "the register shadows the SID for writes"
    );
    assert_eq!(on.sid().reads, [(0, 0x1F)], "but not for reads");
    assert_eq!(off.exit_code(), None);
    assert_eq!(off.sid().writes, [(0, 0x1F, 0x2A)]);
    assert_eq!(
        banked_out.exit_code(),
        None,
        "it is I/O, so RAM replaces it"
    );
    assert_eq!(banked_out.ram_mut()[0xD7FF], 0x2A);
}

#[test]
fn colour_ram_keeps_a_nibble_under_the_open_bus() {
    // Write $A7 to $D800 and $3C to $DBFF with I/O in, then $55 to $D800 with the character
    // ROM in (which reaches the RAM below), then read both back with I/O in again.
    let mut program = vec![LDA_IMM, 0xA7];
    program.extend(abs(STA_ABS, 0xD800));
    program.extend([LDA_IMM, 0x3C]);
    program.extend(abs(STA_ABS, 0xDBFF));
    program.extend(bank(0x33));
    program.extend([LDA_IMM, 0x55]);
    program.extend(abs(STA_ABS, 0xD800));
    program.extend(bank(0x37));
    program.extend(abs(LDA_ABS, 0xD800));
    program.extend([STA_ZP, 0x10]);
    program.extend(abs(LDA_ABS, 0xDBFF));
    program.extend([STA_ZP, 0x11]);
    let vic = Probe {
        phi1: Some(0x35),
        ..Probe::default()
    };
    let mut idle_bus = machine(Config::default(), &program);
    let mut driven_bus = machine_with(Config::default(), vic, &program);

    idle_bus.run(100);
    driven_bus.run(100);

    assert_eq!(&idle_bus.ram_mut()[0x10..0x12], [0xF7, 0xFC]);
    assert_eq!(&driven_bus.ram_mut()[0x10..0x12], [0x37, 0x3C]);
    assert_eq!(idle_bus.ram_mut()[0xD800], 0x55);
    assert_eq!(idle_bus.ram_mut()[0xDBFF], power_on(0xDBFF));
}

#[test]
fn io_is_dispatched_by_page() {
    let mut program = vec![LDA_IMM, 0x0F];
    for (op, addr) in [
        (STA_ABS, 0xD418),
        (LDA_ABS, 0xDC0D),
        (STA_ABS, 0xDD00),
        (LDA_ABS, 0xD3FF),
        (STA_ABS, 0xDC00),
        (LDA_ABS, 0xDD0D),
        (STA_ABS, 0xD020),
    ] {
        program.extend(abs(op, addr));
    }
    let mut m = machine(Config::default(), &program);

    m.run(40);

    let reads = |chip: &Probe| chip.reads.iter().map(|r| r.1).collect::<Vec<_>>();
    assert_eq!(reads(m.vic()), [0xD3FF]);
    assert_eq!(m.vic().writes, [(0xD020, 0x0D)]);
    assert_eq!(reads(m.cia1()), [0xDC0D]);
    assert_eq!(m.cia1().writes, [(0xDC00, 0xFF)]);
    assert_eq!(reads(m.cia2()), [0xDD0D]);
    assert_eq!(m.cia2().writes, [(0xDD00, 0x0D)]);
    assert_eq!(m.sid().writes, [(0, 0x18, 0x0F)]);
}
