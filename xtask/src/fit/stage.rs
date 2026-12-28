//! The fit stages (issue 46): each tunes its free parameters until sidra's response to the
//! stage's stimuli matches the references, then freezes them for the stages after it.

use std::sync::atomic::{AtomicBool, Ordering};

use argmin::core::{CostFunction, Error, Executor};
use argmin::solver::neldermead::NelderMead;
use sidra_sid::registry::{self, Amp, DieFilter, Filter, MIXER_REFERENCE, Params, Pulldown};
use sidra_sid::{BoardKind, Model};

use super::Segment;
use super::loss::{Block, COARSE, FINE, Release, env_level_db, log_psd_db, raw_snr_db, snr_db};
use super::{Group, LOW_FC, Run, Stage, Stimulus, simulate};

/// One stimulus and the oracle's response to it.
#[derive(Clone, Debug)]
pub struct Reference {
    pub stimulus: Stimulus,
    /// The oracle's 16-bit output, one sample per φ2 cycle.
    pub output: Vec<f64>,
    pub osc3: Vec<u8>,
    pub env3: Vec<u8>,
}

/// Everything a fit can change: the chip's parameters, its board's, the oracle's output
/// level per board volt, and the corner of the high-pass the comparison applies in place of
/// the board's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub params: Params,
    pub board: registry::Board,
    pub output_gain: f64,
    /// The oracle's external DC-blocking corner, in Hz: a nuisance parameter that only the
    /// comparison uses; the board keeps its documented high-pass.
    pub comparison_highpass: f64,
    /// Each combination's OSC3 SNR in dB after the combined stage (saw+tri, pulse+tri,
    /// pulse+saw, pulse+saw+tri).
    pub combined_snr: [f64; 4],
}

impl Candidate {
    /// The registry's values with a unit output gain; for the 6581, every fitted value is
    /// reset to its documented or placeholder pre-fit value, so a fit, and `--check`, starts
    /// from the same point whatever `fitted.rs` holds.
    pub fn initial(model: Model) -> Self {
        let board = *registry::Board::of(BoardKind::for_model(model));
        let mut c = Self {
            params: *Params::of(model),
            board,
            output_gain: 1.0,
            comparison_highpass: board.highpass.value,
            combined_snr: [f64::NAN; 4],
        };
        if model == Model::Mos6581 {
            c.params.dac.env = registry::ENV_DAC_6581_DIE;
            c.params.dac.env_leak = registry::ENV_LEAK_6581_PREFIT;
            c.params.voice_dc.value = 0x380;
            for k in 0..4 {
                *combination(&mut c, k) = AND;
            }
            *die(&mut c) = registry::DIE_6581_PREFIT;
            // Silent voices start above the amp's 6 V centre: the oracle's volume steps move
            // its DC the way a rising voice moves its output (issue 87).
            let volts = &mut c.params.voice_volts.value;
            (volts.zero, volts.range) = (7.0, 1.5);
        }
        c
    }
}

/// The values `fitted.rs` records from a fitted 6581 candidate.
pub fn fitted(c: &Candidate) -> super::render::Fitted {
    let mut c = centred(c);
    let combined = c.params.combined;
    let die = *die(&mut c);
    super::render::Fitted {
        comparison_highpass: c.comparison_highpass,
        env_dac: c.params.dac.env.value,
        env_leak: c.params.dac.env_leak.value,
        voice_dc: c.params.voice_dc.value,
        output_gain: c.output_gain,
        combined: [
            combined.saw_tri.value,
            combined.pulse_tri.value,
            combined.pulse_saw.value,
            combined.pulse_saw_tri.value,
        ],
        combined_snr: c.combined_snr,
        vcr: die.vcr.value,
        filter_amp: die.filter_amp.value,
        fc_dac: die.fc_dac.value,
        fc_volts: die.fc_volts.value,
        voice_resistor: die.voice_resistor.value,
        res_feedback: die.res_feedback.value,
        bp_snake: die.resistors.value.bp_snake,
        lp_snake: die.resistors.value.lp_snake,
        mode_resistor: die.resistors.value.mode,
        mixer: die.mixer.value,
        vol_amp: die.vol_amp.value,
        ext_in: die.ext_in.value,
        voice_volts: c.params.voice_volts.value,
    }
}

/// The fit was interrupted; nothing it found may be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

/// Nelder–Mead iterations per optimisation.
const MAX_ITERS: u64 = 200;
/// Nelder–Mead runs, each restarted from the last's best while that still improves.
const RESTARTS: usize = 4;
/// Alternations of the dac_dc stage's two parameters.
const ROUNDS: usize = 4;

/// Where the filter stage's search starts: VCR vt, kp and n, the filter amp's gain and swing,
/// the cutoff DAC's drive (V) and 2R leg (kΩ), the voice input and resonance feedback
/// resistors (kΩ), the voices' range (V), the VCR's mobility degradation (1/V) and the BP and
/// LP integrators' snakes (kΩ, small-signal at the filter amp's centre). From the die and
/// documented values the search stalls far from the optimum (0.895 log_psd_db); this is the optimum of issue 95's prototype refit
/// (0.633), at the values the other stages then fitted.
const FILTER_SEED: [f64; 13] = [
    0.5935, 6.94e-5, 0.7634, 6.289, 4.559, 7.515, 46.82, 216.0, 31.71, 2.460, 0.0885, 1168.0, 817.6,
];

/// The 6581's supply, in volts.
const VDD: f64 = 12.0;
/// Samples at the start of each filter segment left out while the filter settles.
const TRANSIENT: usize = 1024;

/// Fits `stage`'s parameters in `candidate` to the references in its groups and returns the
/// stage's loss in its metric.
pub fn fit_stage(
    stage: Stage,
    candidate: &mut Candidate,
    references: &[Reference],
    cancel: &AtomicBool,
) -> Result<f64, Cancelled> {
    let references = of_stage(stage, references);
    let fit = Fit {
        references: &references,
        cancel,
    };
    match stage {
        Stage::EnvDac => fit.env_dac(candidate),
        Stage::DacDc => fit.dac_dc(candidate),
        Stage::Combined => fit.combined(candidate),
        Stage::Filter => fit.filter(candidate),
        Stage::Distortion => fit.distortion(candidate),
    }
}

/// The order [`fit_chain`] runs the stages in: dac_dc again after the filter, which owns the
/// voices' range, so its levels and voice DC hold at that range. The two share the mixer and
/// volume amps, so they alternate twice: one pair leaves the shipped filter loss at 1.642, two
/// settle it at 0.994 with dac_dc still met (issue 108, `proto/108-gap`). env_dac runs on
/// the amps the last dac_dc ships while distortion misses: its release levels pass through the
/// mixer and volume amps (0.085 dB on distortion's, 0.110 as shipped; 0.171 on the initial
/// ones), while every other stage holds the envelope at $FF, where the leak and ladder do not
/// reach (issue 111).
const CHAIN: [Stage; 8] = [
    Stage::DacDc,
    Stage::Combined,
    Stage::Filter,
    Stage::DacDc,
    Stage::Filter,
    Stage::DacDc,
    Stage::EnvDac,
    Stage::Distortion,
];

/// Runs every stage over `references` in [`CHAIN`] order, calling `each` with its stage, loss
/// and the candidate after it; a stage run twice reports twice, the last standing.
pub fn fit_chain(
    candidate: &mut Candidate,
    references: &[Reference],
    cancel: &AtomicBool,
    each: impl FnMut(Stage, f64, &Candidate),
) -> Result<(), Cancelled> {
    run_chain(
        candidate,
        |stage, c| fit_stage(stage, c, references, cancel),
        each,
    )
}

/// Runs `fit` for every stage in [`CHAIN`] order, calling `each` with its stage, loss and the
/// candidate after it.
pub fn run_chain(
    candidate: &mut Candidate,
    mut fit: impl FnMut(Stage, &mut Candidate) -> Result<f64, Cancelled>,
    mut each: impl FnMut(Stage, f64, &Candidate),
) -> Result<(), Cancelled> {
    for stage in CHAIN {
        let loss = fit(stage, candidate)?;
        each(stage, loss, candidate);
    }
    Ok(())
}

/// Each stage's loss, in [`Stage::ALL`] order, on `candidate` as given: what the parameters
/// that ship score, rather than the intermediate candidate a stage reported on (issue 109).
pub fn shipped_losses(
    candidate: &Candidate,
    references: &[Reference],
    cancel: &AtomicBool,
) -> Result<[f64; Stage::COUNT], Cancelled> {
    let mut losses = [0.0; Stage::COUNT];
    for stage in Stage::ALL {
        let references = of_stage(stage, references);
        let fit = Fit {
            references: &references,
            cancel,
        };
        losses[stage as usize] = match stage {
            Stage::EnvDac => fit.env_level(candidate)?,
            Stage::DacDc | Stage::Distortion => fit.snr(candidate)?.0,
            Stage::Combined => fit.combined_loss(candidate)?,
            Stage::Filter => fit.psd(candidate)?,
        };
    }
    Ok(losses)
}

/// Each combined waveform's own osc3 SNR on `candidate` as given, which decides its
/// pull-down's provenance.
pub fn combined_snr(
    candidate: &Candidate,
    references: &[Reference],
    cancel: &AtomicBool,
) -> Result<[f64; 4], Cancelled> {
    let references = of_stage(Stage::Combined, references);
    Fit {
        references: &references,
        cancel,
    }
    .combined_snr(candidate)
}

/// The low-pass error at resonance 12–15, where tunes filter (issue 110), on `candidate` as
/// given over the filter references at voice 1's full sustain, where the guard's baseline was
/// scored: what `fit` guards against regressing (issues 95, 108).
pub fn high_resonance_loss(
    candidate: &Candidate,
    references: &[Reference],
    cancel: &AtomicBool,
) -> Result<f64, Cancelled> {
    let references = of_stage(Stage::Filter, references);
    let fit = Fit {
        references: &references,
        cancel,
    };
    fit.psd_of(candidate, |s| {
        high_resonance(s) && s.regs[0x18] & 0x70 == 0x10 && s.regs[0x06] >> 4 == 0xF
    })
}

/// PROTOTYPE (proto/95-chain): per filter segment, its sustain, mode, resonance, cutoff, the
/// model's RMS level against the reference in dB, and its log-PSD error alone.
pub fn proto_segments(candidate: &Candidate, references: &[Reference]) -> Vec<(u8, u8, u8, u16, f64, f64)> {
    let references = of_stage(Stage::Filter, references);
    let cancel = AtomicBool::new(false);
    let fit = Fit {
        references: &references,
        cancel: &cancel,
    };
    let runs = fit.runs(candidate).unwrap();
    let mut rows = Vec::new();
    for (r, run) in references.iter().zip(&runs) {
        for s in r.stimulus.segments().into_iter().skip(1) {
            if s.len <= TRANSIENT {
                continue;
            }
            let range = s.start + TRANSIENT..s.start + s.len;
            let (a, b) = (&r.output[range.clone()], &run.output[range]);
            let rms = |x: &[f64]| {
                let m = x.iter().sum::<f64>() / x.len() as f64;
                (x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / x.len() as f64).sqrt()
            };
            let level = 20.0 * (rms(b) / rms(a)).log10();
            let block = Block {
                segment: if cutoff(&s) < LOW_FC { FINE } else { COARSE },
                ..Block::new(a, b)
            };
            rows.push((
                s.regs[0x06] >> 4,
                s.regs[0x18] & 0x70,
                s.regs[0x17] >> 4,
                cutoff(&s),
                level,
                log_psd_db(&[block]),
            ));
        }
    }
    rows
}

/// PROTOTYPE (proto/95-chain): writes the PAL reference and model output of chosen LP
/// segments as raw little-endian f64.
pub fn proto_dump(candidate: &Candidate, references: &[Reference], prefix: &str) {
    let references = of_stage(Stage::Filter, references);
    let cancel = AtomicBool::new(false);
    let fit = Fit {
        references: &references,
        cancel: &cancel,
    };
    let runs = fit.runs(candidate).unwrap();
    let (r, run) = (references[0], &runs[0]);
    for s in r.stimulus.segments().into_iter().skip(1) {
        let (sus, mode, res, fc) = (s.regs[0x06] >> 4, s.regs[0x18] & 0x70, s.regs[0x17] >> 4, cutoff(&s));
        if mode == 0x10 && [0, 15].contains(&res) && [64, 256, 1024].contains(&fc) && [2, 0xF].contains(&sus) {
            let range = s.start + TRANSIENT..s.start + s.len;
            for (tag, x) in [("ref", &r.output[range.clone()]), ("mod", &run.output[range])] {
                let bytes: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(format!("{prefix}-s{sus:X}-r{res}-f{fc}-{tag}.f64"), bytes).unwrap();
            }
        }
    }
}

/// PROTOTYPE (proto/95-chain): `psd_of` with the model rounded to the oracle's integer
/// output at `gain` per volt.
pub fn proto_psd_q(
    c: &Candidate,
    references: &[Reference],
    gain: f64,
    keep: impl Fn(&Segment) -> bool,
) -> f64 {
    let references = of_stage(Stage::Filter, references);
    let cancel = AtomicBool::new(false);
    let fit = Fit {
        references: &references,
        cancel: &cancel,
    };
    let runs = fit.runs(c).unwrap();
    let mut db = 0.0;
    for (r, run) in references.iter().zip(&runs) {
        let q: Vec<f64> = run.output.iter().map(|v| (v * gain).round()).collect();
        let segments: Vec<_> = r
            .stimulus
            .segments()
            .into_iter()
            .skip(1)
            .filter(|s| s.len > TRANSIENT && keep(s))
            .collect();
        let high = segments.iter().filter(|s| high_resonance(s)).count();
        let low = segments.len() - high;
        let blocks: Vec<_> = segments
            .iter()
            .map(|s| {
                let range = s.start + TRANSIENT..s.start + s.len;
                Block {
                    weight: if high_resonance(s) && low > 0 {
                        low as f64 / high as f64
                    } else {
                        1.0
                    },
                    segment: if cutoff(s) < LOW_FC { FINE } else { COARSE },
                    ..Block::new(&r.output[range.clone()], &q[range])
                }
            })
            .collect();
        db += log_psd_db(&blocks);
    }
    db / references.len() as f64
}

/// PROTOTYPE (proto/95-chain): the filter loss over the segments `keep` selects.
pub fn proto_psd(
    candidate: &Candidate,
    references: &[Reference],
    keep: impl Fn(&Segment) -> bool,
) -> f64 {
    let references = of_stage(Stage::Filter, references);
    let cancel = AtomicBool::new(false);
    Fit {
        references: &references,
        cancel: &cancel,
    }
    .psd_of(candidate, keep)
    .unwrap()
}

/// Resonance 12–15: the band tunes filter in, weighted to count as much in the filter loss as
/// resonance 0–11 together (issues 108, 110).
fn high_resonance(s: &Segment) -> bool {
    s.regs[0x17] >> 4 >= 12
}

/// The segment's 11-bit cutoff register.
fn cutoff(s: &Segment) -> u16 {
    u16::from(s.regs[0x15] & 7) | u16::from(s.regs[0x16]) << 3
}

/// The references in `stage`'s groups.
fn of_stage(stage: Stage, references: &[Reference]) -> Vec<&Reference> {
    let groups: &[Group] = match stage {
        Stage::EnvDac => &[Group::Release],
        Stage::DacDc => &[Group::Dac, Group::Dc],
        Stage::Combined => &[Group::Combined],
        Stage::Filter => &[Group::Filter],
        Stage::Distortion => &[Group::Distortion],
    };
    references
        .iter()
        .filter(|r| groups.contains(&r.stimulus.group))
        .collect()
}

struct Fit<'a> {
    references: &'a [&'a Reference],
    cancel: &'a AtomicBool,
}

impl Fit<'_> {
    /// Runs every reference's stimulus through `candidate` in parallel.
    fn runs(&self, candidate: &Candidate) -> Result<Vec<Run>, Cancelled> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(Cancelled);
        }
        let mut board = candidate.board;
        board.highpass.value = candidate.comparison_highpass;
        let candidate = &centred(candidate);
        Ok(std::thread::scope(|s| {
            let handles: Vec<_> = self
                .references
                .iter()
                .map(|r| s.spawn(|| simulate(&candidate.params, &board, &r.stimulus)))
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("simulation panicked"))
                .collect()
        }))
    }

    /// The envelope DAC's leak (searched in percent) and its ladder's 2R/R ratio by
    /// Nelder–Mead, from the current values (issue 111).
    fn env_dac(&self, c: &mut Candidate) -> Result<f64, Cancelled> {
        let base = *c;
        let place = |x: &[f64]| {
            let mut t = base;
            let dac = &mut t.params.dac;
            dac.env_leak.value = (x[0] / 100.0).clamp(0.0, 0.5);
            dac.env.value.two_r = dac.env.value.r * x[1].clamp(1.0, 4.0);
            t
        };
        let ladder = c.params.dac.env.value;
        let x0 = vec![100.0 * c.params.dac.env_leak.value, ladder.two_r / ladder.r];
        let x = self.minimise(x0, |x| self.env_level(&place(x)))?;
        *c = place(&x);
        self.env_level(c)
    }

    /// The envelope level loss over every release: each segment past the settle period with
    /// voice 3's gate off.
    fn env_level(&self, candidate: &Candidate) -> Result<f64, Cancelled> {
        let runs = self.runs(candidate)?;
        let mut releases = Vec::new();
        for (r, run) in self.references.iter().zip(&runs) {
            for s in r.stimulus.segments().iter().skip(1) {
                if s.regs[0x12] & 1 == 0 {
                    releases.push(Release {
                        reference: &r.output[s.range()],
                        model: &run.output[s.range()],
                        codes: &r.env3[s.range()],
                    });
                }
            }
        }
        Ok(env_level_db(&releases))
    }

    /// The mean level-matched SNR past each stimulus's settle period, and the mean gain.
    fn snr(&self, candidate: &Candidate) -> Result<(f64, f64), Cancelled> {
        let runs = self.runs(candidate)?;
        let (mut db, mut gain) = (0.0, 0.0);
        for (r, run) in self.references.iter().zip(&runs) {
            let skip = settled(&r.stimulus);
            let level = snr_db(&r.output[skip..], &run.output[skip..]);
            db += level.db;
            gain += level.gain;
        }
        let n = self.references.len() as f64;
        Ok((db / n, gain / n))
    }

    /// The comparison's high-pass corner by a log grid then Nelder–Mead, the voices' zero level
    /// and the amps by Nelder–Mead, and the voice DC by a scan of the 12-bit DAC code, in turn
    /// until the code holds; then the mean gain. The silent voices' DC through the volume steps
    /// fixes the zero level against the amp's centre and its compression; the saw and the
    /// envelope walk fix the amp's gain and the waveform DAC's zero code.
    fn dac_dc(&self, c: &mut Candidate) -> Result<f64, Cancelled> {
        let mut scan = (0, 0xFFF, 0x80);
        for _ in 0..ROUNDS {
            self.highpass(c)?;
            self.levels(c, false)?;
            let code = self.voice_dc(c, scan)?;
            let held = code == c.params.voice_dc.value;
            c.params.voice_dc.value = code;
            if held {
                break;
            }
            scan = (code.saturating_sub(0x40), (code + 0x40).min(0xFFF), 8);
        }
        self.highpass(c)?;
        let (db, gain) = self.snr(c)?;
        c.output_gain = gain;
        Ok(db)
    }

    /// The corner, searched in log10 Hz: the SNR is sharply peaked about it, so a grid over
    /// 0.1–100 Hz in sixth-decade steps (and the current corner) seeds Nelder–Mead.
    fn highpass(&self, c: &mut Candidate) -> Result<(), Cancelled> {
        let base = *c;
        let place = |x: &[f64]| {
            let mut t = base;
            t.comparison_highpass = 10f64.powf(x[0].clamp(-2.0, 3.0));
            t
        };
        let mut best = (c.comparison_highpass.log10(), f64::INFINITY);
        for x in (-6..=18).map(|k| f64::from(k) / 6.0).chain([best.0]) {
            let cost = -self.snr(&place(&[x]))?.0;
            if cost < best.1 {
                best = (x, cost);
            }
        }
        let x = self.minimise(vec![best.0], |x| Ok(-self.snr(&place(x))?.0))?;
        *c = place(&x);
        Ok(())
    }

    /// The best code from `lo` to `hi` at `step`, refining the step eightfold to 1 about it.
    fn voice_dc(
        &self,
        c: &Candidate,
        (mut lo, mut hi, mut step): (u16, u16, u16),
    ) -> Result<u16, Cancelled> {
        let mut best = (c.params.voice_dc.value, f64::NEG_INFINITY);
        loop {
            let mut code = lo;
            while code <= hi {
                let mut t = *c;
                t.params.voice_dc.value = code;
                let (db, _) = self.snr(&t)?;
                if db > best.1 {
                    best = (code, db);
                }
                code += step;
            }
            if step == 1 {
                return Ok(best.0);
            }
            lo = best.0.saturating_sub(step);
            hi = (best.0 + step).min(0xFFF);
            step = (step / 8).max(1);
        }
    }

    /// Each combination's pull-down, from one run at a plain AND: the pull-down is a pure
    /// function of the 12-bit AND, which the run records, so one linear program per
    /// combination finds its profile and threshold (see [`profile`]).
    fn combined(&self, c: &mut Candidate) -> Result<f64, Cancelled> {
        let mut plain = *c;
        for k in 0..4 {
            *combination(&mut plain, k) = AND;
        }
        let runs = self.runs(&plain)?;
        for k in 0..4 {
            let mut counts = std::collections::BTreeMap::new();
            for (r, run) in self.references.iter().zip(&runs) {
                for s in r.stimulus.segments().iter().skip(1) {
                    if combination_of(s) == Some(k) {
                        for i in s.range() {
                            *counts.entry((run.wave3[i], r.osc3[i])).or_insert(0u64) += 1;
                        }
                    }
                }
            }
            let counts: Vec<_> = counts.into_iter().collect();
            *combination(c, k) = profile(&counts);
        }
        c.combined_snr = self.combined_snr(c)?;
        self.combined_loss(c)
    }

    /// Each combination's own osc3 SNR on `c` as given.
    fn combined_snr(&self, c: &Candidate) -> Result<[f64; 4], Cancelled> {
        let runs = self.runs(c)?;
        Ok(std::array::from_fn(|k| {
            self.osc3_snr(&runs, &|s| s == Some(k), true)
        }))
    }

    /// The mean osc3 SNR over every combination's segments.
    fn combined_loss(&self, c: &Candidate) -> Result<f64, Cancelled> {
        let runs = self.runs(c)?;
        Ok(self.osc3_snr(&runs, &|s| s.is_some(), false))
    }

    /// The mean over references of osc3's SNR on the segments `keep` selects; with `exact`, a
    /// reference matched exactly is infinite whatever its variance.
    fn osc3_snr(&self, runs: &[Run], keep: &dyn Fn(Option<usize>) -> bool, exact: bool) -> f64 {
        let db: f64 = self
            .references
            .iter()
            .zip(runs)
            .map(|(r, run)| {
                let (mut reference, mut model) = (Vec::new(), Vec::new());
                for s in r.stimulus.segments().iter().skip(1) {
                    if keep(combination_of(s)) {
                        reference.extend(r.osc3[s.range()].iter().map(|&v| f64::from(v)));
                        model.extend(run.osc3[s.range()].iter().map(|&v| f64::from(v)));
                    }
                }
                if exact && reference == model {
                    f64::INFINITY
                } else {
                    raw_snr_db(&reference, &model)
                }
            })
            .sum();
        db / self.references.len() as f64
    }

    /// The VCR's threshold, transconductance and slope factor, the filter amp's gain and swing,
    /// the cutoff DAC's drive and 2R leg, the voice input and resonance feedback resistors, the
    /// voices' range, the VCR's mobility degradation and the integrators' snakes, jointly
    /// by Nelder–Mead on the log-PSD error from [`FILTER_SEED`]. The range sets the
    /// swing the filter's nonlinearities see, which the direct path's level-matched SNR barely
    /// constrains, so the filter owns it, though only loosely: the degradation trades off against
    /// it. Fitting the degradation after the rest leaves it at zero (issue 95).
    fn filter(&self, c: &mut Candidate) -> Result<f64, Cancelled> {
        let base = *c;
        let positive = |v: f64| v.max(f64::MIN_POSITIVE);
        let place = |x: &[f64]| {
            let mut t = base;
            let d = die(&mut t);
            let vcr = &mut d.vcr.value;
            vcr.vt = x[0];
            vcr.kp = positive(x[1]);
            vcr.n = positive(x[2]);
            let centre = d.mixer.value[MIXER_REFERENCE].centre;
            let amp = &mut d.filter_amp.value;
            amp.gain = positive(x[3]);
            // The amp swings within its supply rails, 0 V and VDD.
            amp.swing = x[4].clamp(f64::MIN_POSITIVE, centre.min(VDD - centre));
            d.fc_volts.value = x[5].clamp(f64::MIN_POSITIVE, VDD);
            d.fc_dac.value.two_r = positive(x[6]);
            d.voice_resistor.value = positive(x[7]);
            d.res_feedback.value = positive(x[8]);
            t.params.voice_volts.value.range = positive(x[9]);
            let d = die(&mut t);
            d.vcr.value.theta = x[10].max(0.0);
            d.resistors.value.bp_snake = positive(x[11]);
            d.resistors.value.lp_snake = positive(x[12]);
            t
        };
        let x = self.minimise(FILTER_SEED.to_vec(), |x| self.psd(&place(x)))?;
        *c = place(&x);
        self.psd(c)
    }

    /// The mean over references of the log-PSD error across their segments, each past the
    /// settle period and its first `TRANSIENT` samples; resonance 12–15 weighted to count as
    /// much as 0–11 together, cutoffs under `LOW_FC` over `FINE` segments (issue 108).
    fn psd(&self, c: &Candidate) -> Result<f64, Cancelled> {
        self.psd_of(c, |_| true)
    }

    /// The log-PSD error over the segments `keep` selects, as `psd` weighs and bins them.
    fn psd_of(&self, c: &Candidate, keep: impl Fn(&Segment) -> bool) -> Result<f64, Cancelled> {
        let runs = self.runs(c)?;
        let mut db = 0.0;
        for (r, run) in self.references.iter().zip(&runs) {
            let segments: Vec<_> = r
                .stimulus
                .segments()
                .into_iter()
                .skip(1)
                .filter(|s| s.len > TRANSIENT && keep(s))
                .collect();
            let high = segments.iter().filter(|s| high_resonance(s)).count();
            let low = segments.len() - high;
            let blocks: Vec<_> = segments
                .iter()
                .map(|s| {
                    let range = s.start + TRANSIENT..s.start + s.len;
                    Block {
                        weight: if high_resonance(s) && low > 0 {
                            low as f64 / high as f64
                        } else {
                            1.0
                        },
                        segment: if cutoff(s) < LOW_FC { FINE } else { COARSE },
                        ..Block::new(&r.output[range.clone()], &run.output[range])
                    }
                })
                .collect();
            db += log_psd_db(&blocks);
        }
        Ok(db / self.references.len() as f64)
    }

    /// The voices' zero level and the amps again, against the distortion references, now with
    /// the amps' tails and the filtered path's mode resistor; the better of two starts.
    fn distortion(&self, c: &mut Candidate) -> Result<f64, Cancelled> {
        // Also from the amps', EXT IN's and the voices' zero level's pre-fit values: from dac_dc's
        // levels the search can stall in another basin (16.7 against 24.7 snr_db, issue 95).
        let mut initial = Candidate::initial(Model::Mos6581);
        let mut prefit = *c;
        let (from, to) = (*die(&mut initial), die(&mut prefit));
        (to.mixer, to.vol_amp, to.ext_in) = (from.mixer, from.vol_amp, from.ext_in);
        prefit.params.voice_volts.value.zero = initial.params.voice_volts.value.zero;
        let mut best = (f64::NEG_INFINITY, *c);
        for mut start in [*c, prefit] {
            self.levels(&mut start, true)?;
            let snr = self.snr(&start)?.0;
            if snr > best.0 {
                best = (snr, start);
            }
        }
        *c = best.1;
        Ok(best.0)
    }

    /// The mixer and volume amps' centres, gains and swings, EXT IN's bias and the voices' zero
    /// level, by Nelder–Mead on the level-matched SNR. The voices' range is the filter stage's:
    /// against the mixer amp's gain it leaves this SNR nearly flat (issue 92). With `shape`, also both amps'
    /// tails and the mode resistor, which sets the filtered path's level into the mixer: the
    /// filter stage's log-PSD loss removes a common level, so it leaves that level unfitted.
    fn levels(&self, c: &mut Candidate, shape: bool) -> Result<(), Cancelled> {
        let base = *c;
        let place = |x: &[f64]| {
            let mut t = base;
            let die = die(&mut t);
            let mut mixer = die.mixer.value[MIXER_REFERENCE];
            for (amp, x) in [(&mut mixer, &x[0..3]), (&mut die.vol_amp.value, &x[3..6])] {
                place_amp(amp, x);
            }
            die.ext_in.value = x[6].clamp(0.0, VDD);
            if let [amp, vol, mode] = x[8..] {
                mixer.tail = amp.max(0.0);
                die.vol_amp.value.tail = vol.max(0.0);
                die.resistors.value.mode = mode.max(f64::MIN_POSITIVE);
            }
            die.mixer.value = [mixer; registry::MIXER_INPUTS];
            t.params.voice_volts.value.zero = x[7];
            t
        };
        let die = *die(c);
        let amp: Amp = die.mixer.value[MIXER_REFERENCE];
        let (vol, volts) = (die.vol_amp.value, c.params.voice_volts.value);
        let mut x0 = vec![
            amp.centre,
            amp.gain,
            amp.swing,
            vol.centre,
            vol.gain,
            vol.swing,
            die.ext_in.value,
            volts.zero,
        ];
        if shape {
            x0.extend([amp.tail, vol.tail, die.resistors.value.mode]);
        }
        let x = self.minimise(x0, |x| Ok(-self.snr(&place(x))?.0))?;
        *c = place(&x);
        Ok(())
    }

    /// Nelder–Mead from a simplex ±10 % about `x0` on each axis (an absolute 0.1 for zero),
    /// until the costs at its vertices spread by under 0.001; restarted while that improves the
    /// cost by over 0.001.
    fn minimise(
        &self,
        x0: Vec<f64>,
        cost: impl Fn(&[f64]) -> Result<f64, Cancelled>,
    ) -> Result<Vec<f64>, Cancelled> {
        let problem = Problem(cost);
        let (mut x, mut best) = (x0.clone(), f64::INFINITY);
        for _ in 0..RESTARTS {
            let mut simplex = vec![x.clone()];
            for i in 0..x.len() {
                let mut v = x.clone();
                v[i] += if v[i] == 0.0 { 0.1 } else { v[i] * 0.1 };
                simplex.push(v);
            }
            let solver = NelderMead::new(simplex)
                .with_sd_tolerance(1e-3)
                .expect("a positive tolerance");
            let result = Executor::new(&problem, solver)
                .configure(|state| state.max_iters(MAX_ITERS))
                .run();
            let state = result.expect("Nelder–Mead runs on finite costs").state;
            if self.cancel.load(Ordering::Relaxed) {
                return Err(Cancelled);
            }
            let improved = best - state.best_cost > 1e-3;
            if state.best_cost < best {
                (x, best) = (state.best_param.unwrap_or(x), state.best_cost);
            }
            if !improved {
                break;
            }
        }
        Ok(x)
    }
}

struct Problem<F>(F);

impl<F: Fn(&[f64]) -> Result<f64, Cancelled>> CostFunction for &Problem<F> {
    type Param = Vec<f64>;
    type Output = f64;

    /// argmin's Nelder–Mead unwraps cost errors, so a cancelled evaluation costs +∞ instead,
    /// every later one returns at once, and `minimise` reports the cancellation.
    fn cost(&self, x: &Vec<f64>) -> Result<f64, Error> {
        Ok((self.0)(x).unwrap_or(f64::INFINITY))
    }
}

/// The first sample past the stimulus's settle period.
fn settled(stimulus: &Stimulus) -> usize {
    stimulus.segments().first().map_or(0, |s| s.len)
}

/// Voice 3's waveform bits for each combination, in `registry::Combined` field order.
const COMBINATIONS: [u8; 4] = [0x30, 0x50, 0x60, 0x70];

/// The combination voice 3 plays during `segment`, if any.
fn combination_of(segment: &Segment) -> Option<usize> {
    COMBINATIONS
        .iter()
        .position(|&w| segment.regs[0x12] & 0xF0 == w)
}

fn combination(c: &mut Candidate, k: usize) -> &mut Pulldown {
    let combined = &mut c.params.combined;
    let p = match k {
        0 => &mut combined.saw_tri,
        1 => &mut combined.pulse_tri,
        2 => &mut combined.pulse_saw,
        _ => &mut combined.pulse_saw_tri,
    };
    &mut p.value
}

/// A plain AND: no pull-down.
const AND: Pulldown = Pulldown {
    above: [0.0; 11],
    below: [0.0; 11],
    threshold: 1.0,
    slope: 0.0,
};

/// The pull-down over `counts` (AND, OSC3, samples) by linear program. Each set AND bit that
/// OSC3 shows (bits 11–4) must hold or drop, as OSC3 has it, by a margin of 1 (only the
/// pulls' ratio to the threshold matters); a miss costs its slack times its samples and
/// squared significance, as in the SNR the stage reports. Separable data is fitted exactly.
/// Pulls are non-negative, and a slight cost on them leaves those the data never sees at 0.
fn profile(counts: &[((u16, u8), u64)]) -> Pulldown {
    use microlp::{ComparisonOp, OptimizationDirection, Problem};
    let mut lp = Problem::new(OptimizationDirection::Minimize);
    let pull = |lp: &mut Problem| lp.add_var(1e-6, (0.0, f64::INFINITY));
    let above: [_; 11] = std::array::from_fn(|_| pull(&mut lp));
    let below: [_; 11] = std::array::from_fn(|_| pull(&mut lp));
    let threshold = lp.add_var(0.0, (f64::NEG_INFINITY, f64::INFINITY));
    let slope = lp.add_var(0.0, (f64::NEG_INFINITY, f64::INFINITY));
    for &((and, osc3), n) in counts {
        let bit = |i: usize| and >> i & 1 != 0;
        for i in (4..12).filter(|&i| bit(i)) {
            // holds: threshold + slope·i − pull ≥ 1 − slack; drops: pull − threshold − slope·i ≥ 1 − slack.
            let sign = if osc3 >> (i - 4) & 1 != 0 { 1.0 } else { -1.0 };
            let slack = lp.add_var((n << (2 * (i - 4))) as f64, (0.0, f64::INFINITY));
            let mut terms = vec![(threshold, sign), (slope, sign * i as f64), (slack, 1.0)];
            for j in (0..12).filter(|&j| !bit(j)) {
                let w = if j > i {
                    above[j - i - 1]
                } else {
                    below[i - j - 1]
                };
                terms.push((w, -sign));
            }
            lp.add_constraint(terms, ComparisonOp::Ge, 1.0);
        }
    }
    let solution = match lp
        .solve()
        .expect("the pull-down program is feasible and bounded")
    {
        microlp::SolveOutcome::Solution(solution) => solution,
        microlp::SolveOutcome::Interrupted(_) => unreachable!("the program has no limits"),
    };
    Pulldown {
        above: above.map(|v| solution[v]),
        below: below.map(|v| solution[v]),
        threshold: solution[threshold],
        slope: solution[slope],
    }
}

/// `c` with the 6581 filter amp centred on the mixer amp, the same op-amp design, as at
/// runtime: the fit leaves the centre to the dac_dc stage (issue 100).
fn centred(c: &Candidate) -> Candidate {
    let mut c = *c;
    if let Filter::Die(die) = &mut c.params.filter {
        die.filter_amp.value.centre = die.mixer.value[MIXER_REFERENCE].centre;
    }
    c
}

/// Sets `amp`'s centre, gain and swing from the search point `x`, keeping the amp within its
/// supply rails, 0 V and VDD.
fn place_amp(amp: &mut Amp, x: &[f64]) {
    amp.centre = x[0].clamp(f64::MIN_POSITIVE, VDD.next_down());
    amp.gain = x[1].max(f64::MIN_POSITIVE);
    let rail = amp.centre.min(VDD - amp.centre);
    amp.swing = x[2].clamp(f64::MIN_POSITIVE, rail);
}

/// The candidate's die filter; fitting covers the 6581 only.
fn die(c: &mut Candidate) -> &mut DieFilter {
    match &mut c.params.filter {
        Filter::Die(die) => die,
        Filter::Linear(_) => panic!("only the 6581's die filter is fitted"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amp_searched_to_the_upper_rail_keeps_a_positive_swing() {
        let mut candidate = Candidate::initial(Model::Mos6581);
        let mut amp = die(&mut candidate).mixer.value[MIXER_REFERENCE];

        place_amp(&mut amp, &[VDD, 1.0, 1.0]);

        assert!(amp.centre < VDD, "centre {} at the rail", amp.centre);
        assert!(amp.swing > 0.0, "swing {}", amp.swing);
    }
}
