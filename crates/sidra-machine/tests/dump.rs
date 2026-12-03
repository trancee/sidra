//! The SID-write dump formats (spec §3.14, Constitution C6, C10 and U10): sidra's versioned
//! native format and VICE's `-sounddev dump` format (`docs/VICE_sound_dump_format.txt`).

mod common;

use common::{NoSid, stub_roms, tune};
use sidra_machine::Config;
use sidra_machine::dump::{self, Dump, ReadError, ReadErrorKind, Record};
use sidra_machine::session::{Hardware, Overrides, Session};
use sidra_sidfile::SidFile;

fn rec(cycle: u64, chip: u8, reg: u8, value: u8) -> Record {
    Record {
        cycle,
        chip,
        reg,
        value,
    }
}

/// The 3-SID example from the pinned VICE copy, with init at 342 cycles after the load.
fn three_sids() -> Vec<Record> {
    vec![
        rec(342, 0, 24, 15),
        rec(510, 1, 24, 15),
        rec(516, 2, 24, 5),
        rec(19661, 0, 1, 1),
        rec(19667, 1, 1, 2),
        rec(19673, 2, 1, 3),
    ]
}

fn native(records: &[Record]) -> String {
    let mut out = String::new();
    dump::write(records, &mut out).unwrap();
    out
}

fn vice(records: &[Record]) -> String {
    let mut out = String::new();
    dump::write_vice(records, &mut out).unwrap();
    out
}

#[test]
fn the_native_format_declares_its_version_and_keeps_absolute_cycles_and_chips() {
    assert_eq!(
        native(&three_sids()),
        "sidra-dump 1\n342 0 24 15\n510 1 24 15\n516 2 24 5\n19661 0 1 1\n19667 1 1 2\n19673 2 1 3\n"
    );
    assert_eq!(native(&[]), "sidra-dump 1\n");
}

#[test]
fn the_vice_format_matches_the_pinned_example() {
    assert_eq!(
        vice(&three_sids()),
        "342 24 15\n168 24 15\n6 24 5\n19145 1 1\n6 1 2\n6 1 3\n"
    );
    assert_eq!(vice(&[]), "");
}

#[test]
fn reading_gives_back_what_was_written() {
    assert_eq!(dump::read(&native(&three_sids())), Ok(three_sids()));
    assert_eq!(dump::read("sidra-dump 1\n"), Ok(vec![]));
    // VICE's format has no chip column, so everything reads as SID #1.
    let folded: Vec<_> = three_sids()
        .iter()
        .map(|r| Record { chip: 0, ..*r })
        .collect();
    assert_eq!(dump::read_vice(&vice(&three_sids())), Ok(folded));
    assert_eq!(dump::read_vice(""), Ok(vec![]));
}

fn error(line: usize, kind: ReadErrorKind) -> ReadError {
    ReadError { line, kind }
}

#[test]
fn a_bad_native_dump_says_which_line_and_why() {
    use ReadErrorKind::*;
    for (text, expected) in [
        ("", error(1, MissingHeader)),
        ("1 0 24 15\n", error(1, MissingHeader)),
        ("sidra-dump 1 \n", error(1, MissingHeader)),
        ("sidra-dump 2\n1 0 24 15\n", error(1, UnsupportedVersion(2))),
        ("sidra-dump 1\n1 0 24\n", error(2, Fields { found: 3 })),
        ("sidra-dump 1\n1 0 24 15 0\n", error(2, Fields { found: 5 })),
        ("sidra-dump 1\n1 0 x 15\n", error(2, Number)),
        ("sidra-dump 1\n1 0 24 256\n", error(2, Number)),
        ("sidra-dump 1\n1 256 24 15\n", error(2, Number)),
        (
            "sidra-dump 1\n18446744073709551616 0 24 15\n",
            error(2, Number),
        ),
        ("sidra-dump 1\n5 0 24 15\n5 1 24 15\n", error(3, Backwards)),
        ("sidra-dump 1\n1 0 24 15", error(2, Truncated)),
        ("sidra-dump 1", error(1, Truncated)),
    ] {
        assert_eq!(dump::read(text), Err(expected), "{text:?}");
    }
    let edge = "sidra-dump 1\n0 0 0 0\n18446744073709551615 255 255 255\n";
    assert_eq!(
        dump::read(edge),
        Ok(vec![rec(0, 0, 0, 0), rec(u64::MAX, 255, 255, 255)])
    );
}

#[test]
fn a_bad_vice_dump_says_which_line_and_why() {
    use ReadErrorKind::*;
    for (text, expected) in [
        ("6 24\n", error(1, Fields { found: 2 })),
        ("6 0 24 15\n", error(1, Fields { found: 4 })),
        ("6 24 256\n", error(1, Number)),
        ("-6 24 15\n", error(1, Number)),
        ("18446744073709551615 24 15\n1 24 15\n", error(2, Overflow)),
        ("6 24 15\n6 24 15", error(2, Truncated)),
    ] {
        assert_eq!(dump::read_vice(text), Err(expected), "{text:?}");
    }
    assert_eq!(
        dump::read_vice("0 255 255\n"),
        Ok(vec![rec(0, 0, 255, 255)])
    );
}

#[test]
fn read_errors_explain_themselves() {
    let message = |kind| error(7, kind).to_string();
    assert_eq!(
        message(ReadErrorKind::MissingHeader),
        "line 7: expected the header `sidra-dump 1`"
    );
    assert_eq!(
        message(ReadErrorKind::UnsupportedVersion(2)),
        "line 7: unsupported version 2 (this sidra reads version 1)"
    );
    assert_eq!(
        message(ReadErrorKind::Fields { found: 3 }),
        "line 7: wrong number of fields (3)"
    );
    assert_eq!(
        message(ReadErrorKind::Number),
        "line 7: a field is not a number in range"
    );
    assert_eq!(
        message(ReadErrorKind::Backwards),
        "line 7: the cycle does not increase"
    );
    assert_eq!(
        message(ReadErrorKind::Overflow),
        "line 7: the cycle count overflows"
    );
    assert_eq!(
        message(ReadErrorKind::Truncated),
        "line 7: the last line has no line feed"
    );
}

#[test]
fn the_dump_observer_keeps_every_sid_write_with_its_chip_and_cycle() {
    // Init: LDA #$0F; STA $D418; LDA #$21; STA $D404; RTS.
    let code = [
        0xA9, 0x0F, 0x8D, 0x18, 0xD4, 0xA9, 0x21, 0x8D, 0x04, 0xD4, 0x60,
    ];
    let tune = SidFile::parse(&tune(0x1000, 0x1000, 0x100A, 1, &code)).unwrap();
    let hardware = Hardware::for_tune(&tune, Overrides::default());
    let config = Config {
        any_kernal: true,
        ..Config::default()
    };
    let mut session = Session::new(
        stub_roms(),
        config,
        hardware,
        NoSid,
        Dump::default(),
        &tune,
        1,
    )
    .unwrap();
    let loaded = session.machine().cycle();
    session.machine_mut().run(40_000);
    let records = &session.machine().observer().0;
    let writes: Vec<_> = records.iter().map(|r| (r.chip, r.reg, r.value)).collect();
    assert_eq!(writes, [(0, 24, 15), (0, 4, 0x21)]);
    // STA abs writes on its last cycle; LDA # and STA abs take 6 cycles in all.
    assert_eq!(records[1].cycle - records[0].cycle, 6);
    assert!(records[0].cycle > loaded);
}

/// A sink that takes `room` bytes, then fails.
struct Sink {
    room: usize,
}

impl std::fmt::Write for Sink {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.room = self.room.checked_sub(s.len()).ok_or(std::fmt::Error)?;
        Ok(())
    }
}

#[test]
fn a_failing_sink_fails_the_write_wherever_it_runs_out() {
    let (native_len, vice_len) = (native(&three_sids()).len(), vice(&three_sids()).len());
    for room in 0..native_len {
        assert!(
            dump::write(&three_sids(), &mut Sink { room }).is_err(),
            "{room}"
        );
    }
    for room in 0..vice_len {
        assert!(
            dump::write_vice(&three_sids(), &mut Sink { room }).is_err(),
            "{room}"
        );
    }
    assert!(dump::write(&three_sids(), &mut Sink { room: native_len }).is_ok());
    assert!(dump::write_vice(&three_sids(), &mut Sink { room: vice_len }).is_ok());
    let error = error(1, ReadErrorKind::Truncated);
    assert!(std::fmt::Write::write_fmt(&mut Sink { room: 0 }, format_args!("{error}")).is_err());
}
