use xtask::fit::{self, Stage};

fn stage(name: &str, metric: &str, target: &str) -> String {
    format!("[stage.{name}]\nmetric = \"{metric}\"\ntarget = {target}\nderivation = \"why\"\n")
}

const GUARD: &str = "[guard]\nfilter_high_res_max = 1.5\nderivation = \"why\"\n";

fn valid() -> String {
    [
        stage("env_dac", "level_db", "0.1"),
        stage("dac_dc", "snr_db", "40.0"),
        stage("combined", "snr_db", "41.0"),
        stage("filter", "log_psd_db", "0.6"),
        stage("distortion", "snr_db", "40.0"),
        GUARD.to_string(),
    ]
    .concat()
}

#[test]
fn a_file_with_all_five_stages_loads() {
    let targets = fit::targets(&valid()).unwrap();

    assert_eq!(targets.target(Stage::Filter), 0.6);
    assert_eq!(targets.target(Stage::Combined), 41.0);
}

#[test]
fn a_missing_stage_is_rejected_by_name() {
    let text = valid().replace(&stage("filter", "log_psd_db", "0.6"), "");

    let err = fit::targets(&text).unwrap_err();

    assert!(err.contains("filter"), "{err}");
}

#[test]
fn an_unknown_stage_is_rejected_by_name() {
    let text = valid() + &stage("filtre", "log_psd_db", "0.6");

    let err = fit::targets(&text).unwrap_err();

    assert!(err.contains("filtre"), "{err}");
}

#[test]
fn a_stage_without_a_derivation_is_rejected() {
    let text = valid().replace(
        &stage("combined", "snr_db", "41.0"),
        "[stage.combined]\nmetric = \"snr_db\"\ntarget = 41.0\n",
    );

    let err = fit::targets(&text).unwrap_err();

    assert!(
        err.contains("combined") && err.contains("derivation"),
        "{err}"
    );
}

#[test]
fn a_non_finite_target_is_rejected() {
    let text = valid().replace("target = 0.6", "target = nan");

    let err = fit::targets(&text).unwrap_err();

    assert!(err.contains("filter"), "{err}");
}

#[test]
fn an_snr_stage_is_met_at_or_above_its_target() {
    let targets = fit::targets(&valid()).unwrap();

    assert!(targets.met(Stage::DacDc, 40.0));
    assert!(!targets.met(Stage::DacDc, 39.9));
}

#[test]
fn an_error_stage_is_met_at_or_below_its_target() {
    let targets = fit::targets(&valid()).unwrap();

    assert!(targets.met(Stage::Filter, 0.6));
    assert!(!targets.met(Stage::Filter, 0.61));
}

/// Issue 111: the envelope DAC's level error, in dB.
#[test]
fn an_envelope_level_stage_is_met_at_or_below_its_target() {
    let targets = fit::targets(&valid()).unwrap();

    assert!(targets.met(Stage::EnvDac, 0.1));
    assert!(!targets.met(Stage::EnvDac, 0.11));
}

#[test]
fn an_unknown_metric_is_rejected() {
    let text = valid().replace("\"log_psd_db\"", "\"psd\"");

    let err = fit::targets(&text).unwrap_err();

    assert!(err.contains("filter") && err.contains("psd"), "{err}");
}

#[test]
fn the_committed_targets_load() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../verification/fit-targets.toml");
    let text = std::fs::read_to_string(&path).unwrap();

    fit::targets(&text).unwrap();
}

/// The shipped low-pass error at resonance 12–15 may not exceed the recorded maximum
/// (issue 108).
#[test]
fn a_high_resonance_loss_above_its_maximum_fails_the_guard() {
    let targets = fit::targets(&valid()).unwrap();

    let err = targets.guard_high_res(1.6).unwrap_err();

    assert!(err.contains("1.6") && err.contains("1.5"), "{err}");
    assert_eq!(targets.guard_high_res(1.5), Ok(()));
}
