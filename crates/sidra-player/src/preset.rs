//! Chip-variation presets (spec §2.2): `chip_preset[chip] = { filter, combined }`, one
//! definition shared by the API, CLI flags and the config file (C3).

/// A named per-chip preset with a default; only the default is fitted until M7.
pub trait Preset: Copy + Default + Eq + 'static {
    /// Every preset, in order from one extreme to the other.
    const ALL: &'static [Self];

    /// The preset's name in flags and config.
    fn name(self) -> &'static str;

    /// The preset named `name`, if any.
    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|p| p.name() == name)
    }

    /// Whether the preset's parameters have been fitted; only the default until M7.
    fn is_fitted(self) -> bool {
        self == Self::default()
    }
}

/// The filter's cutoff curve, from a dark to a bright chip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterPreset {
    Dark,
    #[default]
    Default,
    Bright,
}

impl Preset for FilterPreset {
    const ALL: &'static [Self] = &[Self::Dark, Self::Default, Self::Bright];

    fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Default => "default",
            Self::Bright => "bright",
        }
    }
}

/// The combined waveforms' strength, from a weak to a strong chip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CombinedPreset {
    Weak,
    #[default]
    Average,
    Strong,
}

impl Preset for CombinedPreset {
    const ALL: &'static [Self] = &[Self::Weak, Self::Average, Self::Strong];

    fn name(self) -> &'static str {
        match self {
            Self::Weak => "weak",
            Self::Average => "average",
            Self::Strong => "strong",
        }
    }
}
