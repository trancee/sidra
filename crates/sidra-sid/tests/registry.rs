use sidra_sid::Model;
use sidra_sid::registry::{Params, Provenance};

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
