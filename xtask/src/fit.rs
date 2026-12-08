//! Fit-stage targets (spec §3.10): the loss each `xtask fit` stage must reach
//! before its parameters are tagged `fitted` rather than `placeholder`, the stimuli that
//! drive them, and the oracle captures of those stimuli.

use std::sync::atomic::AtomicBool;

use sidra_sid::Model;

mod capture;
pub mod loss;
pub mod render;
mod simulate;
pub mod stage;
mod stimuli;

pub use capture::{CACHE_DIR, Capture, HARNESS_BIN, capture, capture_all, harness};
pub use simulate::{Run, simulate};
pub use stimuli::{Command, Group, NTSC, PAL, SETTLE_MS, Segment, Stimulus, stimuli};

/// `cargo xtask fit [--check]`: captures the 6581 stimuli at PAL and NTSC, fits the stages in
/// chain order (`stage::fit_chain`), and writes `fitted.rs` from each stage's last run. With
/// `check`, it re-fits in memory and passes if every loss is within 0.1 of the recorded one and
/// no stage changed between met and missed; it writes nothing. A cancelled fit writes nothing either.
pub fn run(root: &std::path::Path, check: bool, cancel: &AtomicBool) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let targets = load_targets(root)?;
    let harness = harness(root)?;
    let cache = root.join(CACHE_DIR);
    let (mut references, mut texts) = (Vec::new(), Sha256::new());
    for clock in [PAL, NTSC] {
        for stimulus in stimuli(Model::Mos6581, clock) {
            texts.update(stimulus.text());
            let captured = capture(&harness, &stimulus, &cache)?;
            references.push(stage::Reference {
                output: captured.output.iter().map(|&v| f64::from(v)).collect(),
                osc3: captured.osc3,
                stimulus,
            });
        }
    }
    let mut candidate = stage::Candidate::initial(Model::Mos6581);
    let (mut reports, mut after) = ([None; 4], [None; 4]);
    let mut started = std::time::Instant::now();
    stage::fit_chain(&mut candidate, &references, cancel, |s, loss, c| {
        let met = targets.met(s, loss);
        println!(
            "fit {}: {loss:.3} {} (target {}, {}) in {:.0?}",
            s.key(),
            render::metric(s),
            targets.target(s),
            if met { "met" } else { "missed" },
            started.elapsed()
        );
        started = std::time::Instant::now();
        let k = Stage::ALL.iter().position(|&t| t == s).expect("a stage");
        after[k] = Some(stage::fitted(c));
        reports[k] = Some(render::Report {
            stage: s,
            loss,
            target: targets.target(s),
            met,
        });
    })
    .map_err(|stage::Cancelled| "fit: cancelled; nothing written".to_string())?;
    let reports = reports.map(|r| r.expect("the chain runs every stage"));
    let after = after.map(|a| a.expect("the chain runs every stage"));
    let header = render::Header {
        harness: hex(&Sha256::digest(
            std::fs::read(&harness).map_err(|e| e.to_string())?,
        )),
        stimuli: hex(&texts.finalize()),
    };
    let path = root.join(render::FITTED_RS);
    if check {
        let recorded = render::recorded(&read(&path)?)?;
        for (r, (loss, met)) in reports.iter().zip(recorded) {
            if (r.loss - loss).abs() > 0.1 || r.met != met {
                return Err(format!(
                    "fit --check: {} gave {:.3} ({}) but fitted.rs records {loss:.3} ({})",
                    r.stage.key(),
                    r.loss,
                    if r.met { "met" } else { "missed" },
                    if met { "met" } else { "missed" }
                ));
            }
        }
        return Ok(());
    }
    println!(
        "fit: comparison high-pass {:.3} Hz",
        candidate.comparison_highpass
    );
    let text = render::render(&after, &reports, &header);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The workspace's `verification/fit-targets.toml`.
pub fn load_targets(root: &std::path::Path) -> Result<Targets, String> {
    let path = root.join("verification/fit-targets.toml");
    targets(&read(&path)?).map_err(|e| format!("{}: {e}", path.display()))
}

fn read(path: &std::path::Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A fit stage, in `fitted.rs` order; `stage::fit_chain` runs dac_dc again after the filter.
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
