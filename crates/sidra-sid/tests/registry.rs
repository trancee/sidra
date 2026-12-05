use sidra_sid::registry;
use sidra_sid::registry::{Params, Provenance};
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
fn the_6581_dacs_come_from_the_die_and_its_zero_level_from_documentation() {
    let entries = Params::of(Model::Mos6581).entries();
    let provenance = |name: &str| {
        entries
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.provenance)
    };

    assert_eq!(provenance("dac.wave"), Some(Provenance::Die));
    assert_eq!(provenance("dac.env"), Some(Provenance::Die));
    assert_eq!(provenance("voice_dc"), Some(Provenance::Documented));
}

#[test]
fn the_6581_filter_resistors_come_from_the_die_and_its_fit_targets_are_placeholders() {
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
    assert_eq!(provenance("filter.amp"), Some(Provenance::Placeholder));
    assert_eq!(provenance("filter.vcr"), Some(Provenance::Placeholder));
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
