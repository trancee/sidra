//! Lists the parameter registry's provisional values, so they stay visible (spec §3.10).

use sidra_sid::Model;
use sidra_sid::registry::{Params, Provenance};

/// `<model> <name>: <source>` for every `placeholder` value of both SID models.
pub fn provisional() -> Vec<String> {
    [(Model::Mos6581, "6581"), (Model::Mos8580, "8580")]
        .into_iter()
        .flat_map(|(model, label)| {
            Params::of(model)
                .entries()
                .into_iter()
                .filter(|e| e.provenance == Provenance::Placeholder)
                .map(move |e| format!("{label} {}: {}", e.name, e.source))
        })
        .collect()
}
