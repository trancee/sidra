use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use xtask::spread;

const HEADER: &str = "tune,subtune,model,snr_db,lsd_db,degenerate\n";

fn rows(body: &str) -> Vec<spread::Row> {
    spread::parse(&format!("{HEADER}{body}")).unwrap()
}

fn runs() -> Vec<Vec<spread::Row>> {
    vec![
        rows("A,1,6581,10.0,2.0,\nB,1,8580,20.0,1.0,silent\n"),
        rows("A,1,6581,10.5,2.0,\nB,1,8580,19.9,1.0,silent\n"),
        rows("A,1,6581,10.2,2.0,\nB,1,8580,20.1,1.0,silent\n"),
    ]
}

#[test]
fn tolerance_is_twice_the_largest_rerun_spread_per_metric() {
    let tol = spread::tolerance(&runs()).unwrap();

    // snr_db: A spans 10.0..10.5 (0.5), B spans 19.9..20.1 (0.2) -> 2 * 0.5
    assert!((tol["snr_db"] - 1.0).abs() < 1e-9, "{tol:?}");
    assert_eq!(tol["lsd_db"], 0.0);
    assert!(!tol.contains_key("model"));
    assert!(!tol.contains_key("degenerate"));
}

#[test]
fn committed_rows_within_the_tolerance_of_every_rerun_pass() {
    let runs = runs();
    let tol = spread::tolerance(&runs).unwrap();
    // snr_db 10.6 is within 1.0 of 10.0, 10.5 and 10.2
    let committed = rows("A,1,6581,10.6,2.0,\nB,1,8580,20.0,1.0,silent\n");

    spread::check(&committed, &runs, &tol).unwrap();
}

#[test]
fn a_committed_row_perturbed_beyond_the_tolerance_fails() {
    let runs = runs();
    let tol = spread::tolerance(&runs).unwrap();
    // snr_db 11.1 is 1.1 away from run 1's 10.0
    let committed = rows("A,1,6581,11.1,2.0,\nB,1,8580,20.0,1.0,silent\n");

    let err = spread::check(&committed, &runs, &tol).unwrap_err();

    assert!(err.contains("A#1") && err.contains("snr_db"), "{err}");
}

#[test]
fn a_changed_classification_fails_even_with_equal_metrics() {
    let runs = runs();
    let tol = spread::tolerance(&runs).unwrap();
    let committed = rows("A,1,6581,10.2,2.0,\nB,1,8580,20.0,1.0,short (<3 s audible)\n");

    let err = spread::check(&committed, &runs, &tol).unwrap_err();

    assert!(err.contains("B#1") && err.contains("degenerate"), "{err}");
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn plan<'a>(dir: &Path, steps: &'a dyn Fn(&Path) -> Vec<Command>) -> spread::Rerun<'a> {
    spread::Rerun {
        runs: 3,
        cache: dir.join("cache"),
        committed: dir.join("committed"),
        tolerance_file: dir.join("spread-tolerance.toml"),
        provenance: "[machine]\nos = \"test\"\n".into(),
        steps,
    }
}

#[test]
fn cancelling_a_rerun_kills_the_step_and_its_children_and_writes_no_tolerance() {
    let dir = scratch("rerun-cancel");
    let marker = dir.join("marker");
    let steps = |_: &Path| {
        let mut sh = Command::new("sh");
        sh.arg("-c")
            .arg(format!("(sleep 1; touch {}) & wait", marker.display()));
        vec![sh]
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::SeqCst);
    });
    let start = Instant::now();

    let err = spread::rerun(&plan(&dir, &steps), &cancel).unwrap_err();

    assert!(err.contains("cancelled"), "{err}");
    assert!(start.elapsed() < Duration::from_millis(900));
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!marker.exists(), "a child of the step survived the cancel");
    assert!(!dir.join("spread-tolerance.toml").exists());
}

const RUNS: [&str; 3] = [
    "A,1,6581,10.0,2.0,\nB,1,8580,20.0,1.0,silent\n",
    "A,1,6581,10.5,2.0,\nB,1,8580,19.9,1.0,silent\n",
    "A,1,6581,10.2,2.0,\nB,1,8580,20.1,1.0,silent\n",
];

/// Steps that "render" run i by writing RUNS[i-1] as spread-6581.csv (the other groups empty).
fn fixture_steps(dir: &Path) -> Vec<Command> {
    let i: usize = dir.file_name().unwrap().to_str().unwrap()["rerun-".len()..]
        .parse()
        .unwrap();
    let script = format!(
        "printf '{HEADER}{}' > spread-6581.csv && printf '{HEADER}' > spread-8580.csv && printf '{HEADER}' > spread-multisid.csv",
        RUNS[i - 1]
    );
    let mut sh = Command::new("sh");
    sh.arg("-c").arg(script).current_dir(dir);
    vec![sh]
}

fn committed(dir: &Path, body_6581: &str) {
    let c = dir.join("committed");
    std::fs::create_dir_all(&c).unwrap();
    std::fs::write(c.join("spread-6581.csv"), format!("{HEADER}{body_6581}")).unwrap();
    std::fs::write(c.join("spread-8580.csv"), HEADER).unwrap();
    std::fs::write(c.join("spread-multisid.csv"), HEADER).unwrap();
}

#[test]
fn a_rerun_records_the_tolerance_with_its_provenance_and_checks_the_committed_files() {
    let dir = scratch("rerun-ok");
    committed(&dir, "A,1,6581,10.2,2.0,\nB,1,8580,20.0,1.0,silent\n");

    spread::rerun(&plan(&dir, &fixture_steps), &AtomicBool::new(false)).unwrap();

    let written: toml::Table = std::fs::read_to_string(dir.join("spread-tolerance.toml"))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(written["machine"]["os"].as_str(), Some("test"));
    assert_eq!(written["tolerance"]["snr_db"].as_float(), Some(1.0));
    assert_eq!(written["tolerance"]["lsd_db"].as_float(), Some(0.0));
}

#[test]
fn the_committed_baseline_is_pooled_with_the_reruns_as_one_more_sample() {
    let dir = scratch("rerun-pooled");
    // snr_db 10.8 is outside the reruns' 10.0..10.5: pooled spread 0.8 -> 1.6
    committed(&dir, "A,1,6581,10.8,2.0,\nB,1,8580,20.0,1.0,silent\n");

    spread::rerun(&plan(&dir, &fixture_steps), &AtomicBool::new(false)).unwrap();

    let written = std::fs::read_to_string(dir.join("spread-tolerance.toml")).unwrap();
    assert!(written.contains("snr_db = 1.6"), "{written}");
}

#[test]
fn the_recorded_check_uses_the_committed_tolerance_and_the_cached_reruns() {
    let dir = scratch("recorded-check");
    committed(&dir, "A,1,6581,10.2,2.0,\nB,1,8580,20.0,1.0,silent\n");
    let no_steps = |_: &Path| Vec::new();
    spread::rerun(&plan(&dir, &fixture_steps), &AtomicBool::new(false)).unwrap();
    spread::check_recorded(&plan(&dir, &no_steps)).unwrap();
    committed(&dir, "A,1,6581,10.2,2.3,\nB,1,8580,20.0,1.0,silent\n");

    let err = spread::check_recorded(&plan(&dir, &no_steps)).unwrap_err();

    assert!(err.contains("A#1") && err.contains("lsd_db"), "{err}");
}

#[test]
fn empty_metric_cells_must_stay_empty_across_runs() {
    // multi-SID files: 2SID rows have no env_v7_db, which only 3SID rows fill
    let run = |a: &str| spread::parse(&format!("tune,subtune,env_v7_db\nA,1,{a}\nB,1,\n")).unwrap();
    let runs = vec![run("1.0"), run("1.2"), run("1.1")];

    let tol = spread::tolerance(&runs).unwrap();
    spread::check(&run("1.1"), &runs, &tol).unwrap();
    let filled = spread::parse("tune,subtune,env_v7_db\nA,1,1.1\nB,1,0.5\n").unwrap();
    let err = spread::check(&filled, &runs, &tol).unwrap_err();

    assert!((tol["env_v7_db"] - 0.4).abs() < 1e-9, "{tol:?}");
    assert!(err.contains("B#1") && err.contains("env_v7_db"), "{err}");
}

#[test]
fn recording_reuses_the_cached_reruns_without_running_any_step() {
    let dir = scratch("record");
    committed(&dir, "A,1,6581,10.2,2.0,\nB,1,8580,20.0,1.0,silent\n");
    spread::rerun(&plan(&dir, &fixture_steps), &AtomicBool::new(false)).unwrap();
    std::fs::remove_file(dir.join("spread-tolerance.toml")).unwrap();
    let failing = |_: &Path| vec![Command::new("false")];

    spread::record(&plan(&dir, &failing)).unwrap();

    let written = std::fs::read_to_string(dir.join("spread-tolerance.toml")).unwrap();
    assert!(written.contains("snr_db = 1.0"), "{written}");
}
