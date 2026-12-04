use sidra_sid::Model;
use sidra_sid::registry::Params;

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
