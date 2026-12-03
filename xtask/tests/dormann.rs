use std::path::{Path, PathBuf};
use xtask::t1::dormann::{self, End, Listing, Program, Verdict};

fn suite(file: &str) -> String {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../verification/suites/dormann");
    std::fs::read_to_string(dir.join(file)).unwrap()
}

#[test]
fn the_success_trap_is_the_jmp_after_the_first_success_invocation() {
    let functional = suite("6502_functional_test.lst");
    let interrupt = suite("6502_interrupt_test.lst");

    assert_eq!(Listing::new(&functional).success(), Some(0x3469));
    assert_eq!(Listing::new(&interrupt).success(), Some(0x06F5));
}

#[test]
fn the_decimal_test_ends_at_done_and_reports_through_error() {
    let decimal = suite("6502_decimal_test.lst");
    let listing = Listing::new(&decimal);

    assert_eq!(listing.label("DONE"), Some(0x024B));
    assert_eq!(listing.label("ERROR"), Some(0x000B));
    assert_eq!(listing.success(), None);
}

#[test]
fn the_decimal_test_checks_only_the_nmos_defined_flags() {
    let decimal = suite("6502_decimal_test.lst");
    let listing = Listing::new(&decimal);

    let config = ["cputype", "chk_a", "chk_n", "chk_v", "chk_z", "chk_c"].map(|n| listing.label(n));

    assert_eq!(
        config,
        [Some(0), Some(1), Some(0), Some(0), Some(0), Some(1)]
    );
}

#[test]
fn an_unknown_label_is_absent() {
    let decimal = suite("6502_decimal_test.lst");

    assert_eq!(Listing::new(&decimal).label("NOPE"), None);
}

fn program(code: &[u8], end: End) -> Program {
    let mut memory = vec![0; 0x10000];
    memory[0x0200..0x0200 + code.len()].copy_from_slice(code);
    Program {
        memory,
        entry: 0x0200,
        end,
        port: None,
    }
}

#[test]
fn reaching_the_success_trap_passes() {
    // $0200: NOP; JMP $0201
    let p = program(&[0xEA, 0x4C, 0x01, 0x02], End::Trap(0x0201));

    assert_eq!(dormann::run(p, 1_000), Verdict::Pass);
}

#[test]
fn any_other_self_loop_fails_at_its_address() {
    // $0200: LDA #0; BEQ *
    let p = program(&[0xA9, 0x00, 0xF0, 0xFE], End::Trap(0x3469));

    assert_eq!(dormann::run(p, 1_000), Verdict::Fail { pc: 0x0202 });
}

#[test]
fn a_jam_fails_at_its_address() {
    // $0200: NOP; JAM
    let p = program(&[0xEA, 0x02], End::Trap(0x3469));

    assert_eq!(dormann::run(p, 1_000), Verdict::Fail { pc: 0x0201 });
}

#[test]
fn only_a_branch_to_self_can_be_skipped() {
    // $0200: LDA #$FE; BNE +0; BNE *
    let mut p = program(&[0xA9, 0xFE, 0xD0, 0x00, 0xD0, 0xFE], End::Trap(0x3469));

    assert!(p.nop_trap(0x0200).is_err());
    assert!(p.nop_trap(0x0202).is_err());
    assert_eq!(p.nop_trap(0x0204), Ok(()));
    assert_eq!(
        p.memory[0x0200..0x0206],
        [0xA9, 0xFE, 0xD0, 0x00, 0xEA, 0xEA]
    );
}

#[test]
fn exhausting_the_budget_times_out() {
    // $0200: NOP; JMP $0200
    let p = program(&[0xEA, 0x4C, 0x00, 0x02], End::Trap(0x3469));

    assert_eq!(dormann::run(p, 1_000), Verdict::Timeout);
}

#[test]
fn reaching_done_passes_only_when_error_is_clear() {
    // $0200: LDA #n; STA $0B; NOP; DONE at $0205
    let done = End::Done {
        at: 0x0205,
        error: 0x000B,
    };
    let clear = program(&[0xA9, 0x00, 0x85, 0x0B, 0xEA], done);
    let set = program(&[0xA9, 0x01, 0x85, 0x0B, 0xEA], done);

    assert_eq!(dormann::run(clear, 1_000), Verdict::Pass);
    assert_eq!(dormann::run(set, 1_000), Verdict::Fail { pc: 0x0205 });
}

fn load(name: &str) -> Program {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../verification/suites/dormann");
    dormann::load(&dir, name).unwrap()
}

fn passes(name: &str) -> Verdict {
    dormann::run(load(name), dormann::BUDGET)
}

#[test]
fn the_functional_test_passes() {
    assert_eq!(passes("6502_functional_test"), Verdict::Pass);
}

#[test]
fn the_decimal_test_passes_on_the_nmos_flags() {
    assert_eq!(passes("6502_decimal_test"), Verdict::Pass);
}

#[test]
fn concurrent_nmi_hijacks_brk_as_on_a_real_nmos_6502() {
    // The listing: "unexpected B-flag! - this may fail on a real 6502".
    assert_eq!(passes("6502_interrupt_test"), Verdict::Fail { pc: 0x075C });
}

#[test]
fn the_interrupt_test_passes_through_the_feedback_port_past_the_nmos_traps() {
    let mut program = load("6502_interrupt_test");
    // $075C: B-flag seen by NMI; $06F3: the hijacked BRK is lost.
    program.nop_trap(0x075C).unwrap();
    program.nop_trap(0x06F3).unwrap();

    assert_eq!(dormann::run(program, dormann::BUDGET), Verdict::Pass);
}
