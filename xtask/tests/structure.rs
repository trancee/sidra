use std::path::{Path, PathBuf};
use xtask::structure;

/// A throwaway workspace holding the given `crates/`-relative source files.
fn fixture(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sidra-structure-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (path, source) in files {
        let path = dir.join("crates").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    dir
}

#[test]
fn the_workspace_passes() {
    structure::check_structure(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))).unwrap();
}

#[test]
fn a_trait_object_in_a_core_crate_is_rejected() {
    let dir = fixture(
        "dyn",
        &[("sidra-machine/src/bus.rs", "fn f(_: &dyn Fn()) {}\n")],
    );

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(err.contains("bus.rs") && err.contains("dyn"), "{err}");
}

#[test]
fn a_math_call_in_the_per_cycle_filter_step_is_rejected() {
    let dir = fixture(
        "math",
        &[(
            "sidra-sid/src/filter.rs",
            "fn step() { crate::math::tanh(1.0); }\n",
        )],
    );

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(err.contains("filter.rs") && err.contains("math::"), "{err}");
}

#[test]
fn the_filter_tables_may_use_the_math_module() {
    let dir = fixture(
        "tables",
        &[
            ("sidra-sid/src/filter.rs", "mod tables;\n"),
            (
                "sidra-sid/src/filter/tables.rs",
                "fn amp() { math::tanh(1.0); }\n",
            ),
        ],
    );

    structure::check_structure(&dir).unwrap();
}

/// A throwaway repository holding the given root-relative files.
fn repo(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sidra-structure-repo-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (path, source) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    dir
}

const HARNESS: &str = "scripts/fit-oracle/fit-oracle.cpp";

#[test]
fn the_fit_harness_may_include_the_public_sid_headers_and_the_standard_library() {
    let dir = repo(
        "harness-ok",
        &[(
            HARNESS,
            "#include \"SID.h\"\n#include \"siddefs-fp.h\"\n#include <cstdio>\n#include <vector>\n",
        )],
    );

    structure::check_structure(&dir).unwrap();
}

#[test]
fn the_fit_harness_including_a_resid_fp_internal_header_is_rejected() {
    let dir = repo(
        "harness-internal",
        &[(HARNESS, "#include \"SID.h\"\n#include \"Filter6581.h\"\n")],
    );

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(
        err.contains("fit-oracle.cpp") && err.contains("Filter6581.h"),
        "{err}"
    );
}

#[test]
fn a_sidra_crate_referencing_the_oracle_is_rejected() {
    let dir = repo(
        "crate-links",
        &[(
            "crates/sidra-player/build.rs",
            "fn main() { println!(\"cargo:rustc-link-lib=residfp\"); }\n",
        )],
    );

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(err.contains("build.rs") && err.contains("residfp"), "{err}");
}

const FITTED: &str = "crates/sidra-sid/src/params/fitted.rs";

fn generated() -> String {
    use sidra_sid::registry::{Amp, Ladder, Pulldown, Vcr, VoiceVolts};
    use xtask::fit::Stage;
    use xtask::fit::render::{Fitted, Header, Report, render};
    let pulldown = Pulldown {
        above: [0.0; 11],
        below: [0.0; 11],
        threshold: 1.0,
        slope: 0.0,
    };
    let fitted = Fitted {
        comparison_highpass: 1.25,
        env_dac: Ladder {
            r: 18.0,
            two_r: 40.0,
            terminated: false,
        },
        env_leak: 0.007,
        voice_dc: 0x380,
        output_gain: 4000.0,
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
            gain: 20.0,
            swing: 4.5,
            tail: 0.0,
        },
        fc_dac: Ladder {
            r: 21.78,
            two_r: 40.915,
            terminated: false,
        },
        fc_volts: 12.0,
        voice_resistor: 328.79,
        res_feedback: 38.667,
        bp_snake: 1035.01,
        lp_snake: 1011.52,
        mode_resistor: 251.54,
        mixer: [Amp {
            centre: 6.0,
            gain: 20.0,
            swing: 4.5,
            tail: 0.0,
        }; 8],
        vol_amp: Amp {
            centre: 6.0,
            gain: 20.0,
            swing: 4.5,
            tail: 0.0,
        },
        ext_in: 6.0,
        voice_volts: VoiceVolts {
            zero: 5.0,
            range: 1.5,
        },
    };
    let reports = Stage::ALL.map(|stage| Report {
        stage,
        loss: 41.0,
        target: 40.0,
        met: true,
        shipped: 41.0,
        shipped_met: true,
    });
    let header = Header {
        harness: "0".repeat(64),
        stimuli: "1".repeat(64),
        rescored: false,
    };
    render(&[fitted; Stage::COUNT], &reports, &header)
}

#[test]
fn a_generated_fitted_rs_passes() {
    let dir = repo("fitted-ok", &[(FITTED, &generated())]);

    assert_eq!(structure::check_structure(&dir), Ok(()));
}

#[test]
fn a_hand_edited_fitted_rs_is_rejected() {
    let edited = generated().replace("gain: 20.0", "gain: 21.0");
    let dir = repo("fitted-edited", &[(FITTED, &edited)]);

    let err = structure::check_structure(&dir).unwrap_err();

    assert!(err.contains("E6"), "{err}");
}
