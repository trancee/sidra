use sidra_sid::registry;
use sidra_sid::registry::{Filter, Params, Provenance};
use sidra_sid::{BoardKind, Model};

#[test]
fn every_registry_value_of_both_models_cites_a_source() {
    for model in [Model::Mos6581, Model::Mos8580] {
        let entries = Params::of(model).entries();

        assert!(entries.iter().any(|e| e.name == "combined.pulse_saw_tri"));
        for entry in entries {
            assert!(!entry.source.trim().is_empty(), "{model:?} {}", entry.name);
        }
    }
}

#[test]
fn the_6581_dacs_come_from_the_die_and_its_zero_level_from_the_fit() {
    let entries = Params::of(Model::Mos6581).entries();
    let provenance = |name: &str| {
        entries
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.provenance)
    };

    assert_eq!(provenance("dac.wave"), Some(Provenance::Die));
    assert_eq!(provenance("dac.env"), Some(Provenance::Die));
    assert_eq!(provenance("voice_dc"), Some(Provenance::Fitted));
}

#[test]
fn the_6581_filter_resistors_come_from_the_die_its_amp_from_the_fit_and_its_vcr_is_a_placeholder() {
    let entries = Params::of(Model::Mos6581).entries();
    let provenance = |name: &str| {
        entries
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.provenance)
    };

    assert_eq!(provenance("filter.resistors"), Some(Provenance::Die));
    assert_eq!(provenance("filter.fc_dac"), Some(Provenance::Die));
    assert_eq!(provenance("filter.cap"), Some(Provenance::Documented));
    assert_eq!(provenance("filter.amp"), Some(Provenance::Fitted));
    assert_eq!(provenance("filter.vol_amp"), Some(Provenance::Fitted));
    assert_eq!(provenance("filter.ext_in"), Some(Provenance::Fitted));
    assert_eq!(provenance("filter.vcr"), Some(Provenance::Placeholder));
}

/// While the filter stage misses its target, the filter amp centres on the fitted mixer amp,
/// the same op-amp design, under the fitted voices' DC, and keeps its pre-fit gain and swing
/// (issue 98).
#[test]
fn an_unfitted_6581_filter_amp_centres_on_the_mixer_amp_with_its_prefit_shape() {
    let Filter::Die(die) = Params::of(Model::Mos6581).filter else {
        panic!("the 6581 has a die filter");
    };
    let prefit = registry::DIE_6581_PREFIT.filter_amp.value;

    let amp = die.filter_amp.value;

    assert_eq!(amp.centre, die.amp.value.centre);
    assert_eq!(
        (amp.gain, amp.swing, amp.tail),
        (prefit.gain, prefit.swing, prefit.tail)
    );
}

#[test]
fn the_8580_filter_is_a_placeholder() {
    let entries = Params::of(Model::Mos8580).entries();

    let svf = entries.iter().find(|e| e.name == "filter.svf");

    assert_eq!(svf.map(|e| e.provenance), Some(Provenance::Placeholder));
}

#[test]
fn the_board_rc_and_6581_pull_down_are_documented_and_the_fit_targets_are_placeholders() {
    let provenance = |kind: BoardKind, name: &str| {
        registry::Board::of(kind)
            .entries()
            .into_iter()
            .find(|e| e.name == name)
            .map(|e| e.provenance)
    };

    for kind in [BoardKind::B250407, BoardKind::B250425, BoardKind::B250469] {
        assert_eq!(provenance(kind, "lowpass"), Some(Provenance::Documented));
        assert_eq!(provenance(kind, "vbe"), Some(Provenance::Placeholder));
        assert_eq!(provenance(kind, "highpass"), Some(Provenance::Placeholder));
    }
    assert_eq!(
        provenance(BoardKind::B250407, "pulldown"),
        Some(Provenance::Documented)
    );
    assert_eq!(provenance(BoardKind::B250469, "pulldown"), None);
}

#[test]
fn a_fitted_value_replaces_the_pre_fit_one_only_once_its_stage_meets_its_target() {
    use sidra_sid::registry::Param;
    let prefit = Param {
        value: 0x380_u16,
        provenance: Provenance::Documented,
        source: "a README",
    };
    let missed = Param {
        value: 0xFFF,
        provenance: Provenance::Placeholder,
        source: "fit:dac_dc (missed: 14.317 snr_db vs target 40)",
    };
    let met = Param {
        value: 0x3A0,
        provenance: Provenance::Fitted,
        source: "fit:dac_dc",
    };

    assert_eq!(missed.fitted_or(prefit), prefit);
    assert_eq!(met.fitted_or(prefit), met);
}
