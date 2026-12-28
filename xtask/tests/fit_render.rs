//! Rendering `fitted.rs` (issue 46, seam c).

use sidra_sid::registry::{Amp, Ladder, MIXER_INPUTS, Pulldown, Vcr, VoiceVolts};
use xtask::fit::Stage;
use xtask::fit::render::{Fitted, Header, Report, recorded, recorded_highpass, render, rescored};

const TARGETS: &str = include_str!("../../verification/fit-targets.toml");

fn fitted() -> Fitted {
    let mut above = [0.0; 11];
    (above[0], above[1]) = (0.1 + 0.2, 1e-300);
    let pulldown = Pulldown {
        above,
        below: [0.25; 11],
        threshold: 1.0,
        slope: -0.125,
    };
    Fitted {
        comparison_highpass: 1.25,
        env_dac: Ladder {
            r: 18.0,
            two_r: 40.0,
            terminated: false,
        },
        env_leak: 0.007,
        voice_dc: 0x380,
        output_gain: -4066.5,
        combined: [pulldown; 4],
        combined_snr: [f64::INFINITY; 4],
        vcr: Vcr {
            vt: 0.5,
            kp: 15e-6,
            n: 1.0,
            ut: 0.026,
            theta: 0.0,
        },
        filter_amp: Amp {
            centre: 6.0,
            gain: 6.0,
            swing: 5.0,
            tail: 0.0,
        },
        fc_dac: Ladder {
            r: 21.78,
            two_r: 44.0,
            terminated: false,
        },
        fc_volts: 7.5,
        voice_resistor: 200.0,
        res_feedback: 32.0,
        bp_snake: 1035.01,
        lp_snake: 1011.52,
        mode_resistor: 251.5,
        mixer: [Amp {
            centre: 6.0,
            gain: 20.0,
            swing: 4.5,
            tail: 0.0,
        }; MIXER_INPUTS],
        vol_amp: Amp {
            centre: 7.0,
            gain: 20.0,
            swing: 4.5,
            tail: 0.0,
        },
        ext_in: 5.5,
        voice_volts: VoiceVolts {
            zero: 5.0,
            range: 1.5,
        },
    }
}

fn reports(filter_met: bool) -> [Report; Stage::COUNT] {
    Stage::ALL.map(|stage| Report {
        stage,
        loss: if stage == Stage::Filter { 1.25 } else { 41.5 },
        target: if stage == Stage::Filter { 0.6 } else { 40.0 },
        met: stage != Stage::Filter || filter_met,
        shipped: if stage == Stage::Filter { 1.25 } else { 41.5 },
        shipped_met: stage != Stage::Filter || filter_met,
    })
}

fn header() -> Header {
    Header {
        harness: "ab".repeat(32),
        stimuli: "cd".repeat(32),
        rescored: false,
    }
}

/// Literals are Rust's shortest round-trip form, so the compiled value is bit-identical.
#[test]
fn literals_are_exact() {
    let text = render(&[fitted(); Stage::COUNT], &reports(true), &header());

    assert!(
        text.contains("[0.30000000000000004, 1e-300, 0.0,"),
        "{text}"
    );
    assert!(text.contains("kp: 1.5e-5,"), "{text}");
}

#[test]
fn a_pull_down_is_written_with_both_profiles_and_its_threshold_slope() {
    let text = render(&[fitted(); Stage::COUNT], &reports(true), &header());

    assert!(
        text.contains(
            "            above: [0.30000000000000004, 1e-300, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],\n            below: [0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25],\n            threshold: 1.0,\n            slope: -0.125,\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("#[rustfmt::skip]\npub const COMBINED"),
        "{text}"
    );
}

/// Each combination is held to the combined target on its own, so a stage that misses
/// overall still ships the combinations that met it.
#[test]
fn a_combination_that_meets_the_target_alone_is_fitted() {
    let fitted = Fitted {
        combined_snr: [f64::INFINITY, 18.0, 45.0, 45.0],
        ..fitted()
    };
    let mut reports = reports(true);
    reports[Stage::Combined as usize].met = false;
    let text = render(&[fitted; Stage::COUNT], &reports, &header());
    let slot = |name: &str| {
        let s = &text[text.find(&format!("    {name}: Param")).unwrap()..];
        s[..s.find("\n    },").unwrap()].to_string()
    };

    assert!(slot("saw_tri").contains("Provenance::Fitted"), "{text}");
    assert!(slot("pulse_saw").contains("Provenance::Fitted"), "{text}");
    let pulse_tri = slot("pulse_tri");
    assert!(pulse_tri.contains("Provenance::Placeholder"), "{pulse_tri}");
    assert!(
        pulse_tri.contains("\"fit:combined (missed: 18.000 snr_db vs target 40)\""),
        "{pulse_tri}"
    );
}

#[test]
fn a_missed_stage_is_written_as_placeholder() {
    let text = render(&[fitted(); Stage::COUNT], &reports(false), &header());
    let vcr = &text[text.find("pub const VCR").unwrap()..];
    let vcr = &vcr[..vcr.find(';').unwrap()];

    assert!(vcr.contains("Provenance::Placeholder"), "{vcr}");
    assert!(
        vcr.contains(
            "\"fit:filter (missed: 1.250 log_psd_db shipped, 1.250 at its stage, vs target 0.6)\""
        ),
        "{vcr}"
    );
    assert!(text.contains("source: \"fit:dac_dc\""), "{text}");
}

/// A stage met on the candidate it reported on, but missed on the parameters that ship, is
/// missed: the header and the label give both losses, and `recorded` the shipped one (issue 109).
#[test]
fn a_stage_missed_as_shipped_is_missed() {
    let mut reports = reports(true);
    let filter = &mut reports[Stage::Filter as usize];
    (filter.loss, filter.shipped, filter.shipped_met) = (0.5, 1.537, false);

    let text = render(&[fitted(); Stage::COUNT], &reports, &header());

    let vcr = &text[text.find("pub const VCR").unwrap()..];
    let vcr = &vcr[..vcr.find(';').unwrap()];
    assert!(vcr.contains("Provenance::Placeholder"), "{vcr}");
    assert!(
        vcr.contains(
            "\"fit:filter (missed: 1.537 log_psd_db shipped, 0.500 at its stage, vs target 0.6)\""
        ),
        "{vcr}"
    );
    assert!(
        text.contains(
            "//! loss filter: 1.537 log_psd_db shipped, 0.5 at its stage (target 0.6, missed)"
        ),
        "{text}"
    );
    let filter = recorded(&text).unwrap()[Stage::Filter as usize];
    assert_eq!(
        (filter.shipped, filter.loss, filter.met),
        (1.537, 0.5, false)
    );
}

#[test]
fn the_header_records_hashes_and_losses() {
    let text = render(&[fitted(); Stage::COUNT], &reports(false), &header());

    assert!(text.contains(&format!("harness: sha256 {}", "ab".repeat(32))));
    assert!(text.contains(&format!("stimuli: sha256 {}", "cd".repeat(32))));
    assert!(text.contains("libsidplayfp 2.16.1"));
    assert!(text.contains("//! comparison high-pass: 1.25 Hz"), "{text}");
    assert!(
        !text.contains("HIGHPASS"),
        "the board's corner is not fitted: {text}"
    );
    let losses = recorded(&text).unwrap();
    let filter = losses[Stage::Filter as usize];
    assert_eq!((filter.shipped, filter.met), (1.25, false));
    let dac_dc = losses[Stage::DacDc as usize];
    assert_eq!((dac_dc.shipped, dac_dc.met), (41.5, true));
    assert_eq!(recorded_highpass(&text), Ok(1.25));
}

/// Frozen fields of a fitted struct pass through untouched.
#[test]
fn frozen_fields_keep_their_values() {
    let text = render(&[fitted(); Stage::COUNT], &reports(true), &header());

    assert!(text.contains("centre: 6.0,"), "{text}");
    assert!(text.contains("ut: 0.026,"), "{text}");
}

/// The amps, EXT IN's bias and the voice levels are fitted by dac_dc and refined by
/// distortion: they come from the last of the two that met its target, so a missed refinement
/// never displaces a met fit.
#[test]
fn the_voice_levels_come_from_the_last_stage_that_met() {
    let dac_dc = fitted();
    let mut distortion = fitted();
    distortion.mixer[3].gain = 3000.0;
    distortion.voice_volts.zero = 9.0;
    distortion.vol_amp.gain = 2000.0;
    distortion.ext_in = 9.5;
    let after = [dac_dc, dac_dc, dac_dc, dac_dc, distortion];
    let mut reports = reports(true);
    let item = |text: &str, name: &str| {
        let item = &text[text.find(name).unwrap()..];
        item[..item.find("};").unwrap()].to_string()
    };

    reports[Stage::Distortion as usize].met = false;
    let missed = render(&after, &reports, &header());
    reports[Stage::Distortion as usize].met = true;
    let met = render(&after, &reports, &header());

    for name in [
        "pub const MIXER",
        "pub const VOL_AMP",
        "pub const EXT_IN",
        "pub const VOICE_VOLTS",
    ] {
        let item = item(&missed, name);
        assert!(item.contains("Provenance::Fitted"), "{item}");
        assert!(item.contains("source: \"fit:dac_dc\""), "{item}");
    }
    assert!(!item(&missed, "pub const MIXER").contains("gain: 3000.0,"));
    assert!(item(&missed, "pub const VOICE_VOLTS").contains("zero: 5.0,"));
    assert!(item(&missed, "pub const EXT_IN").contains("value: 5.5,"));
    assert!(item(&met, "pub const MIXER").contains("gain: 3000.0,"));
    assert!(item(&met, "pub const VOL_AMP").contains("gain: 2000.0,"));
    assert!(item(&met, "pub const EXT_IN").contains("value: 9.5,"));
    assert!(item(&met, "pub const VOICE_VOLTS").contains("source: \"fit:distortion\""));
}

/// The mixer's curves are written in input-count order, the empty mixer's first.
#[test]
fn the_mixer_curves_are_written_by_input_count() {
    let mut fitted = fitted();
    for (n, amp) in fitted.mixer.iter_mut().enumerate() {
        amp.centre = n as f64 + 0.5;
    }

    let text = render(&[fitted; Stage::COUNT], &reports(true), &header());

    let mixer = &text[text.find("pub const MIXER: Param<[Amp; 8]>").unwrap()..];
    let mixer = &mixer[..mixer.find("};").unwrap()];
    let centres: Vec<&str> = mixer
        .lines()
        .filter_map(|l| l.trim().strip_prefix("centre: "))
        .collect();
    assert_eq!(
        centres,
        [
            "0.5,", "1.5,", "2.5,", "3.5,", "4.5,", "5.5,", "6.5,", "7.5,"
        ]
    );
}

/// Only distortion fits the amps' tails and the mode resistor: the tails travel with the amps,
/// and the mode resistor is held to distortion's target alone.
#[test]
fn the_tails_and_the_mode_resistor_are_written_from_distortion() {
    let mut distortion = fitted();
    distortion.mixer[0].tail = 0.125;
    distortion.mode_resistor = 572.5;
    let after = [fitted(), fitted(), fitted(), fitted(), distortion];
    let mut reports = reports(true);
    let distortion = &mut reports[Stage::Distortion as usize];
    (distortion.loss, distortion.met) = (19.75, false);
    (distortion.shipped, distortion.shipped_met) = (19.75, false);

    let text = render(&after, &reports, &header());

    let mode = &text[text.find("pub const MODE_RESISTOR").unwrap()..];
    let mode = &mode[..mode.find(';').unwrap()];
    assert!(mode.contains("value: 572.5,"), "{mode}");
    assert!(
        mode.contains(
            "\"fit:distortion (missed: 19.750 snr_db shipped, 19.750 at its stage, vs target 40)\""
        ),
        "{mode}"
    );
    let met = render(
        &after,
        &reports.map(|r| Report {
            met: true,
            shipped_met: true,
            ..r
        }),
        &header(),
    );
    assert!(met.contains("    tail: 0.125,\n"), "{met}");
}

/// env_dac runs last in the chain, so its envelope DAC comes from its own stage, not from
/// distortion's candidate (issue 111).
#[test]
fn the_envelope_dac_is_written_from_env_dac() {
    let mut env_dac = fitted();
    env_dac.env_dac.two_r = 40.75;
    env_dac.env_leak = 0.0075;
    let mut after = [fitted(); Stage::COUNT];
    after[Stage::EnvDac as usize] = env_dac;

    let text = render(&after, &reports(true), &header());

    let ladder = &text[text.find("pub const ENV_DAC").unwrap()..];
    assert!(ladder.contains("two_r: 40.75,"), "{ladder}");
    let leak = &text[text.find("pub const ENV_LEAK").unwrap()..];
    let leak = &leak[..leak.find(';').unwrap()];
    assert!(leak.contains("value: 0.0075,"), "{leak}");
}

/// A file the real targets agree with: every stage met but the filter's.
fn recorded_text() -> String {
    let targets = xtask::fit::targets(TARGETS).unwrap();
    let reports = Stage::ALL.map(|stage| {
        let loss = match stage {
            Stage::EnvDac => 0.05,
            Stage::Filter => 1.25,
            _ => 41.5,
        };
        let met = targets.met(stage, loss);
        Report {
            stage,
            loss,
            target: targets.target(stage),
            met,
            shipped: loss,
            shipped_met: met,
        }
    });
    render(&[fitted(); Stage::COUNT], &reports, &header())
}

/// `fit --score --record` re-scores what ships without refitting: the losses recorded at each
/// stage stay, the shipped ones are the new score (issue 95).
#[test]
fn a_rescore_keeps_the_stage_losses_and_takes_the_new_shipped_ones() {
    let targets = xtask::fit::targets(TARGETS).unwrap();

    let reports = rescored(&recorded_text(), [0.04, 41.0, 42.0, 1.5, 40.5], &targets).unwrap();

    let filter = reports[Stage::Filter as usize];
    assert_eq!(
        (filter.loss, filter.shipped, filter.held()),
        (1.25, 1.5, false)
    );
    let dac_dc = reports[Stage::DacDc as usize];
    assert_eq!(
        (dac_dc.loss, dac_dc.shipped, dac_dc.held()),
        (41.5, 41.0, true)
    );
}

/// Which stages are met decides each value's provenance, so only a refit may change it.
#[test]
fn a_rescore_that_changes_a_stages_outcome_is_refused() {
    let targets = xtask::fit::targets(TARGETS).unwrap();

    let refused = rescored(&recorded_text(), [0.04, 39.0, 42.0, 1.5, 40.5], &targets);

    assert!(refused.unwrap_err().contains("dac_dc"));
}

#[test]
fn a_rescored_file_says_it_was_not_refitted() {
    let rescored = Header {
        rescored: true,
        ..header()
    };

    let text = render(&[fitted(); Stage::COUNT], &reports(false), &rescored);

    assert!(
        text.contains("//! re-scored by `cargo xtask fit --score --record`"),
        "{text}"
    );
    assert!(!recorded_text().contains("re-scored"));
}
