//! The T2 gates (spec §4.3): sidra's metrics against reSIDfp, judged per subtune relative to the
//! reSID-vs-reSIDfp spread, with 6581 floors and corpus medians.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use sidra_machine::Roms;
use sidra_sidfile::SidFile;
use xtask::spread::{self, Row};
use xtask::t2::{self, List};

const SPREAD: &str = "\
tune,subtune,format,degenerate,snr_db,lsd_db,env_act_max_db,env_act_p95_max_db
A,1,PSID,,12.0,2.0,1.0,4.0
A,2,PSID,,14.0,2.5,2.0,6.0
B,1,PSID,,11.0,2.2,1.5,5.0
C,1,PSID,silent,0.0,9.0,0.0,0.0
D,1,RSID,,13.0,2.0,1.0,4.0
";

/// sidra's metrics for subtunes A#1, A#2 and B#1 as `(snr, lsd, env_act, env_act_p95)`
/// against reSIDfp; against vsid they agree worse (SNR -10 dB, LSD 20 dB, envelopes 30 dB).
fn ours(rows: [(f64, f64, f64, f64); 3]) -> Vec<Row> {
    let mut csv = String::from(
        "tune,subtune,snr_db,lsd_db,env_act_max_db,env_act_p95_max_db,\
         vice_snr_db,vice_lsd_db,vice_env_act_max_db,vice_env_act_p95_max_db\n",
    );
    for ((tune, n), (snr, lsd, env, p95)) in [("A", 1), ("A", 2), ("B", 1)].into_iter().zip(rows) {
        csv += &format!("{tune},{n},{snr},{lsd},{env},{p95},-10,20,30,30\n");
    }
    spread::parse(&csv).unwrap()
}

/// Metrics exactly at each subtune's spread.
fn at_spread() -> [(f64, f64, f64, f64); 3] {
    [
        (12.0, 2.0, 1.0, 4.0),
        (14.0, 2.5, 2.0, 6.0),
        (11.0, 2.2, 1.5, 5.0),
    ]
}

fn judge(ours: &[Row], known: &str) -> (Vec<String>, bool) {
    let list = List::parse(known).unwrap();
    t2::judge(&spread::parse(SPREAD).unwrap(), ours, &list).unwrap()
}

#[test]
fn subtunes_within_the_spread_margins_pass_and_ungated_rows_need_no_metrics() {
    let mut rows = at_spread();
    rows[0] = (12.0 - 3.0, 2.0 + 0.5, 1.0 + 1.0, 4.0 + 2.0);

    let (lines, passed) = judge(&ours(rows), "");

    assert!(passed, "{lines:#?}");
    assert_eq!(
        lines.len(),
        3 + 2,
        "one line per gated subtune, then one per median"
    );
}

#[test]
fn each_relative_gate_fails_just_past_its_margin() {
    let gates = [
        ((12.0 - 3.1, 2.0, 1.0, 4.0), "snr_db"),
        ((12.0, 2.0 + 0.6, 1.0, 4.0), "lsd_db"),
        ((12.0, 2.0, 1.0 + 1.1, 4.0), "env_act_max_db"),
        ((12.0, 2.0, 1.0, 4.0 + 2.1), "env_act_p95_max_db"),
    ];
    for (row, gate) in gates {
        let mut rows = at_spread();
        rows[0] = row;

        let (lines, passed) = judge(&ours(rows), "");

        assert!(!passed, "{gate}");
        assert!(lines[0].starts_with("verify t2: A #1 (reSIDfp): ") && lines[0].contains(gate));
        assert!(!lines[0].contains("ok"), "{}", lines[0]);
    }
}

#[test]
fn the_6581_floors_fail_a_subtune_within_its_spread_margin() {
    let spread = SPREAD.replace("B,1,PSID,,11.0,2.2,1.5,5.0", "B,1,PSID,,3.0,5.2,4.5,13.0");
    let floors = [
        ((1.4, 5.2, 4.5, 13.0), "snr_db"),
        ((3.0, 5.5, 4.5, 13.0), "lsd_db"),
        ((3.0, 5.2, 5.1, 13.0), "env_act_max_db"),
        ((3.0, 5.2, 4.5, 14.6), "env_act_p95_max_db"),
    ];
    for (row, gate) in floors {
        let mut rows = at_spread();
        rows[2] = row;
        let list = List::parse("").unwrap();

        let (lines, passed) =
            t2::judge(&spread::parse(&spread).unwrap(), &ours(rows), &list).unwrap();

        assert!(!passed, "{gate}");
        assert!(lines[2].contains(gate), "{}", lines[2]);
    }
}

#[test]
fn corpus_medians_below_the_limits_fail_the_tier() {
    let rows = [
        (10.0, 2.0, 1.0, 4.0),
        (10.0, 2.5, 2.0, 6.0),
        (11.0, 2.2, 1.5, 5.0),
    ];
    let spread = SPREAD
        .replace(",12.0,", ",10.0,")
        .replace(",14.0,", ",10.0,");
    let list = List::parse("").unwrap();

    let (lines, passed) = t2::judge(&spread::parse(&spread).unwrap(), &ours(rows), &list).unwrap();

    assert!(!passed);
    assert!(lines[..3].iter().all(|l| l.ends_with("ok")), "{lines:#?}");
    assert!(
        lines[3].contains("median snr_db") && !lines[3].ends_with("ok"),
        "{}",
        lines[3]
    );
    assert!(
        lines[4].contains("median lsd_db") && lines[4].ends_with("ok"),
        "{}",
        lines[4]
    );
}

#[test]
fn a_subtune_that_agrees_better_with_vsid_is_gated_on_its_vsid_metrics() {
    let mut rows = ours([(0.0, 9.0, 20.0, 20.0), at_spread()[1], at_spread()[2]]);
    for (metric, value) in [("snr", "12.0"), ("lsd", "2.0"), ("env_act_max", "1.0")] {
        rows[0].insert(format!("vice_{metric}_db"), value.into());
    }
    rows[0].insert("vice_env_act_p95_max_db".into(), "4.0".into());

    let (lines, passed) = judge(&rows, "");

    assert!(passed, "{lines:#?}");
    assert_eq!(
        lines[0],
        "verify t2: A #1 (vsid): snr 12.00 dB, lsd 2.00 dB: ok"
    );
    assert_eq!(
        lines[1],
        "verify t2: A #2 (reSIDfp): snr 14.00 dB, lsd 2.50 dB: ok"
    );
    assert_eq!(lines[3], "verify t2: median snr_db 12.00: ok");
}

#[test]
fn a_replayed_subtune_is_reported_as_a_vsid_replay() {
    let list = List::parse("")
        .unwrap()
        .with_replays("[[replay]]\ntune = \"A\"\nsubtune = 2\nissue = \"113\"\nreason = \"r\"\n")
        .unwrap();

    let (lines, passed) =
        t2::judge(&spread::parse(SPREAD).unwrap(), &ours(at_spread()), &list).unwrap();

    assert!(passed, "{lines:#?}");
    assert_eq!(
        lines[1],
        "verify t2: A #2 (vsid replay, 113; reSIDfp): snr 14.00 dB, lsd 2.50 dB: ok"
    );
}

#[test]
fn a_subtune_without_sidra_metrics_fails() {
    let mut rows = ours(at_spread());
    rows.remove(1);

    let (lines, passed) = judge(&rows, "");

    assert!(!passed);
    assert!(
        lines[1].contains("A #2") && lines[1].contains("no metrics"),
        "{}",
        lines[1]
    );
}

#[test]
fn known_failures_pass_until_they_are_fixed() {
    let known = r#"
        [[known]]
        tune = "A"
        subtune = 1
        issue = "87"

        [[known]]
        tune = "A"
        subtune = 2
        issue = "87"

        [[known]]
        median = "snr_db"
        issue = "88"
    "#;
    let mut rows = at_spread();
    rows[0].0 = 0.0;
    rows[1].0 = 0.0;

    let (lines, passed) = judge(&ours(rows), known);
    assert!(passed, "{lines:#?}");
    assert!(lines[0].contains("known failure") && lines[0].contains("87"));
    assert!(lines[3].contains("known failure") && lines[3].contains("88"));

    let (lines, passed) = judge(&ours(at_spread()), known);
    assert!(!passed);
    assert!(
        lines[0].contains("remove it from the known failures"),
        "{}",
        lines[0]
    );
    assert!(
        lines[3].contains("remove it from the known failures"),
        "{}",
        lines[3]
    );
}

#[test]
fn an_excluded_tune_is_not_judged_and_needs_no_metrics() {
    let excluded = r#"
        [[excluded]]
        tune = "B"
        issue = "91"
        reason = "the oracles disagree"
    "#;
    let mut rows = ours(at_spread());
    rows.remove(2);

    let (lines, passed) = judge(&rows, excluded);

    assert!(passed, "{lines:#?}");
    assert_eq!(lines.len(), 2 + 1 + 2, "{lines:#?}");
    assert_eq!(
        lines[2],
        "verify t2: B: excluded (91): the oracles disagree"
    );
    let error = List::parse("[[excluded]]\ntune = \"B\"").unwrap_err();
    assert!(error.contains("excluded 1: missing"), "{error}");
}

#[test]
fn a_known_entry_missing_a_field_is_rejected() {
    for entry in [
        "subtune = 1\nissue = \"87\"",
        "tune = \"A\"\nissue = \"87\"",
        "tune = \"A\"\nsubtune = 1",
        "median = \"snr_db\"",
    ] {
        let error = List::parse(&format!("[[known]]\n{entry}")).unwrap_err();

        assert!(error.contains("known 1: missing"), "{error}");
    }
}

#[test]
fn a_listed_subtune_is_rendered_as_a_replay_of_its_vsid_dump() {
    let root = PathBuf::from("/w");
    let corpus = spread::parse("tune,path,sids\nA,files/A.sid,1\nB,files/B.sid,1\n").unwrap();
    let list = List::parse("")
        .unwrap()
        .with_replays("[[replay]]\ntune = \"A\"\nsubtune = 2\nissue = \"113\"\nreason = \"r\"\n")
        .unwrap();

    let (renders, _) = t2::renders(&root, &spread::parse(SPREAD).unwrap(), &corpus, &list).unwrap();

    let replays: Vec<_> = renders
        .iter()
        .map(|r| (r.name.as_str(), r.replay.clone()))
        .filter(|(_, replay)| replay.is_some())
        .collect();
    let dump = Some(root.join(".cache/t2/vsid-dump/A-2.txt"));
    assert_eq!(
        replays,
        [
            ("A-2-sidra-mix", dump.clone()),
            ("A-2-sidra-v1", dump.clone()),
            ("A-2-sidra-v2", dump.clone()),
            ("A-2-sidra-v3", dump),
        ]
    );
}

/// A workspace whose gated subtunes have their reSIDfp and vsid references, with a `sidra` that writes its
/// output file, then hangs.
fn hanging_workspace() -> (PathBuf, PathBuf) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("t2-cancel");
    let _ = std::fs::remove_dir_all(&root);
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    };
    write("scripts/t2-calibrate/spread-6581.csv", SPREAD);
    write("verification/t2-known.toml", "");
    write("verification/t2-replay.toml", "");
    write(
        ".cache/t2/corpus.csv",
        "tune,path,sids\nA,files/A.sid,1\nB,files/B.sid,1\nC,files/C.sid,1\nD,files/D.sid,1\n",
    );
    for (tune, n) in [("A", 1), ("A", 2), ("B", 1)] {
        write(&format!(".cache/t2/render/{tune}-{n}-vice-mix.wav"), "");
        for part in ["mix", "v1", "v2", "v3"] {
            write(
                &format!(".cache/t2/render/{tune}-{n}-residfp-{part}.wav"),
                "",
            );
        }
    }
    let sidra = write(
        "sidra",
        "#!/bin/sh\nwhile [ $# -gt 0 ]; do [ \"$1\" = -o ] && touch \"$2\"; shift; done\nexec sleep 30\n",
    );
    std::fs::set_permissions(&sidra, std::fs::Permissions::from_mode(0o755)).unwrap();
    (root, sidra)
}

#[test]
fn cancelling_stops_the_renders_and_leaves_no_partial_output() {
    let (root, sidra) = hanging_workspace();
    let cancel = AtomicBool::new(false);
    let started = Instant::now();

    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(500));
            cancel.store(true, Ordering::SeqCst);
        });
        t2::run(&root, &sidra, &cancel)
    });

    assert_eq!(result.unwrap_err(), "cancelled");
    assert!(started.elapsed() < Duration::from_secs(10));
    let dir = root.join(".cache/t2/sidra");
    let left: Vec<_> = std::fs::read_dir(&dir).map_or(vec![], |d| d.collect());
    assert!(left.is_empty(), "{left:?}");
}

/// Replaying sidra's own `--vice-compat` dump into a chip reproduces `sidra render` exactly:
/// the replay differs from the machine render only in where the write stream comes from.
/// Needs `files/ROM/` and `files/Last_Ninja_2.sid`.
#[test]
#[ignore]
fn replaying_sidras_own_dump_reproduces_its_render() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let sidra = xtask::t0::build_sidra(&root).unwrap();
    let run = |args: &[&str]| {
        let out = std::process::Command::new(&sidra)
            .args(args)
            .args(["-s", "4", "--duration", "60", "--roms", "files/ROM"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };
    let tune =
        SidFile::parse(&std::fs::read(root.join("files/Last_Ninja_2.sid")).unwrap()).unwrap();
    let dump =
        String::from_utf8(run(&["dump", "files/Last_Ninja_2.sid", "--vice-compat"])).unwrap();
    let wav = std::env::temp_dir().join("sidra-t2-replay-render.wav");
    run(&[
        "render",
        "files/Last_Ninja_2.sid",
        "--clock",
        "pal",
        "--mono",
        "--rate",
        "48000",
        "--mute",
        "2",
        "-o",
        wav.to_str().unwrap(),
    ]);

    let replayed = t2::replay::render(&roms(&root), &tune, 4, &dump, &[2]).unwrap();

    let rendered = std::fs::read(&wav).unwrap();
    assert_eq!(replayed.len(), rendered.len());
    assert!(replayed == rendered, "the replay differs from the render");
}

fn roms(root: &std::path::Path) -> Roms {
    let read = |name: &str| std::fs::read(root.join("files/ROM").join(name)).unwrap();
    Roms::new(
        &read("basic.901226-01.bin"),
        &read("kernal.901227-03.bin"),
        &read("characters.901225-01.bin"),
    )
    .unwrap()
}
