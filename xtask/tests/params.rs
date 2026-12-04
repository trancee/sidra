use xtask::params;

#[test]
fn provisional_lists_the_placeholders_of_both_models_with_their_sources() {
    let lines = params::provisional();

    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("6581 noise_settle: no published 6581 figure")),
        "{lines:#?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("8580 combined.saw_tri: ")),
        "{lines:#?}"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("8580 noise_settle")),
        "documented: {lines:#?}"
    );
    assert!(
        !lines.iter().any(|l| l.contains("attack_step_delay")),
        "fitted: {lines:#?}"
    );
}
