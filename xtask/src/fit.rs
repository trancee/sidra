//! Fit-stage targets (spec §3.10): the loss each `xtask fit` stage must reach
//! before its parameters are tagged `fitted` rather than `placeholder`, the stimuli that
//! drive them, and the oracle captures of those stimuli.

mod capture;
mod stimuli;

pub use capture::{CACHE_DIR, Capture, HARNESS_BIN, capture, capture_all};
pub use stimuli::{Command, Group, NTSC, PAL, Stimulus, stimuli};

/// A fit stage, run in this order with each stage freezing its parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    DacDc,
    Combined,
    Filter,
    Distortion,
}

impl Stage {
    pub const ALL: [Stage; 4] = [
        Stage::DacDc,
        Stage::Combined,
        Stage::Filter,
        Stage::Distortion,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Stage::DacDc => "dac_dc",
            Stage::Combined => "combined",
            Stage::Filter => "filter",
            Stage::Distortion => "distortion",
        }
    }
}

/// The per-stage targets read from `verification/fit-targets.toml`.
#[derive(Debug)]
pub struct Targets {
    target: [f64; 4],
    higher_is_better: [bool; 4],
}

impl Targets {
    pub fn target(&self, stage: Stage) -> f64 {
        self.target[stage as usize]
    }

    /// Whether `loss` reaches the stage's target, in the direction of its metric.
    pub fn met(&self, stage: Stage, loss: f64) -> bool {
        let target = self.target(stage);
        if self.higher_is_better[stage as usize] {
            loss >= target
        } else {
            loss <= target
        }
    }
}

pub fn targets(text: &str) -> Result<Targets, String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("{e}"))?;
    let stages = doc.get("stage").and_then(|s| s.as_table());
    if let Some(unknown) = stages
        .into_iter()
        .flat_map(|s| s.keys())
        .find(|k| !Stage::ALL.iter().any(|s| s.key() == k.as_str()))
    {
        return Err(format!("fit targets: unknown stage `{unknown}`"));
    }
    let mut target = [0.0; 4];
    let mut higher_is_better = [false; 4];
    for stage in Stage::ALL {
        let entry = stages
            .and_then(|s| s.get(stage.key()))
            .and_then(|e| e.as_table());
        if !entry
            .and_then(|e| e.get("derivation"))
            .and_then(|d| d.as_str())
            .is_some_and(|d| !d.trim().is_empty())
        {
            return Err(format!(
                "fit targets: stage `{}` needs a `derivation`",
                stage.key()
            ));
        }
        target[stage as usize] = entry
            .and_then(|e| e.get("target"))
            .and_then(|t| t.as_float())
            .filter(|t| t.is_finite())
            .ok_or_else(|| {
                format!(
                    "fit targets: stage `{}` needs a finite numeric `target`",
                    stage.key()
                )
            })?;
        higher_is_better[stage as usize] =
            match entry.and_then(|e| e.get("metric")).and_then(|m| m.as_str()) {
                Some("snr_db") => true,
                Some("log_psd_db") => false,
                other => {
                    return Err(format!(
                        "fit targets: stage `{}` has unknown metric {other:?}",
                        stage.key()
                    ));
                }
            };
    }
    Ok(Targets {
        target,
        higher_is_better,
    })
}
