//! T1 testprogs (spec §4.1): a program autostarts as `LOAD` and `RUN` would leave it, and ends
//! by writing its exit code to the debug-cartridge register `$D7FF`. Tests that boot the real
//! ROMs need `files/ROM/`, so they are `#[ignore]`d.

use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::{Cia, CiaModel, Output};
use sidra_machine::vic::{Revision, Vic};
use sidra_machine::{Chips, Config, Machine, PrgError, Roms, Sid, TestOutcome};

#[derive(Clone)]
struct NoSid;

impl Sid for NoSid {
    fn catch_up(&mut self, _: u64) {}
    fn read(&mut self, _: u8, _: u8) -> u8 {
        0
    }
    fn write(&mut self, _: u8, _: u8, _: u8) {}
}

type C64 = Machine<Vic, Cia, Cia, NoSid>;

/// A machine whose KERNAL runs `program` from `$E000` after RESET.
fn machine(program: &[u8], config: Config) -> C64 {
    let mut kernal = vec![0xEA; 0x2000];
    kernal[..program.len()].copy_from_slice(program);
    kernal[0x1FFC..].copy_from_slice(&[0x00, 0xE0, 0x00, 0xE0]);
    let roms = Roms::new(&[0; 0x2000], &kernal, &[0; 0x1000]).unwrap();
    let chips = Chips {
        vic: Vic::new(Revision::Mos6569),
        cia1: Cia::new(CiaModel::Mos6526, Output::Irq),
        cia2: Cia::new(CiaModel::Mos6526, Output::Nmi),
        sid: NoSid,
    };
    let mut m = Machine::new(Cpu::new(Regs::default()), roms, config, chips, ()).unwrap();
    m.cpu.reset();
    m
}

fn with_exit_register() -> Config {
    Config {
        exit_register: true,
        ..Config::default()
    }
}

#[test]
fn a_test_ends_with_the_code_written_to_d7ff() {
    for code in [0x00, 0xFF] {
        // LDA #code; STA $D7FF; JMP $E005
        let program = [0xA9, code, 0x8D, 0xFF, 0xD7, 0x4C, 0x05, 0xE0];
        let mut m = machine(&program, with_exit_register());

        let outcome = m.run_test(1000);

        assert_eq!(outcome, TestOutcome::Exit(code));
        assert!(m.cycle() < 20, "stops after the write: {}", m.cycle());
    }
}

#[test]
fn a_test_that_never_writes_d7ff_reaches_the_limit() {
    let program = [0x4C, 0x00, 0xE0];
    let mut m = machine(&program, with_exit_register());

    let outcome = m.run_test(1000);

    assert_eq!(outcome, TestOutcome::Timeout);
    assert_eq!(m.cycle(), 1000);
}

#[test]
fn autostart_leaves_what_load_and_typing_run_would() {
    let mut m = machine(&[0x4C, 0x00, 0xE0], Config::default());

    m.autostart(&[0x01, 0x08, 0xAA, 0xBB, 0xCC]).unwrap();

    let ram = m.ram();
    assert_eq!(ram[0x0801..0x0804], [0xAA, 0xBB, 0xCC]);
    for pointer in [0x2D, 0x2F, 0x31] {
        assert_eq!(ram[pointer..pointer + 2], [0x04, 0x08], "${pointer:02X}");
    }
    assert_eq!(ram[0x0277..0x027B], *b"RUN\r");
    assert_eq!(ram[0xC6], 4);
}

#[test]
fn autostart_rejects_a_prg_without_a_load_address_or_past_ffff() {
    let mut m = machine(&[0x4C, 0x00, 0xE0], Config::default());

    assert_eq!(m.autostart(&[0x01]), Err(PrgError::NoLoadAddress));
    assert_eq!(
        m.autostart(&[0xFE, 0xFF, 1, 2, 3]),
        Err(PrgError::TooLong(0x10001))
    );
    assert_eq!(m.autostart(&[0xFE, 0xFF, 1, 2]), Ok(()));
}

#[test]
fn prg_errors_say_what_is_wrong() {
    assert_eq!(
        PrgError::NoLoadAddress.to_string(),
        "PRG has no load address"
    );
    assert_eq!(
        PrgError::TooLong(0x10001).to_string(),
        "PRG runs past $FFFF to $10000"
    );
}

#[test]
#[ignore = "needs files/ROM"]
fn an_autostarted_basic_program_reports_its_exit_code() {
    let rom = |name: &str| {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../files/ROM")
            .join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let roms = Roms::new(
        &rom("basic.901226-01.bin"),
        &rom("kernal.901227-03.bin"),
        &rom("characters.901225-01.bin"),
    )
    .unwrap();
    let chips = Chips {
        vic: Vic::new(Revision::Mos6569),
        cia1: Cia::new(CiaModel::Mos6526, Output::Irq),
        cia2: Cia::new(CiaModel::Mos6526, Output::Nmi),
        sid: NoSid,
    };
    let mut m: C64 = Machine::new(
        Cpu::new(Regs::default()),
        roms,
        with_exit_register(),
        chips,
        (),
    )
    .unwrap();
    m.cold_boot(5_000_000).unwrap();
    // 10 POKE 55295,42
    let mut prg = vec![0x01, 0x08, 0x0F, 0x08, 0x0A, 0x00, 0x97];
    prg.extend(b"55295,42\0\0\0");

    m.autostart(&prg).unwrap();
    let outcome = m.run_test(5_000_000);

    assert_eq!(outcome, TestOutcome::Exit(42));
}
