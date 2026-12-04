//! VICE testprogs in T1 (spec §4.1): the exitcode rows of `testbench/x64sc-testlist.txt`
//! under `CPU/`, `CIA/` and `interrupts/`, each on the CIA models and VIC-II it names. Tests
//! that run programs need `files/ROM/` and the testprogs cache, so they are `#[ignore]`d.

use sidra_cpu::{Cpu, Regs};
use sidra_machine::cia::CiaModel;
use sidra_machine::vic::Revision;
use sidra_sid::Model;
use xtask::t1::vice::{self, Expect, Row};

fn row(dir: &str, prg: &str, limit: u64, cia: CiaModel) -> Row {
    Row {
        dir: dir.into(),
        prg: prg.into(),
        limit,
        cia,
        vic: Revision::Mos6569,
        expect: Expect::Pass,
        mount: None,
        sid: Model::Mos6581,
    }
}

#[test]
fn exitcode_rows_without_a_cia_option_run_on_both_models() {
    let list = "\
# CPU 6510
../CPU/asap/,cpu_anc.prg,exitcode,10000000
../CPU/asap/,cpu_anc.prg,screenshot,10000000
../CIA/irqdelay/,irqdelay.prg,exitcode,3000000,cia-new
../CIA/irqdelay/,irqdelay-old.prg,exitcode,3000000,cia-old,comment:a,b
../C64/bankio/,bankio.prg,exitcode,10000000
../interrupts/irqnmi/,irqnmi.prg,interactive,0
";

    let rows = vice::parse(list).unwrap();

    assert_eq!(
        rows,
        [
            row("CPU/asap", "cpu_anc.prg", 10_000_000, CiaModel::Mos6526),
            row("CPU/asap", "cpu_anc.prg", 10_000_000, CiaModel::Mos6526A),
            row(
                "CIA/irqdelay",
                "irqdelay.prg",
                3_000_000,
                CiaModel::Mos6526A
            ),
            row(
                "CIA/irqdelay",
                "irqdelay-old.prg",
                3_000_000,
                CiaModel::Mos6526
            ),
        ]
    );
}

#[test]
fn sid_rows_run_on_the_model_they_name_and_on_the_6581_otherwise() {
    let list = "\
../SID/busvalue/,busvalue.prg,exitcode,5500000,cia-old
../SID/detect/,detect-1-old.prg,exitcode,6400000,sid-old,cia-old
../SID/detect/,detect-1-new.prg,exitcode,6400000,sid-new,cia-old
../SID/bitfade/,delayenv3.prg,analyzer,0
";

    let rows = vice::parse(list).unwrap();

    let sids: Vec<_> = rows.iter().map(|r| (r.prg.as_str(), r.sid)).collect();
    assert_eq!(
        sids,
        [
            ("busvalue.prg", Model::Mos6581),
            ("detect-1-old.prg", Model::Mos6581),
            ("detect-1-new.prg", Model::Mos8580),
        ]
    );
}

#[test]
fn options_set_the_vic_the_expected_outcome_and_the_mounted_image() {
    let list = "\
../CPU/Acid800/,cpu_timing_ntsc.prg,exitcode,23000000,vicii-ntsc,cia-old
../CPU/x/,old.prg,exitcode,1,vicii-ntscold,vicii-pal,cia-old
../CPU/cpujam/,cpujam02.prg,exitcode,5500000,expect:timeout,cia-old
../CIA/sdr/,icr.prg,exitcode,16000000,cia-new,expect:error
../CPU/cpuport/,,exitcode,100000,mountcrt:initvalue.crt,cia-old
";

    let rows = vice::parse(list).unwrap();

    let vics: Vec<_> = rows.iter().map(|r| r.vic).collect();
    let expects: Vec<_> = rows.iter().map(|r| r.expect).collect();
    assert_eq!(
        vics,
        [
            Revision::Mos6567R8,
            Revision::Mos6569,
            Revision::Mos6569,
            Revision::Mos6569,
            Revision::Mos6569
        ]
    );
    assert_eq!(
        expects,
        [
            Expect::Pass,
            Expect::Pass,
            Expect::Timeout,
            Expect::Error,
            Expect::Pass
        ]
    );
    assert_eq!(rows[4].mount.as_deref(), Some("CPU/cpuport/initvalue.crt"));
    assert_eq!(rows[4].prg, "");
}

#[test]
fn an_unknown_option_or_a_bad_limit_is_an_error() {
    for (list, error) in [
        (
            "../CPU/a/,a.prg,exitcode,1,reu512k\n",
            "testlist line 1: unknown option reu512k",
        ),
        (
            "../CPU/a/,a.prg,exitcode,ten\n",
            "testlist line 1: bad cycle limit ten",
        ),
        (
            "\n../CPU/a/,a.prg,exitcode,1,expect:maybe\n",
            "testlist line 2: unknown option expect:maybe",
        ),
    ] {
        assert_eq!(vice::parse(list), Err(error.to_string()));
    }
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn testprogs() -> std::path::PathBuf {
    root().join(".cache/vice-testprogs-r46460")
}

#[test]
#[ignore = "needs files/ROM and the testprogs cache"]
fn a_row_passes_when_the_outcome_matches_its_expectation() {
    let booted = xtask::t1::boot(
        &root().join("files/ROM"),
        Cpu::new(Regs::default()),
        CiaModel::Mos6526,
        Revision::Mos6569,
        Model::Mos6581,
    )
    .unwrap();
    let anc = row("CPU/asap", "cpu_las.prg", 10_000_000, CiaModel::Mos6526);
    let jam = Row {
        expect: Expect::Timeout,
        ..row("CPU/cpujam", "cpujam02.prg", 5_500_000, CiaModel::Mos6526)
    };
    let wrong = Row {
        expect: Expect::Error,
        ..anc.clone()
    };

    let results: Vec<_> = [&anc, &jam, &wrong]
        .map(|r| vice::run(&booted, &testprogs(), r))
        .into();

    assert_eq!(
        results,
        [
            "pass".to_string(),
            "pass".to_string(),
            "FAIL (exit $00, expected an error)".to_string()
        ]
    );
}

#[test]
#[ignore = "needs the testprogs cache"]
fn the_real_testlist_parses() {
    let path = testprogs().join("testbench/x64sc-testlist.txt");
    let list = std::fs::read_to_string(&path).unwrap();

    let rows = vice::parse(&list).unwrap();

    assert!(rows.len() > 400, "{}", rows.len());
}

#[test]
#[ignore = "needs files/ROM and the testprogs cache"]
fn check_runs_every_row_and_lists_the_excluded_images_and_programs() {
    let (lines, _) = vice::check(&root()).unwrap();

    for line in [
        "verify t1: vice CPU/asap/cpu_las.prg [6526, PAL]: pass",
        "verify t1: vice CPU/asap/cpu_las.prg [6526A, PAL]: pass",
        "verify t1: vice CIA/1581/ciaflag.d81: excluded (out of scope: needs disk; disk emulation out of scope)",
        "verify t1: vice CPU/cpuport/initvalue.crt: excluded (out of scope: needs a cartridge; cartridge emulation out of scope)",
        "verify t1: vice SID/busvalue/busvalue.prg [6526, PAL, 6581]: pass",
        "verify t1: vice SID/detect/detect-1-new.prg [6526, PAL, 8580]: deferred (the 8580 gate is M7)",
        "verify t1: vice SID/noiselfsrinit/simple-6581.prg: excluded (out of scope: listed in the r46460 testlist but missing from the revision)",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line}\n{lines:#?}");
    }
    for prg in ["ciaflag.prg", "simple-6581.prg ["] {
        assert!(!lines.iter().any(|l| l.contains(prg)), "{prg}\n{lines:#?}");
    }
}
