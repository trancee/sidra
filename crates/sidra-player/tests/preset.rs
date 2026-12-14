//! Chip-variation presets (spec §2.2): the names shared by flags and the config, and which
//! presets are fitted.

use sidra_player::{CombinedPreset, FilterPreset, Preset};

#[test]
fn presets_are_named_from_one_extreme_to_the_other_and_found_by_name() {
    let names = |all: &[&'static str]| all.to_vec();
    let filter: Vec<_> = FilterPreset::ALL.iter().map(|p| p.name()).collect();
    let combined: Vec<_> = CombinedPreset::ALL.iter().map(|p| p.name()).collect();

    assert_eq!(filter, names(&["dark", "default", "bright"]));
    assert_eq!(combined, names(&["weak", "average", "strong"]));
    assert_eq!(
        FilterPreset::from_name("bright"),
        Some(FilterPreset::Bright)
    );
    assert_eq!(
        CombinedPreset::from_name("weak"),
        Some(CombinedPreset::Weak)
    );
    assert_eq!(FilterPreset::from_name("Dark"), None);
    assert_eq!(CombinedPreset::from_name(""), None);
}

#[test]
fn only_the_default_presets_are_fitted_until_m7() {
    let fitted = |all: &[bool]| all.to_vec();

    assert_eq!(FilterPreset::default(), FilterPreset::Default);
    assert_eq!(CombinedPreset::default(), CombinedPreset::Average);
    assert_eq!(
        FilterPreset::ALL
            .iter()
            .map(|p| p.is_fitted())
            .collect::<Vec<_>>(),
        fitted(&[false, true, false])
    );
    assert_eq!(
        CombinedPreset::ALL
            .iter()
            .map(|p| p.is_fitted())
            .collect::<Vec<_>>(),
        fitted(&[false, true, false])
    );
}
