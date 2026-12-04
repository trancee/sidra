//! The T0 rule (spec §4.1): sidra's SID-write stream against `vsid -sounddev dump`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use sidra_machine::dump::Record;
use xtask::t0::{self, Outcome};

fn stream(writes: &[(u64, u8, u8)]) -> Vec<Record> {
    writes
        .iter()
        .map(|&(cycle, reg, value)| Record {
            cycle,
            chip: 0,
            reg,
            value,
        })
        .collect()
}

#[test]
fn a_stream_shifted_by_a_constant_offset_matches() {
    let vice = stream(&[(1000, 4, 0x41), (1010, 1, 7), (20656, 4, 0x40)]);
    let ours = stream(&[(1003, 4, 0x41), (1013, 1, 7), (20659, 4, 0x40)]);

    let outcome = t0::compare(&vice, &ours, 30_000);

    assert_eq!(outcome, Outcome::Match { offset: 3 });
}

#[test]
fn one_gap_off_by_a_cycle_is_reported_at_that_write() {
    let vice = stream(&[(1000, 4, 0x41), (1010, 1, 7), (20656, 4, 0x40)]);
    let ours = stream(&[(1003, 4, 0x41), (1013, 1, 7), (20660, 4, 0x40)]);

    let outcome = t0::compare(&vice, &ours, 30_000);

    assert_eq!(outcome, Outcome::Differs { index: 2 });
}

#[test]
fn vsids_volume_write_before_init_is_not_compared() {
    let vice = stream(&[(342, 0x18, 0x0F), (1000, 4, 0x41), (1010, 1, 7)]);
    let ours = stream(&[(1003, 4, 0x41), (1013, 1, 7)]);

    let outcome = t0::compare(&vice, &ours, 30_000);

    assert_eq!(outcome, Outcome::Match { offset: 3 });
}

#[test]
fn a_write_missing_before_the_window_ends_is_a_difference() {
    let vice = stream(&[(1000, 4, 0x41), (1010, 1, 7), (20656, 4, 0x40)]);
    let ours = stream(&[(1003, 4, 0x41), (1013, 1, 7)]);

    let outcome = t0::compare(&vice, &ours, 30_000);

    assert_eq!(outcome, Outcome::Differs { index: 2 });
}

#[test]
fn writes_at_or_after_the_window_end_are_not_compared() {
    let vice = stream(&[(1000, 4, 0x41), (1010, 1, 7), (29_997, 4, 0x40)]);
    let ours = stream(&[(1003, 4, 0x41), (1013, 1, 7)]);

    let outcome = t0::compare(&vice, &ours, 30_000);

    assert_eq!(outcome, Outcome::Match { offset: 3 });
}

#[test]
fn a_different_value_is_a_difference() {
    let vice = stream(&[(1000, 4, 0x41), (1010, 1, 7)]);
    let ours = stream(&[(1003, 4, 0x41), (1013, 1, 8)]);

    let outcome = t0::compare(&vice, &ours, 30_000);

    assert_eq!(outcome, Outcome::Differs { index: 1 });
}

#[test]
fn up_to_twenty_subtunes_are_all_compared() {
    assert_eq!(t0::sample(20, 3), (1..=20).collect::<Vec<u16>>());
}

#[test]
fn more_than_twenty_subtunes_are_sampled_evenly_from_the_start_song() {
    assert_eq!(
        t0::sample(23, 1),
        [
            1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 17, 18, 19, 20, 21, 22
        ]
    );
    assert_eq!(
        t0::sample(40, 5),
        [
            5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27, 29, 31, 33, 35, 37, 39, 1, 3
        ]
    );
}

#[test]
fn an_exemption_is_read_per_tune_and_subtune() {
    let text = r#"
        [[exemption]]
        tune = "Platoon.sid"
        subtune = 2
        reason = "vsid drops the IRQ the spec keeps"
        section = "3.7"
        start = 812
    "#;

    let list = t0::List::parse(text).unwrap();

    assert_eq!(
        list.exemption("Platoon.sid", 2),
        Some(&t0::Exemption {
            reason: "vsid drops the IRQ the spec keeps".into(),
            section: "3.7".into(),
            start: 812,
        })
    );
    assert_eq!(list.exemption("Platoon.sid", 1), None);
}

#[test]
fn an_exemption_without_a_reason_is_rejected() {
    let text = r#"
        [[exemption]]
        tune = "Platoon.sid"
        subtune = 2
        section = "3.7"
        start = 812
    "#;

    let err = t0::List::parse(text).unwrap_err();

    assert!(err.contains("reason"), "{err}");
}

const LIST: &str = r#"
    [[exemption]]
    tune = "Platoon.sid"
    subtune = 2
    reason = "vsid drops the IRQ the spec keeps"
    section = "3.7"
    start = 812

    [[known]]
    tune = "Rambo.sid"
    subtune = 3
    issue = "99-cia-irq-latency.md"
"#;

#[test]
fn a_difference_from_an_exemptions_start_on_passes() {
    let list = t0::List::parse(LIST).unwrap();

    let verdict = list.verdict("Platoon.sid", 2, &Outcome::Differs { index: 812 });

    assert!(verdict.passed, "{}", verdict.text);
}

#[test]
fn a_difference_before_an_exemptions_start_fails() {
    let list = t0::List::parse(LIST).unwrap();

    let verdict = list.verdict("Platoon.sid", 2, &Outcome::Differs { index: 811 });

    assert!(!verdict.passed, "{}", verdict.text);
}

#[test]
fn a_known_failure_passes_and_names_its_issue() {
    let list = t0::List::parse(LIST).unwrap();

    let verdict = list.verdict("Rambo.sid", 3, &Outcome::Differs { index: 5 });

    assert!(verdict.passed, "{}", verdict.text);
    assert!(
        verdict.text.contains("99-cia-irq-latency.md"),
        "{}",
        verdict.text
    );
}

#[test]
fn a_known_failure_that_now_matches_fails_until_it_is_removed() {
    let list = t0::List::parse(LIST).unwrap();

    let verdict = list.verdict("Rambo.sid", 3, &Outcome::Match { offset: 0 });

    assert!(!verdict.passed, "{}", verdict.text);
}

#[test]
fn any_other_difference_fails() {
    let list = t0::List::parse(LIST).unwrap();

    let verdict = list.verdict("Rambo.sid", 2, &Outcome::Differs { index: 5 });

    assert!(!verdict.passed, "{}", verdict.text);
}

/// A PSID (or RSID) v3 header for a PAL (or `ntsc`) tune with `songs` subtunes and a second
/// SID at `$D420` when `two_sids`, with one `RTS` at `$1000` as its payload.
fn sid_file(magic: &[u8; 4], songs: u16, two_sids: bool, ntsc: bool) -> Vec<u8> {
    let mut b = vec![0; 0x7C];
    b[..4].copy_from_slice(magic);
    b[4..6].copy_from_slice(&3u16.to_be_bytes());
    b[6..8].copy_from_slice(&0x7Cu16.to_be_bytes());
    b[10..12].copy_from_slice(&0x1000u16.to_be_bytes());
    if magic == b"PSID" {
        b[8..10].copy_from_slice(&0x1000u16.to_be_bytes());
        b[12..14].copy_from_slice(&0x1000u16.to_be_bytes());
    } else {
        b.extend([0x00, 0x10]);
    }
    b[14..16].copy_from_slice(&songs.to_be_bytes());
    b[16..18].copy_from_slice(&1u16.to_be_bytes());
    b[0x77] = if ntsc { 0x08 } else { 0x04 };
    if two_sids {
        b[0x7A] = 0x42;
    }
    b.push(0x60);
    b
}

fn executable(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A workspace whose corpus is a PAL PSID with two subtunes, an RSID, a 2SID PSID and an NTSC
/// PSID. Its fake `vsid` logs each run's subtune and `-limitcycles` to `vsid.log` and dumps,
/// after its pre-init volume write, `$D404` = `$41` at cycle 1342 and `$D404` = subtune + `$40`
/// at cycle 1001342. The fake `sidra` it returns dumps the same writes as subtune 1, 339 cycles
/// earlier, and then `$D404` = 0 at cycle 59104880: past the end of 60 s of PAL, but not of
/// NTSC, less the last frame.
fn workspace(name: &str) -> (PathBuf, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    std::fs::create_dir_all(dir.join("verification")).unwrap();
    std::fs::copy(
        root.join("verification/oracles.toml"),
        dir.join("verification/oracles.toml"),
    )
    .unwrap();
    std::fs::write(dir.join("verification/t0-exemptions.toml"), "").unwrap();
    std::fs::create_dir_all(dir.join("files")).unwrap();
    for (name, file) in [
        ("A", sid_file(b"PSID", 2, false, false)),
        ("B", sid_file(b"RSID", 1, false, false)),
        ("C", sid_file(b"PSID", 1, true, false)),
        ("D", sid_file(b"PSID", 1, false, true)),
    ] {
        std::fs::write(dir.join(format!("files/{name}.sid")), file).unwrap();
    }
    executable(
        &dir.join(".tools/vice-3.10/bin/vsid"),
        r#"while [ $# -gt 1 ]; do
  case "$1" in -tune) tune=$2;; -limitcycles) limit=$2;; -soundarg) out=$2;; esac
  shift
done
echo "$tune $limit" >> "$(dirname "$0")/vsid.log"
printf '342 24 15\n1000 4 65\n1000000 4 %d\n' $((tune + 64)) > "$out"
"#,
    );
    let sidra = dir.join("sidra");
    executable(
        &sidra,
        "printf '1003 4 65\\n1000000 4 65\\n58103877 4 0\\n'\n",
    );
    (dir, sidra)
}

#[test]
fn t0_compares_every_subtune_of_every_single_sid_psid() {
    let (dir, sidra) = workspace("t0-run");

    let (lines, passed) = t0::run(&dir, &sidra).unwrap();

    assert_eq!(
        lines,
        [
            "verify t0: A.sid #1: ok (offset -339)",
            "verify t0: A.sid #2: differs at write 1",
            "verify t0: D.sid #1: differs at write 2",
        ]
    );
    assert!(!passed);
    let log = std::fs::read_to_string(dir.join(".tools/vice-3.10/bin/vsid.log")).unwrap();
    let mut runs: Vec<_> = log.lines().collect();
    runs.sort();
    assert_eq!(runs, ["1 59114880", "1 61363800", "2 59114880"]);
}
