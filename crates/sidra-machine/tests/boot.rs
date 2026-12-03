//! §3.5: power-on state, the KERNAL cold boot to `READY.` and the post-boot snapshot. Tests
//! that boot the real ROMs need `files/ROM/` (not redistributed), so they are `#[ignore]`d;
//! run them with `cargo test -p sidra-machine --test boot -- --ignored`.

use std::path::PathBuf;

use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{
    BootError, Chips, Config, KernalRevision, Machine, Observer, RamInit, Rom, RomError, Roms, Sid,
};

#[derive(Clone)]
struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

/// Every I/O access, reads included.
#[derive(Clone, Default)]
struct Trace(Vec<(u64, u16, u8, bool)>);

impl Observer for Trace {
    fn io(&mut self, cycle: u64, addr: u16, value: u8, write: bool) {
        self.0.push((cycle, addr, value, write));
    }
}

type C64<O = ()> = Machine<Vic, Cia, Cia, NoSid, O>;

/// Enough for the KERNAL's RAM test and BASIC's banner (about 2.5M cycles on PAL).
const BOOT_LIMIT: u64 = 5_000_000;

fn rom(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../files/ROM")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn real_roms() -> Roms {
    Roms::new(
        &rom("basic.901226-01.bin"),
        &rom("kernal.901227-03.bin"),
        &rom("characters.901225-01.bin"),
    )
    .unwrap()
}

fn machine(roms: Roms, config: Config) -> C64 {
    machine_with(roms, config, ())
}

fn machine_with<O: Observer>(roms: Roms, config: Config, observer: O) -> C64<O> {
    let chips = Chips {
        vic: Vic::new(Revision::Mos6569),
        cia1: Cia::new(CiaModel::Mos6526, Output::Irq),
        cia2: Cia::new(CiaModel::Mos6526, Output::Nmi),
        sid: NoSid,
    };
    Machine::new(Cpu::new(Regs::default()), roms, config, chips, observer).unwrap()
}

/// `text` in screen codes (letters `A`–`Z` are 1–26, the rest as ASCII).
fn screen_codes(text: &str) -> Vec<u8> {
    text.bytes()
        .map(|b| if b.is_ascii_uppercase() { b - b'@' } else { b })
        .collect()
}

#[test]
#[ignore = "needs files/ROM"]
fn a_cold_boot_reaches_ready() {
    let mut m = machine(real_roms(), Config::default());
    m.cold_boot(BOOT_LIMIT).unwrap();
    let row = |n: usize| m.ram()[0x0400 + 40 * n..][..40].to_vec();
    assert_eq!(
        row(1)[4..35],
        screen_codes("**** COMMODORE 64 BASIC V2 ****")
    );
    assert_eq!(
        row(3)[1..39],
        screen_codes("64K RAM SYSTEM  38911 BASIC BYTES FREE")
    );
    assert_eq!(row(5)[..6], screen_codes("READY."));
}

fn blank_roms() -> Roms {
    Roms::new(&[0; 0x2000], &[0; 0x2000], &[0; 0x1000]).unwrap()
}

#[test]
fn power_on_ram_follows_vices_c64_pattern() {
    let m = machine(blank_roms(), Config::default());
    let ram = m.ram();
    assert_eq!(ram[..8], [0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00]);
    assert_eq!(
        ram[0x4000..0x4008],
        [0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF]
    );
    assert_eq!(
        ram[0xFFF8..],
        [0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF]
    );
}

#[test]
fn the_ram_pattern_can_be_overridden() {
    let ram = RamInit {
        start_value: 0xAA,
        value_invert: 0,
        ..RamInit::default()
    };
    let m = machine(
        blank_roms(),
        Config {
            ram,
            ..Config::default()
        },
    );
    assert_eq!(m.ram()[..4], [0xAA, 0xAA, 0xAA, 0xAA]);
    assert_eq!(m.ram()[0x4000..0x4004], [0x55, 0x55, 0x55, 0x55]);
}

fn seeded(seed: Option<u64>) -> Vec<u8> {
    let config = Config {
        ram: RamInit {
            seed,
            ..RamInit::default()
        },
        ..Config::default()
    };
    machine(blank_roms(), config).ram().to_vec()
}

#[test]
fn ram_is_randomized_only_with_a_seed() {
    let pattern = seeded(None);
    let flips = |ram: &[u8]| -> u32 {
        ram.iter()
            .zip(&pattern)
            .map(|(a, b)| (a ^ b).count_ones())
            .sum()
    };
    assert_eq!(seeded(Some(1)), seeded(Some(1)));
    assert_ne!(seeded(Some(1)), seeded(Some(2)));
    // VICE flips each bit with probability 0.1 %: about 524 of 524288.
    for seed in [1, 2, 3] {
        let n = flips(&seeded(Some(seed)));
        assert!((350..700).contains(&n), "seed {seed}: {n} flips");
    }
}

#[test]
#[ignore = "needs files/ROM"]
fn restoring_the_post_boot_snapshot_matches_a_fresh_cold_boot() {
    const N: u64 = 1_000_000;
    let config = Config {
        ram: RamInit {
            seed: Some(7),
            ..RamInit::default()
        },
        ..Config::default()
    };
    let boot = || {
        let mut m = machine_with(real_roms(), config.clone(), Trace::default());
        m.cold_boot(BOOT_LIMIT).unwrap();
        m
    };
    let mut restored = boot();
    let snapshot = restored.clone();
    restored.run(N / 3);
    restored = snapshot.clone();
    restored.run(N);
    let mut fresh = boot();
    fresh.run(N);

    assert_eq!(restored.cycle(), fresh.cycle());
    assert_eq!(restored.cpu.regs, fresh.cpu.regs);
    assert!(
        restored.observer().0 == fresh.observer().0,
        "I/O traces differ"
    );
    assert!(restored.ram() == fresh.ram(), "RAM differs");
    // The KERNAL's 60 Hz timer IRQ ran about 60 times, scanning the keyboard each time.
    assert!(fresh.observer().0.len() > snapshot.observer().0.len() + 300);
}

/// A KERNAL that resets to `program` at `$E000`, with `version` at `$FF80` and a NOP just
/// before the idle loop.
fn kernal(version: u8, program: &[u8]) -> Roms {
    let mut kernal = vec![0; 0x2000];
    kernal[..program.len()].copy_from_slice(program);
    kernal[0x05CC..0x05D0].copy_from_slice(&[0xEA, 0x4C, 0xCD, 0xE5]); // NOP; JMP $E5CD
    kernal[0x1F80] = version;
    kernal[0x1FFC..0x1FFE].copy_from_slice(&[0x00, 0xE0]);
    Roms::new(&[0; 0x2000], &kernal, &[0; 0x1000]).unwrap()
}

const TO_IDLE: [u8; 3] = [0x4C, 0xCD, 0xE5]; // JMP $E5CD
const FOREVER: [u8; 3] = [0x4C, 0x00, 0xE0]; // JMP $E000

#[test]
fn a_boot_resets_the_cpu_and_stops_at_the_idle_loop() {
    let mut m = machine(kernal(0x03, &TO_IDLE), Config::default());
    assert_eq!(m.cold_boot(100), Ok(()));
    // Seven reset cycles, then the three of the JMP.
    assert_eq!((m.cycle(), m.cpu.regs.pc, m.cpu.regs.s), (10, 0xE5CD, 0xFD));
}

#[test]
fn a_boot_ends_only_at_an_instruction_boundary() {
    // JMP $E5CC; NOP: the PC reads $E5CD while the NOP is still in its second cycle.
    let mut m = machine(kernal(0x03, &[0x4C, 0xCC, 0xE5]), Config::default());
    assert_eq!(m.cold_boot(100), Ok(()));
    assert_eq!(m.cycle(), 12);
}

#[test]
fn a_boot_that_never_reaches_the_idle_loop_times_out() {
    let mut m = machine(kernal(0x03, &FOREVER), Config::default());
    assert_eq!(m.cold_boot(1000), Err(BootError::Timeout(1000)));
    assert_eq!(m.cycle(), 1000);
}

#[test]
fn the_kernal_revision_is_read_from_ff80() {
    let revision = |version| kernal(version, &[]).kernal_revision();
    assert_eq!(revision(0xAA), KernalRevision::Rev1);
    assert_eq!(revision(0x00), KernalRevision::Rev2);
    assert_eq!(revision(0x03), KernalRevision::Rev3);
    assert_eq!(revision(0x43), KernalRevision::Unknown(0x43));
}

#[test]
fn rev_1_and_unknown_kernals_boot_only_when_allowed() {
    for (version, revision) in [
        (0xAA, KernalRevision::Rev1),
        (0x43, KernalRevision::Unknown(0x43)),
    ] {
        let mut m = machine(kernal(version, &TO_IDLE), Config::default());
        assert_eq!(m.cold_boot(100), Err(BootError::Kernal(revision)));
        assert_eq!(m.cycle(), 0);
        let any = Config {
            any_kernal: true,
            ..Config::default()
        };
        assert_eq!(
            machine(kernal(version, &TO_IDLE), any).cold_boot(100),
            Ok(())
        );
    }
    let mut m = machine(kernal(0x00, &TO_IDLE), Config::default());
    assert_eq!(m.cold_boot(100), Ok(()));
}

#[test]
fn rom_and_boot_errors_explain_themselves() {
    let basic = RomError {
        rom: Rom::Basic,
        len: 0,
    };
    assert_eq!(basic.to_string(), "the BASIC ROM is 0 bytes, expected 8192");
    let chargen = RomError {
        rom: Rom::Chargen,
        len: 4097,
    };
    assert_eq!(
        chargen.to_string(),
        "the character ROM is 4097 bytes, expected 4096"
    );
    let short = RomError {
        rom: Rom::Kernal,
        len: 8191,
    };
    assert_eq!(
        short.to_string(),
        "the KERNAL ROM is 8191 bytes, expected 8192"
    );
    assert_eq!(
        BootError::Timeout(5).to_string(),
        "the KERNAL did not reach READY. within 5 cycles"
    );
    assert_eq!(
        BootError::Kernal(KernalRevision::Rev1).to_string(),
        "KERNAL rev 1 (901227-01) is not booted by default; use rev 3 (901227-03)"
    );
    assert_eq!(
        BootError::Kernal(KernalRevision::Unknown(0x43)).to_string(),
        "unknown KERNAL (version byte $43 at $FF80); use rev 3 (901227-03)"
    );
    assert_eq!(KernalRevision::Rev2.to_string(), "KERNAL rev 2 (901227-02)");
    assert_eq!(KernalRevision::Rev3.to_string(), "KERNAL rev 3 (901227-03)");
}
