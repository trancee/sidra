//! The Lorenz harness (spec §4.1). Every test boots the real KERNAL, so they need `files/ROM/`
//! (not redistributed) and are `#[ignore]`d: `cargo test --release -p xtask --test lorenz --
//! --ignored`.

use std::path::{Path, PathBuf};

use xtask::t1::lorenz::{self, Verdict};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn prg(name: &str) -> Vec<u8> {
    std::fs::read(root().join("verification/suites/lorenz").join(name)).unwrap()
}

#[test]
#[ignore = "needs files/ROM"]
fn a_test_that_chains_to_the_next_one_passes() {
    let booted = lorenz::boot(&root().join("files/ROM")).unwrap();

    let verdict = lorenz::run(&booted, &prg("start"), lorenz::LIMIT);

    assert_eq!(verdict, Verdict::Pass);
}

#[test]
#[ignore = "needs files/ROM"]
fn the_last_program_returns_to_ready_after_printing_completed() {
    let booted = lorenz::boot(&root().join("files/ROM")).unwrap();

    let verdict = lorenz::run(&booted, &prg("finish"), lorenz::LIMIT);

    let Verdict::Ready(output) = verdict else {
        panic!("{verdict:?}");
    };
    assert!(output.contains("TEST SUITE V2.15 COMPLETED"), "{output}");
}

#[test]
#[ignore = "needs files/ROM"]
fn traps_fire_only_while_the_kernal_is_mapped() {
    let booted = lorenz::boot(&root().join("files/ROM")).unwrap();
    // 10 SYS2061, then: SEI; copy JMP $0823 from $0820 to $FFE4; LDA #$35; STA $01 (KERNAL
    // out); JMP $FFE4 into the RAM beneath. At $0823: LDA #$37; STA $01; JMP $FFD5.
    let mut prg = vec![0x01, 0x08, 0x0B, 0x08, 0x0A, 0x00, 0x9E];
    prg.extend(b"2061\0\0\0");
    prg.extend([
        0x78, 0xA2, 0x02, 0xBD, 0x20, 0x08, 0x9D, 0xE4, 0xFF, 0xCA, 0x10, 0xF7, 0xA9, 0x35, 0x85,
        0x01, 0x4C, 0xE4, 0xFF,
    ]);
    prg.extend([0x4C, 0x23, 0x08, 0xA9, 0x37, 0x85, 0x01, 0x4C, 0xD5, 0xFF]);

    let verdict = lorenz::run(&booted, &prg, 1_000_000);

    assert_eq!(verdict, Verdict::Pass);
}

#[test]
#[ignore = "needs files/ROM"]
fn a_program_that_never_ends_times_out() {
    let booted = lorenz::boot(&root().join("files/ROM")).unwrap();
    // 10 SYS2061 (a JMP to itself right after the BASIC line).
    let mut hang = vec![0x01, 0x08, 0x0B, 0x08, 0x0A, 0x00, 0x9E];
    hang.extend(b"2061\0\0\0");
    hang.extend([0x4C, 0x0D, 0x08]);

    let verdict = lorenz::run(&booted, &hang, 1_000_000);

    assert_eq!(verdict, Verdict::Timeout);
}

#[test]
#[ignore = "needs files/ROM"]
fn a_failing_test_stops_at_getin_and_shows_what_it_printed() {
    let booted = lorenz::boot(&root().join("files/ROM")).unwrap();
    let mut adca = prg("adca");
    assert_eq!(adca[0x153..0x155], [0x28, 0x6D]); // PLP; ADC DA
    adca[0x154] = 0xED; // SBC DA

    let verdict = lorenz::run(&booted, &adca, lorenz::LIMIT);

    let Verdict::Fail(output) = verdict else {
        panic!("{verdict:?}");
    };
    assert!(output.contains("ADCA"), "{output}");
    for row in ["BEFORE  ", "AFTER   ", "RIGHT   "] {
        assert!(output.contains(row), "{row:?} in {output}");
    }
}
