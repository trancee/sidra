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
pub use stimuli::{Command, Group, LOW_FC, NTSC, PAL, SETTLE_MS, Segment, Stimulus, stimuli};

/// What `cargo xtask fit` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// `fit`: fits the chain, writes `fitted.rs`, then scores it as shipped (issue 109).
    Fit,
    /// `fit --check`: re-fits in memory and compares each stage's loss with the recorded one.
    Check,
    /// `fit --score`: scores the compiled parameters and prints each stage's shipped loss.
    Score,
    /// `fit --score --check`: as `Score`, then compares with the recorded shipped losses.
    ScoreCheck,
    /// `fit --score --record`: writes `fitted.rs` again with the compiled parameters' shipped
    /// losses and the current stimuli, without refitting (issue 95).
    ScoreRecord,
}

/// The shipped-loss line `fit --score` prints for the parent fit to read.
const SHIPPED: &str = "fit --score: shipped";
const HIGH_RES: &str = "fit --score: high-resonance low-pass";

/// `cargo xtask fit`: captures the 6581 stimuli at PAL and NTSC, fits the stages in chain order
/// (`stage::fit_chain`) and writes `fitted.rs` from each stage's last run; then it scores the
/// parameters that file compiles to (`fit --score`, a fresh build) and writes it again with
/// those shipped losses, a stage met only if it met both at its stage and as shipped. If that
/// moves which stage the voice levels come from, it scores once more. With `--check`, it
/// re-fits in memory and passes if every stage's loss is within 0.1 of the one recorded at its
/// stage and no stage changed between met and missed, then checks the shipped losses as
/// `--score --check` does; it writes nothing. A cancelled fit writes nothing either.
pub fn run(root: &std::path::Path, mode: Mode, cancel: &AtomicBool) -> Result<(), String> {
    let targets = load_targets(root)?;
    let (references, header) = references(root)?;
    let path = root.join(render::FITTED_RS);
    if mode == Mode::ScoreRecord {
        return record(&path, &references, header, &targets, cancel);
    }
    if matches!(mode, Mode::Score | Mode::ScoreCheck) {
        return score(
            &read(&path)?,
            &references,
            &targets,
            mode == Mode::ScoreCheck,
            cancel,
        );
    }
    let mut candidate = stage::Candidate::initial(Model::Mos6581);
    let (mut reports, mut after) = ([None; Stage::COUNT], [None; Stage::COUNT]);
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
        // Provisional until the written file is scored.
        reports[k] = Some(render::Report {
            stage: s,
            loss,
            target: targets.target(s),
            met,
            shipped: loss,
            shipped_met: met,
        });
    })
    .map_err(|stage::Cancelled| "fit: cancelled; nothing written".to_string())?;
    let mut reports = reports.map(|r| r.expect("the chain runs every stage"));
    let after = after.map(|a| a.expect("the chain runs every stage"));
    if mode == Mode::Check {
        let text = read(&path)?;
        for (r, recorded) in reports.iter().zip(render::recorded(&text)?) {
            let met = targets.met(r.stage, recorded.loss);
            if (r.loss - recorded.loss).abs() > 0.1 || r.met != met {
                return Err(format!(
                    "fit --check: {} gave {:.3} ({}) but fitted.rs records {:.3} ({}) at its stage",
                    r.stage.key(),
                    r.loss,
                    if r.met { "met" } else { "missed" },
                    recorded.loss,
                    if met { "met" } else { "missed" }
                ));
            }
        }
        return score(&text, &references, &targets, true, cancel);
    }
    println!(
        "fit: comparison high-pass {:.3} Hz",
        candidate.comparison_highpass
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let write = |reports: &[render::Report; Stage::COUNT]| {
        std::fs::write(&path, render::render(&after, reports, &header))
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let previous = std::fs::read_to_string(&path).ok();
    write(&reports)?;
    for _ in 0..2 {
        let levels = render::levels(&reports);
        let (shipped, high_res) = score_shipped(root)?;
        for (r, loss) in reports.iter_mut().zip(shipped) {
            (r.shipped, r.shipped_met) = (loss, targets.met(r.stage, loss));
        }
        write(&reports)?;
        if render::levels(&reports) == levels {
            return targets.guard_high_res(high_res).or_else(|e| {
                if let Some(text) = &previous {
                    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
                }
                Err(format!("{e}; {} restored", path.display()))
            });
        }
        println!(
            "fit: the voice levels now come from {}; scoring again",
            render::levels(&reports).key()
        );
    }
    Err(format!(
        "fit: the voice levels' stage did not settle; {} holds the last render",
        path.display()
    ))
}

/// The 6581 references at PAL and NTSC, and what they were captured with.
fn references(root: &std::path::Path) -> Result<(Vec<stage::Reference>, render::Header), String> {
    use sha2::{Digest, Sha256};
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
                env3: captured.env3,
                stimulus,
            });
        }
    }
    let header = render::Header {
        harness: hex(&Sha256::digest(
            std::fs::read(&harness).map_err(|e| e.to_string())?,
        )),
        stimuli: hex(&texts.finalize()),
        rescored: false,
    };
    Ok((references, header))
}

/// Scores the compiled 6581 parameters, at the comparison high-pass `text` records, and prints
/// each stage's shipped loss; with `check`, fails unless each is within 1e-6 of the one `text`
/// records and a stage recorded met is met as shipped.
fn score(
    text: &str,
    references: &[stage::Reference],
    targets: &Targets,
    check: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut candidate = stage::Candidate::initial(Model::Mos6581);
    candidate.params = *sidra_sid::registry::Params::of(Model::Mos6581);
    candidate.comparison_highpass = render::recorded_highpass(text)?;
    let shipped = stage::shipped_losses(&candidate, references, cancel)
        .map_err(|stage::Cancelled| "fit --score: cancelled".to_string())?;
    for (stage, loss) in Stage::ALL.iter().zip(shipped) {
        println!(
            "fit --score {}: {loss:.3} {} (target {}, {})",
            stage.key(),
            render::metric(*stage),
            targets.target(*stage),
            if targets.met(*stage, loss) {
                "met"
            } else {
                "missed"
            }
        );
    }
    let exact: Vec<_> = shipped.iter().map(|l| format!("{l:?}")).collect();
    println!("{SHIPPED} {}", exact.join(" "));
    let high_res = stage::high_resonance_loss(&candidate, references, cancel)
        .map_err(|stage::Cancelled| "fit --score: cancelled".to_string())?;
    println!("{HIGH_RES} {high_res:?}");
    if check {
        targets.guard_high_res(high_res)?;
    }
    if check {
        for ((stage, loss), recorded) in Stage::ALL.iter().zip(shipped).zip(render::recorded(text)?)
        {
            if (loss - recorded.shipped).abs() > 1e-6
                || (recorded.met && !targets.met(*stage, loss))
            {
                return Err(format!(
                    "fit --score --check: {} scores {loss:?} as shipped but fitted.rs records {:?} ({})",
                    stage.key(),
                    recorded.shipped,
                    if recorded.met { "met" } else { "missed" }
                ));
            }
        }
    }
    Ok(())
}

/// Writes `fitted.rs` at `path` again from the compiled 6581 parameters: each stage's loss as
/// recorded, its shipped loss as these parameters score, and `header`'s captures. Refused when
/// a stage would change between met and missed, or the guard fails; then nothing is written.
fn record(
    path: &std::path::Path,
    references: &[stage::Reference],
    header: render::Header,
    targets: &Targets,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let cancelled = |stage::Cancelled| "fit --score --record: cancelled".to_string();
    let text = read(path)?;
    let mut candidate = stage::Candidate::initial(Model::Mos6581);
    candidate.params = *sidra_sid::registry::Params::of(Model::Mos6581);
    candidate.comparison_highpass = render::recorded_highpass(&text)?;
    let shipped = stage::shipped_losses(&candidate, references, cancel).map_err(cancelled)?;
    let high_res = stage::high_resonance_loss(&candidate, references, cancel).map_err(cancelled)?;
    println!("{HIGH_RES} {high_res:?}");
    targets.guard_high_res(high_res)?;
    let reports = render::rescored(&text, shipped, targets)?;
    let combined_snr = stage::combined_snr(&candidate, references, cancel).map_err(cancelled)?;
    let after = [committed(candidate.comparison_highpass, combined_snr); Stage::COUNT];
    for r in &reports {
        println!(
            "fit --score --record {}: {:.3} {} shipped, {:.3} at its stage",
            r.stage.key(),
            r.shipped,
            render::metric(r.stage),
            r.loss
        );
    }
    let header = render::Header {
        rescored: true,
        ..header
    };
    std::fs::write(path, render::render(&after, &reports, &header))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The values `fitted.rs` holds, as compiled: the registry ships some of them adjusted or
/// replaced, so they are read from the file's constants, not from the shipped parameters.
fn committed(comparison_highpass: f64, combined_snr: [f64; 4]) -> render::Fitted {
    use sidra_sid::params::fitted as f;
    render::Fitted {
        comparison_highpass,
        env_dac: f::ENV_DAC.value,
        env_leak: f::ENV_LEAK.value,
        voice_dc: f::VOICE_DC.value,
        output_gain: f::OUTPUT_GAIN.value,
        combined: [
            f::COMBINED.saw_tri.value,
            f::COMBINED.pulse_tri.value,
            f::COMBINED.pulse_saw.value,
            f::COMBINED.pulse_saw_tri.value,
        ],
        combined_snr,
        vcr: f::VCR.value,
        filter_amp: f::FILTER_AMP.value,
        fc_dac: f::FC_DAC.value,
        fc_volts: f::FC_VOLTS.value,
        voice_resistor: f::VOICE_RESISTOR.value,
        res_feedback: f::RES_FEEDBACK.value,
        bp_snake: f::BP_SNAKE.value,
        lp_snake: f::LP_SNAKE.value,
        mode_resistor: f::MODE_RESISTOR.value,
        mixer: f::MIXER.value,
        vol_amp: f::VOL_AMP.value,
        ext_in: f::EXT_IN.value,
        voice_volts: f::VOICE_VOLTS.value,
    }
}

/// Runs `fit --score` in a fresh build, so it scores the `fitted.rs` just written, and returns
/// its shipped losses and its high-resonance low-pass loss.
fn score_shipped(root: &std::path::Path) -> Result<([f64; Stage::COUNT], f64), String> {
    let output = std::process::Command::new(env!("CARGO"))
        .args([
            "run",
            "--quiet",
            "--release",
            "--package",
            "xtask",
            "--",
            "fit",
            "--score",
        ])
        .current_dir(root)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| format!("fit --score: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    print!("{stdout}");
    if !output.status.success() {
        return Err(format!("fit --score: {}", output.status));
    }
    let losses: Vec<f64> = stdout
        .lines()
        .find_map(|l| l.strip_prefix(SHIPPED))
        .map(|l| {
            l.split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    let losses = losses
        .try_into()
        .map_err(|_| format!("fit --score: no `{SHIPPED}` line"))?;
    let high_res = stdout
        .lines()
        .find_map(|l| l.strip_prefix(HIGH_RES))
        .and_then(|l| l.trim().parse().ok())
        .ok_or_else(|| format!("fit --score: no `{HIGH_RES}` line"))?;
    Ok((losses, high_res))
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
    EnvDac,
    DacDc,
    Combined,
    Filter,
    Distortion,
}

impl Stage {
    pub const COUNT: usize = 5;
    pub const ALL: [Stage; Self::COUNT] = [
        Stage::EnvDac,
        Stage::DacDc,
        Stage::Combined,
        Stage::Filter,
        Stage::Distortion,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Stage::EnvDac => "env_dac",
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
    target: [f64; Stage::COUNT],
    higher_is_better: [bool; Stage::COUNT],
    high_res_max: f64,
}

impl Targets {
    pub fn target(&self, stage: Stage) -> f64 {
        self.target[stage as usize]
    }

    /// Fails when the shipped low-pass error at resonance 12–15 exceeds the guard's maximum
    /// (issue 108): the music filters there, and an unguarded fit trades it away (issue 110).
    pub fn guard_high_res(&self, loss: f64) -> Result<(), String> {
        if loss <= self.high_res_max {
            Ok(())
        } else {
            Err(format!(
                "fit: the shipped high-resonance low-pass loss {loss} log_psd_db exceeds the guard's filter_high_res_max {}",
                self.high_res_max
            ))
        }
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
    let mut target = [0.0; Stage::COUNT];
    let mut higher_is_better = [false; Stage::COUNT];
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
                Some("log_psd_db" | "level_db") => false,
                other => {
                    return Err(format!(
                        "fit targets: stage `{}` has unknown metric {other:?}",
                        stage.key()
                    ));
                }
            };
    }
    let guard = doc.get("guard").and_then(|g| g.as_table());
    if !guard
        .and_then(|g| g.get("derivation"))
        .and_then(|d| d.as_str())
        .is_some_and(|d| !d.trim().is_empty())
    {
        return Err("fit targets: `guard` needs a `derivation`".to_string());
    }
    let high_res_max = guard
        .and_then(|g| g.get("filter_high_res_max"))
        .and_then(|t| t.as_float())
        .filter(|t| t.is_finite())
        .ok_or("fit targets: `guard` needs a finite numeric `filter_high_res_max`")?;
    Ok(Targets {
        target,
        higher_is_better,
        high_res_max,
    })
}
