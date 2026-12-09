//! The fit stages (issue 46): each tunes its free parameters until sidra's response to the
//! stage's stimuli matches the references, then freezes them for the stages after it.

use std::sync::atomic::{AtomicBool, Ordering};

use argmin::core::{CostFunction, Error, Executor};
use argmin::solver::neldermead::NelderMead;
use sidra_sid::registry::{self, DieFilter, Filter, Params, Pulldown, Reach};
use sidra_sid::{BoardKind, Model};

use super::Segment;
use super::loss::{log_psd_db, raw_snr_db, snr_db};
use super::{Group, Run, Stage, Stimulus, simulate};

/// One stimulus and the oracle's response to it.
#[derive(Clone, Debug)]
pub struct Reference {
    pub stimulus: Stimulus,
    /// The oracle's 16-bit output, one sample per φ2 cycle.
    pub output: Vec<f64>,
    pub osc3: Vec<u8>,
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
    let mut c = *c;
    let combined = c.params.combined;
    let die = *die(&mut c);
    super::render::Fitted {
        comparison_highpass: c.comparison_highpass,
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
        mode_resistor: die.resistors.value.mode,
        amp: die.amp.value,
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
/// the cutoff DAC's drive (V) and 2R leg (kΩ), and the voice input and resonance feedback
/// resistors (kΩ), and the voices' range (V). From the die and documented values the search
/// stalls far from the optimum (0.895 log_psd_db); this is the optimum of issue 89's staged
/// prototype searches (0.706), at the range dac_dc then fitted.
const FILTER_SEED: [f64; 10] = [
    0.582, 5.85e-5, 0.762, 6.56, 3.955, 7.50, 45.05, 200.0, 30.82, 2.10,
];

fn extra() -> Vec<String> {
    std::env::var("EXTRA").map(|v| v.split(',').filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default()
}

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
    let groups: &[Group] = match stage {
        Stage::DacDc => &[Group::Dac, Group::Dc],
        Stage::Combined => &[Group::Combined],
        Stage::Filter => &[Group::Filter],
        Stage::Distortion => &[Group::Distortion],
    };
    let references: Vec<&Reference> = references
        .iter()
        .filter(|r| groups.contains(&r.stimulus.group))
        .collect();
    let fit = Fit {
        references: &references,
        cancel,
    };
    match stage {
        Stage::DacDc => fit.dac_dc(candidate),
        Stage::Combined => fit.combined(candidate),
        Stage::Filter => fit.filter(candidate),
        Stage::Distortion => fit.distortion(candidate),
    }
}

/// The order [`fit_chain`] runs the stages in: dac_dc again after the filter, which owns the
/// voices' range, so its levels and voice DC hold at that range.
const CHAIN: [Stage; 5] = [
    Stage::DacDc,
    Stage::Combined,
    Stage::Filter,
    Stage::DacDc,
    Stage::Distortion,
];

/// Runs every stage over `references` in [`CHAIN`] order, calling `each` with its stage, loss
/// and the candidate after it; a stage run twice reports twice, the last standing.
pub fn fit_chain(
    candidate: &mut Candidate,
    references: &[Reference],
    cancel: &AtomicBool,
    mut each: impl FnMut(Stage, f64, &Candidate),
) -> Result<(), Cancelled> {
    for stage in CHAIN {
        let loss = fit_stage(stage, candidate, references, cancel)?;
        each(stage, loss, candidate);
    }
    Ok(())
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
    /// function of the 12-bit AND, which the run records, so every candidate is scored
    /// without re-simulating. Only `threshold / strength` matters, so the strength above
    /// stays 1. For each falloff above, falloff below and below/above strength on a grid, a
    /// sweep finds the threshold with the least significance-weighted OSC3 bit error exactly; a pattern search
    /// then refines the best point.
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
            *combination(c, k) = asymmetric(&counts);
        }
        let runs = self.runs(c)?;
        let osc3 = |r: &Reference, run: &Run, keep: &dyn Fn(Option<usize>) -> bool| {
            let (mut reference, mut model) = (Vec::new(), Vec::new());
            for s in r.stimulus.segments().iter().skip(1) {
                if keep(combination_of(s)) {
                    reference.extend(r.osc3[s.range()].iter().map(|&v| f64::from(v)));
                    model.extend(run.osc3[s.range()].iter().map(|&v| f64::from(v)));
                }
            }
            (reference, model)
        };
        let mean = |keep: &dyn Fn(Option<usize>) -> bool| {
            let db: f64 = self
                .references
                .iter()
                .zip(&runs)
                .map(|(r, run)| {
                    let (reference, model) = osc3(r, run, keep);
                    // An exact match is met whatever the reference's variance.
                    if reference == model {
                        f64::INFINITY
                    } else {
                        raw_snr_db(&reference, &model)
                    }
                })
                .sum();
            db / self.references.len() as f64
        };
        c.combined_snr = std::array::from_fn(|k| mean(&|s| s == Some(k)));
        let db: f64 = self
            .references
            .iter()
            .zip(&runs)
            .map(|(r, run)| {
                let (reference, model) = osc3(r, run, &|s| s.is_some());
                raw_snr_db(&reference, &model)
            })
            .sum();
        Ok(db / self.references.len() as f64)
    }

    /// The VCR's threshold, transconductance and slope factor, the filter amp's gain and swing,
    /// the cutoff DAC's drive and 2R leg, the voice input and resonance feedback resistors, and
    /// the voices' range, by Nelder–Mead on the log-PSD error from [`FILTER_SEED`]. The range sets the swing the filter's nonlinearities see, which the
    /// direct path's level-matched SNR barely constrains, so the filter owns it.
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
            let amp = &mut d.filter_amp.value;
            amp.gain = positive(x[3]);
            // The amp swings within its supply rails, 0 V and VDD.
            amp.swing = x[4].clamp(f64::MIN_POSITIVE, amp.centre.min(VDD - amp.centre));
            d.fc_volts.value = x[5].clamp(f64::MIN_POSITIVE, VDD);
            d.fc_dac.value.two_r = positive(x[6]);
            d.voice_resistor.value = positive(x[7]);
            d.res_feedback.value = positive(x[8]);
            t.params.voice_volts.value.range = positive(x[9]);
            // PROTOTYPE (issue 92): EXTRA=bpleak,lpleak,gate0,gate1 frees die resistor scales.
            let d = die(&mut t);
            let r = &mut d.resistors.value;
            for (i, k) in extra().iter().enumerate() {
                let v = positive(x[10 + i]);
                match k.as_str() {
                    "bpleak" => r.bp_leak *= v,
                    "lpleak" => r.lp_leak *= v,
                    "leak" => { r.bp_leak *= v; r.lp_leak *= v; }
                    "gate0" => { r.bp_gate.0 *= v; r.lp_gate.0 *= v; }
                    "gate1" => { r.bp_gate.1 *= v; r.lp_gate.1 *= v; }
                    "hplp" => r.hp_lp *= v,
                    "hpres" => r.hp_res *= v,
                    "hpfb" => r.hp_feedback *= v,
                    _ => panic!("EXTRA {k}"),
                }
            }
            t
        };
        let mut x0 = FILTER_SEED.to_vec();
        x0.extend(extra().iter().map(|_| 1.0));
        let x = self.minimise(x0, |x| self.psd(&place(x)))?;
        *c = place(&x);
        self.psd(c)
    }

    /// The mean over references of the log-PSD error across their segments, each past the
    /// settle period and its first `TRANSIENT` samples.
    fn psd(&self, c: &Candidate) -> Result<f64, Cancelled> {
        let runs = self.runs(c)?;
        let mut db = 0.0;
        for (r, run) in self.references.iter().zip(&runs) {
            let blocks: Vec<_> = r
                .stimulus
                .segments()
                .iter()
                .skip(1)
                .filter(|s| s.len > TRANSIENT)
                .map(|s| {
                    let range = s.start + TRANSIENT..s.start + s.len;
                    (&r.output[range.clone()], &run.output[range])
                })
                .collect();
            db += log_psd_db(&blocks);
        }
        Ok(db / self.references.len() as f64)
    }

    /// The voices' zero level and the amps again, against the distortion references, now with
    /// the amps' tails and the filtered path's mode resistor.
    fn distortion(&self, c: &mut Candidate) -> Result<f64, Cancelled> {
        self.levels(c, true)?;
        Ok(self.snr(c)?.0)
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
            for (amp, x) in [
                (&mut die.amp.value, &x[0..3]),
                (&mut die.vol_amp.value, &x[3..6]),
            ] {
                // The amp swings within its supply rails, 0 V and VDD.
                amp.centre = x[0].clamp(f64::MIN_POSITIVE, VDD - f64::EPSILON);
                amp.gain = x[1].max(f64::MIN_POSITIVE);
                let rail = amp.centre.min(VDD - amp.centre);
                amp.swing = x[2].clamp(f64::MIN_POSITIVE, rail);
            }
            die.ext_in.value = x[6].clamp(0.0, VDD);
            if let [amp, vol, mode] = x[8..] {
                die.amp.value.tail = amp.max(0.0);
                die.vol_amp.value.tail = vol.max(0.0);
                die.resistors.value.mode = mode.max(f64::MIN_POSITIVE);
            }
            t.params.voice_volts.value.zero = x[7];
            t
        };
        let die = *die(c);
        let (amp, vol, volts) = (die.amp.value, die.vol_amp.value, c.params.voice_volts.value);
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
    above: Reach {
        strength: 0.0,
        falloff: 0.0,
    },
    below: Reach {
        strength: 0.0,
        falloff: 0.0,
    },
    threshold: 1.0,
};

/// The pull-down with the least significance-weighted OSC3 bit error: a grid over falloff above, falloff below
/// and the below/above strength ratio, refined by a pattern search that halves its steps.
fn asymmetric(counts: &[((u16, u8), u64)]) -> Pulldown {
    let at = |x: [f64; 3]| sweep(counts, x[0], x[1], x[2]);
    let mut best = (u64::MAX, AND, [0.0; 3]);
    let consider = |best: &mut (u64, Pulldown, [f64; 3]), x: [f64; 3]| {
        let (errors, p) = at(x);
        if errors < best.0 {
            *best = (errors, p, x);
        }
    };
    for above in 0..=16 {
        for below in 0..=16 {
            for ratio in -12..=12 {
                let x = [
                    f64::from(above) / 16.0,
                    f64::from(below) / 16.0,
                    f64::from(ratio) / 2.0,
                ];
                consider(&mut best, x);
            }
        }
    }
    let mut step = [1.0 / 32.0, 1.0 / 32.0, 0.25];
    for _ in 0..10 {
        loop {
            let centre = best.2;
            for d in 0..27 {
                let offset = [d % 3, d / 3 % 3, d / 9].map(|o| f64::from(o as u8) - 1.0);
                let mut x = centre;
                for a in 0..3 {
                    x[a] += offset[a] * step[a];
                }
                if (0.0..=1.0).contains(&x[0]) && (0.0..=1.0).contains(&x[1]) {
                    consider(&mut best, x);
                }
            }
            if best.2 == centre || best.0 == 0 {
                break;
            }
        }
        step = step.map(|s| s / 2.0);
    }
    best.1
}

/// The pull-down with unit strength above, `falloff_above`, and `2^log2_ratio` strength
/// below at `falloff_below`, whose threshold gives the least OSC3 bit error, each weighted
/// by its squared significance, over `counts`
/// (AND, OSC3, samples), found exactly by sweeping every distinct pull.
fn sweep(
    counts: &[((u16, u8), u64)],
    falloff_above: f64,
    falloff_below: f64,
    log2_ratio: f64,
) -> (u64, Pulldown) {
    let above = Reach {
        strength: 1.0,
        falloff: falloff_above,
    };
    let below = Reach {
        strength: log2_ratio.exp2(),
        falloff: falloff_below,
    };
    let weights = |r: Reach| {
        let mut weights = [0.0; 12];
        let mut weight = r.strength;
        for w in &mut weights[1..] {
            *w = weight;
            weight *= r.falloff;
        }
        weights
    };
    let (up, down) = (weights(above), weights(below));
    // At a zero threshold no bit survives: every set reference bit is an error.
    let mut errors = 0;
    let mut events = Vec::new();
    for &((and, osc3), n) in counts {
        let bit = |i: usize| and >> i & 1 != 0;
        for i in 4..12 {
            let reference = osc3 >> (i - 4) & 1 != 0;
            // An error weighs its squared significance, as in the SNR the stage reports.
            let n = n << (2 * (i - 4));
            if reference {
                errors += n;
            }
            if bit(i) {
                let pull: f64 = (0..12)
                    .filter(|&j| !bit(j))
                    .map(|j| if j > i { up[j - i] } else { down[i - j] })
                    .sum();
                // Once the threshold passes `pull` the bit survives: a set reference bit
                // stops being an error and a clear one starts.
                events.push((pull, if reference { -(n as i64) } else { n as i64 }));
            }
        }
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = (errors, 0.0);
    let mut running = errors as i64;
    for (e, &(pull, delta)) in events.iter().enumerate() {
        running += delta;
        match events.get(e + 1) {
            Some(&(next, _)) if next == pull => {}
            next => {
                let threshold = next.map_or(pull + 1.0, |&(next, _)| (pull + next) / 2.0);
                if (running as u64) < best.0 {
                    best = (running as u64, threshold);
                }
            }
        }
    }
    (
        best.0,
        Pulldown {
            above,
            below,
            threshold: best.1,
        },
    )
}

/// The candidate's die filter; fitting covers the 6581 only.
fn die(c: &mut Candidate) -> &mut DieFilter {
    match &mut c.params.filter {
        Filter::Die(die) => die,
        Filter::Linear(_) => panic!("only the 6581's die filter is fitted"),
    }
}
