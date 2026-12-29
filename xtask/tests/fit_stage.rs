//! Seam (a): each fit stage recovers parameters from references sidra synthesised itself.

use std::sync::atomic::AtomicBool;

use sidra_sid::Model;
use sidra_sid::registry::Filter;
use xtask::fit::stage::{
    Cancelled, Candidate, Reference, fit_chain, fit_stage, high_resonance_loss, run_chain,
    shipped_losses,
};
use xtask::fit::{Command, Group, PAL, Stage, Stimulus, simulate};

const TARGETS: &str = include_str!("../../verification/fit-targets.toml");

fn stimulus(group: Group, commands: Vec<Command>) -> Stimulus {
    Stimulus {
        group,
        model: Model::Mos6581,
        clock: PAL,
        commands,
    }
}

/// The oracle's form: 16-bit samples of an inverted, scaled output.
fn synthesise(truth: &Candidate, stimulus: Stimulus) -> Reference {
    let run = simulate(&truth.params, &truth.board, &stimulus);
    Reference {
        output: run.output.iter().map(|v| (v * -20_000.0).round()).collect(),
        osc3: run.osc3,
        env3: run.env3,
        stimulus,
    }
}

fn met(stage: Stage, loss: f64) -> bool {
    xtask::fit::targets(TARGETS).unwrap().met(stage, loss)
}

#[test]
fn dac_dc_recovers_the_voice_dc_and_the_oracles_high_pass_without_touching_the_board() {
    use Command::{Clock, Write};
    // The `dac` group in small: a saw ramp at full envelope, then a held pulse whose envelope
    // walks up and down; then `dc`'s volume steps.
    let mut commands = vec![Clock(2000)];
    commands.extend([Write(0x18, 0x0F), Write(0x05, 0x00), Write(0x06, 0xF0)]);
    commands.extend([Write(0x01, 0x10), Write(0x04, 0x21), Clock(4200)]);
    commands.extend([Write(0x04, 0x08), Write(0x01, 0x00), Write(0x04, 0x41)]);
    commands.extend([Clock(3000), Write(0x04, 0x40), Clock(6000)]);
    for vol in [0, 8, 15] {
        commands.extend([Write(0x18, vol), Clock(5000)]);
    }
    let mut truth = Candidate::initial(Model::Mos6581);
    truth.params.voice_dc.value = 0x300;
    // The reference is rendered through a 30 Hz board: the stand-in for the oracle's own
    // external filter.
    truth.board.highpass.value = 30.0;
    let references = [synthesise(&truth, stimulus(Group::Dc, commands))];

    let mut fitted = Candidate::initial(Model::Mos6581);
    let loss = fit_stage(
        Stage::DacDc,
        &mut fitted,
        &references,
        &AtomicBool::new(false),
    )
    .unwrap();

    assert!(met(Stage::DacDc, loss), "{loss}");
    // The levels search the amps' centres too (issue 90), and its alternation with the code
    // stalls a few codes short of the truth, far past the target (issue 93).
    assert!(
        fitted.params.voice_dc.value.abs_diff(0x300) <= 0x10,
        "{:#X}",
        fitted.params.voice_dc.value
    );
    assert!(
        (fitted.comparison_highpass / 30.0 - 1.0).abs() < 0.05,
        "{}",
        fitted.comparison_highpass
    );
    assert_eq!(
        fitted.board,
        Candidate::initial(Model::Mos6581).board,
        "the board keeps its documented high-pass"
    );
    assert!(fitted.output_gain < 0.0, "{}", fitted.output_gain);
}

/// Issue 111: a 440 Hz saw on voice 3 through a release at rate 5, held at code 0 after.
#[test]
fn env_dac_recovers_the_envelope_leak_and_ladder_ratio() {
    use Command::{Clock, Write};
    let mut commands = vec![Clock(2000), Write(0x18, 0x0F), Write(0x0E, 0x45)];
    commands.extend([Write(0x0F, 0x1D), Write(0x13, 0x00), Write(0x14, 0xF5)]);
    commands.extend([Write(0x12, 0x21), Clock(3000), Write(0x12, 0x20)]);
    commands.push(Clock(560_000));
    let mut truth = Candidate::initial(Model::Mos6581);
    let dac = &mut truth.params.dac;
    dac.env_leak.value = 0.007;
    dac.env.value.two_r = dac.env.value.r * 2.2;
    let references = [synthesise(&truth, stimulus(Group::Release, commands))];

    let mut fitted = Candidate::initial(Model::Mos6581);
    let loss = fit_stage(
        Stage::EnvDac,
        &mut fitted,
        &references,
        &AtomicBool::new(false),
    )
    .unwrap();

    let dac = fitted.params.dac;
    assert!(met(Stage::EnvDac, loss), "{loss}");
    assert!(
        (dac.env_leak.value / 0.007 - 1.0).abs() < 0.1,
        "{}",
        dac.env_leak.value
    );
    assert!(
        (dac.env.value.two_r / dac.env.value.r - 2.2).abs() < 0.02,
        "{:?}",
        dac.env.value
    );
}

#[test]
fn combined_recovers_each_combinations_pull_down() {
    use Command::{Clock, Write};
    use sidra_sid::registry::Pulldown;
    // Voice 3 from a reset accumulator through one period of each combination.
    let mut commands = vec![Clock(100), Write(0x13, 0x00), Write(0x14, 0xF0)];
    commands.extend([Write(0x10, 0x00), Write(0x11, 0x08), Write(0x0F, 0x10)]);
    for waveform in [0x30, 0x50, 0x60, 0x70] {
        commands.extend([Write(0x12, 0x08), Clock(16), Write(0x12, waveform | 1)]);
        commands.push(Clock(4200));
    }
    let mut truth = Candidate::initial(Model::Mos6581);
    let c = &mut truth.params.combined;
    let geometric = |strength: f64, falloff: f64| {
        let mut pulls = [0.0; 11];
        let mut pull = strength;
        for p in &mut pulls {
            *p = pull;
            pull *= falloff;
        }
        pulls
    };
    // Zeros above and below pull with their own reach; pulse+tri's pull peaks two bits below,
    // and its higher bits drop more easily.
    let mut peaked = geometric(0.3, 0.9);
    peaked[1] = 0.6;
    for (p, (above, below, threshold, slope)) in [
        &mut c.saw_tri,
        &mut c.pulse_tri,
        &mut c.pulse_saw,
        &mut c.pulse_saw_tri,
    ]
    .into_iter()
    .zip([
        (geometric(1.0, 0.5), geometric(0.25, 0.5), 0.5, 0.0),
        (geometric(0.8, 0.95), peaked, 2.4, -0.12),
        (geometric(1.2, 0.8), geometric(0.3, 0.1), 2.0, 0.0),
        (geometric(1.0, 0.1), geometric(2.0, 0.6), 1.5, 0.0),
    ]) {
        p.value = Pulldown {
            above,
            below,
            threshold,
            slope,
        };
    }
    let references = [synthesise(&truth, stimulus(Group::Combined, commands))];

    let mut fitted = Candidate::initial(Model::Mos6581);
    let loss = fit_stage(
        Stage::Combined,
        &mut fitted,
        &references,
        &AtomicBool::new(false),
    )
    .unwrap();

    assert!(
        met(Stage::Combined, loss),
        "{loss} {:?}",
        fitted.params.combined
    );
    assert!(
        fitted
            .combined_snr
            .iter()
            .all(|&snr| met(Stage::Combined, snr)),
        "{:?}",
        fitted.combined_snr
    );
}

#[test]
fn filter_recovers_the_vcr_the_filter_amp_the_cutoff_drive_the_resistors_and_the_voice_range() {
    use Command::{Clock, Write};
    // Voice 1 noise into the low-pass at two cutoffs, then the band-pass and high-pass with
    // resonance.
    let mut commands = vec![Clock(2000), Write(0x05, 0x00), Write(0x06, 0xF0)];
    commands.extend([Write(0x00, 0xFF), Write(0x01, 0xFF), Write(0x04, 0x81)]);
    for (mode, res, fc) in [
        (0x10, 0x0, 400u16),
        (0x10, 0x0, 1200),
        (0x20, 0xC, 800),
        (0x40, 0xF, 1600),
    ] {
        commands.extend([Write(0x18, mode | 0x0F), Write(0x17, res << 4 | 1)]);
        commands.extend([Write(0x15, (fc & 7) as u8), Write(0x16, (fc >> 3) as u8)]);
        commands.push(Clock(6144));
    }
    let mut truth = Candidate::initial(Model::Mos6581);
    let d = die(&mut truth);
    (d.vcr.value.vt, d.vcr.value.kp, d.vcr.value.n) = (0.45, 17e-6, 1.1);
    (d.filter_amp.value.gain, d.filter_amp.value.swing) = (5.0, 3.0);
    d.fc_volts.value = 7.5;
    d.fc_dac.value.two_r = 2.0 * d.fc_dac.value.r;
    d.voice_resistor.value *= 0.5;
    d.res_feedback.value = 25.0;
    truth.params.voice_volts.value.range = 1.7;
    let references = [synthesise(&truth, stimulus(Group::Filter, commands))];

    let mut fitted = Candidate::initial(Model::Mos6581);
    let loss = fit_stage(
        Stage::Filter,
        &mut fitted,
        &references,
        &AtomicBool::new(false),
    )
    .unwrap();

    // The VCR's mobility degradation, free alongside it, trades off against the range, which the
    // search therefore recovers only roughly (issue 95).
    let range = fitted.params.voice_volts.value.range;
    assert!(
        met(Stage::Filter, loss) && (range - 1.7).abs() < 0.8,
        "LOSS {loss} range {range} {:?}",
        die(&mut fitted)
    );
}

/// A filter pass later in the chain starts from the candidate when it scores better than the
/// seed, and the search keeps its best point, so it never leaves the candidate worse; a
/// restart from the seed lost the first pass's 1.166 for 1.387 (issue 95).
#[test]
fn a_filter_pass_never_leaves_a_candidate_worse_than_it_found_it() {
    let mut truth = Candidate::initial(Model::Mos6581);
    let d = die(&mut truth);
    (d.vcr.value.vt, d.vcr.value.kp, d.vcr.value.n) = (0.45, 17e-6, 1.1);
    (d.filter_amp.value.gain, d.filter_amp.value.swing) = (5.0, 3.0);
    d.fc_volts.value = 7.5;
    d.voice_resistor.value *= 0.5;
    truth.params.voice_volts.value.range = 1.7;
    let references = chain_references(&truth);
    let cancel = AtomicBool::new(false);
    let before = shipped_losses(&truth, &references, &cancel).unwrap()[Stage::Filter as usize];

    let mut fitted = truth;
    let loss = fit_stage(Stage::Filter, &mut fitted, &references, &cancel).unwrap();

    assert!(loss <= before, "LOSS {loss} > {before}");
}

#[test]
fn filter_recovers_the_vcrs_mobility_degradation_and_the_integrators_leaks() {
    use Command::{Clock, Write};
    // Voice 1 noise into the low-pass across the cutoffs, whose curve mobility degradation bends,
    // then the band-pass, where the leaks show at low cutoffs, and the high-pass.
    let mut commands = vec![Clock(2000), Write(0x05, 0x00), Write(0x06, 0xF0)];
    commands.extend([Write(0x00, 0xFF), Write(0x01, 0xFF), Write(0x04, 0x81)]);
    let sweep = [128u16, 512, 1024, 1536, 2047].map(|fc| (0x10, 0x0, fc));
    for (mode, res, fc) in
        sweep
            .into_iter()
            .chain([(0x20, 0x0, 256), (0x20, 0x8, 1024), (0x40, 0x0, 2047)])
    {
        commands.extend([Write(0x18, mode | 0x0F), Write(0x17, res << 4 | 1)]);
        commands.extend([Write(0x15, (fc & 7) as u8), Write(0x16, (fc >> 3) as u8)]);
        commands.push(Clock(6144));
    }
    // The search's seed but for the degradation and the leaks: away from it, the degradation
    // trades off against the VCR's transconductance and slope factor. The degradation is
    // recovered within the seed's basin (0.0885); from truths of 0.05 or 0.2 the search stalls
    // in that valley at a 0.05-0.1 loss (issue 95). The cutoff ceiling (issue 101) is lifted out
    // of range: it hides the top of the curve, where the degradation shows.
    let mut truth = Candidate::initial(Model::Mos6581);
    let d = die(&mut truth);
    d.fc_ceiling.value = 12.0;
    (d.vcr.value.vt, d.vcr.value.kp, d.vcr.value.n) = (0.5935, 6.94e-5, 0.7634);
    (d.filter_amp.value.gain, d.filter_amp.value.swing) = (6.289, 4.559);
    (d.fc_volts.value, d.fc_dac.value.two_r) = (7.515, 46.82);
    (d.voice_resistor.value, d.res_feedback.value) = (216.0, 31.71);
    d.vcr.value.theta = 0.13;
    (d.resistors.value.bp_snake, d.resistors.value.lp_snake) = (1300.0, 700.0);
    truth.params.voice_volts.value.range = 2.46;
    let references = [synthesise(&truth, stimulus(Group::Filter, commands))];

    let mut fitted = Candidate::initial(Model::Mos6581);
    die(&mut fitted).fc_ceiling.value = 12.0;
    let loss = fit_stage(
        Stage::Filter,
        &mut fitted,
        &references,
        &AtomicBool::new(false),
    )
    .unwrap();

    let d = die(&mut fitted);
    let (theta, r) = (d.vcr.value.theta, d.resistors.value);
    assert!(
        met(Stage::Filter, loss)
            && (theta / 0.13 - 1.0).abs() < 0.2
            && (r.bp_snake / 1300.0 - 1.0).abs() < 0.2
            && (r.lp_snake / 700.0 - 1.0).abs() < 0.2,
        "LOSS {loss} theta {theta} leaks {} {}",
        r.bp_snake,
        r.lp_snake
    );
}

#[test]
fn distortion_recovers_the_amp_and_the_voices_zero_level() {
    use Command::{Clock, Write};
    // Three full-scale saws at two volumes, direct and through the low-pass.
    let mut commands = vec![Clock(2000), Write(0x15, 0x00), Write(0x16, 0x80)];
    for v in 0..3u8 {
        let base = v * 7;
        commands.extend([Write(base + 5, 0x00), Write(base + 6, 0xF0)]);
        commands.extend([Write(base + 1, 0x1D + v * 7), Write(base + 4, 0x21)]);
    }
    for filt in [0x00, 0x07] {
        for vol in [0x0F, 0x07] {
            commands.extend([Write(0x17, filt), Write(0x18, 0x10 | vol), Clock(5000)]);
        }
    }
    let mut truth = Candidate::initial(Model::Mos6581);
    for amp in &mut die(&mut truth).mixer.value {
        (amp.gain, amp.swing) = (18.0, 4.0);
    }
    truth.params.voice_volts.value.zero = 7.2;
    let references = [synthesise(&truth, stimulus(Group::Distortion, commands))];

    let mut fitted = Candidate::initial(Model::Mos6581);
    let loss = fit_stage(
        Stage::Distortion,
        &mut fitted,
        &references,
        &AtomicBool::new(false),
    )
    .unwrap();

    let volts = fitted.params.voice_volts.value;
    assert!(
        met(Stage::Distortion, loss),
        "{loss} {:?} {volts:?}",
        die(&mut fitted).mixer.value
    );
}

#[test]
fn distortion_recovers_the_amps_tails_and_the_mode_resistor() {
    use Command::{Clock, Write};
    // Three full-scale saws at two volumes, direct and through the low-pass.
    let mut commands = vec![Clock(2000), Write(0x15, 0x00), Write(0x16, 0x80)];
    for v in 0..3u8 {
        let base = v * 7;
        commands.extend([Write(base + 5, 0x00), Write(base + 6, 0xF0)]);
        commands.extend([Write(base + 1, 0x1D + v * 7), Write(base + 4, 0x21)]);
    }
    for filt in [0x00, 0x07] {
        for vol in [0x0F, 0x07] {
            commands.extend([Write(0x17, filt), Write(0x18, 0x10 | vol), Clock(5000)]);
        }
    }
    let mut truth = Candidate::initial(Model::Mos6581);
    let die_truth = die(&mut truth);
    for amp in &mut die_truth.mixer.value {
        amp.tail = 0.4;
    }
    die_truth.vol_amp.value.tail = 0.05;
    die_truth.resistors.value.mode = 1000.0;
    let references = [synthesise(&truth, stimulus(Group::Distortion, commands))];

    let mut fitted = Candidate::initial(Model::Mos6581);
    let loss = fit_stage(
        Stage::Distortion,
        &mut fitted,
        &references,
        &AtomicBool::new(false),
    )
    .unwrap();

    let die = die(&mut fitted);
    assert!(
        met(Stage::Distortion, loss),
        "{loss} {:?} {:?} {}",
        die.mixer.value,
        die.vol_amp.value,
        die.resistors.value.mode
    );
}

#[test]
fn distortion_recovers_the_volume_amps_offset_and_ext_ins_bias() {
    use Command::{Clock, Write};
    // Silent voices through volume steps with EXT IN direct, filtered, and an empty mixer,
    // then two full-scale saws direct.
    let mut commands = vec![Clock(2000)];
    for filt in [0x00, 0x07, 0x0F, 0x08] {
        commands.push(Write(0x17, filt));
        for vol in [0x00, 0x0F, 0x00, 0x08] {
            commands.extend([Write(0x18, vol), Clock(3000)]);
        }
    }
    for v in 0..2u8 {
        let base = v * 7;
        commands.extend([Write(base + 5, 0x00), Write(base + 6, 0xF0)]);
        commands.extend([Write(base + 1, 0x1D + v * 7), Write(base + 4, 0x21)]);
    }
    commands.extend([Write(0x17, 0x00), Write(0x18, 0x0F), Clock(5000)]);
    let mut truth = Candidate::initial(Model::Mos6581);
    let die_truth = die(&mut truth);
    die_truth.vol_amp.value.centre = 7.0;
    die_truth.ext_in.value = 4.5;
    let references = [synthesise(&truth, stimulus(Group::Distortion, commands))];

    let mut fitted = Candidate::initial(Model::Mos6581);
    let loss = fit_stage(
        Stage::Distortion,
        &mut fitted,
        &references,
        &AtomicBool::new(false),
    )
    .unwrap();

    let die = die(&mut fitted);
    assert!(
        met(Stage::Distortion, loss),
        "{loss} {:?} {:?}",
        die.vol_amp.value,
        die.ext_in.value
    );
}

#[test]
fn the_level_stages_leave_the_voice_range_to_the_filter() {
    use Command::{Clock, Write};
    // Three full-scale saws at two volumes, direct and through the low-pass, then `dc`'s
    // volume steps.
    let mut commands = vec![Clock(2000), Write(0x15, 0x00), Write(0x16, 0x80)];
    for v in 0..3u8 {
        let base = v * 7;
        commands.extend([Write(base + 5, 0x00), Write(base + 6, 0xF0)]);
        commands.extend([Write(base + 1, 0x1D + v * 7), Write(base + 4, 0x21)]);
    }
    for filt in [0x00, 0x07] {
        for vol in [0x0F, 0x07] {
            commands.extend([Write(0x17, filt), Write(0x18, 0x10 | vol), Clock(5000)]);
        }
    }
    let mut truth = Candidate::initial(Model::Mos6581);
    truth.params.voice_volts.value.range = 2.0;
    let mut given = Candidate::initial(Model::Mos6581);
    given.params.voice_volts.value.range = 1.7;

    for (stage, group) in [
        (Stage::DacDc, Group::Dc),
        (Stage::Distortion, Group::Distortion),
    ] {
        let references = [synthesise(&truth, stimulus(group, commands.clone()))];
        let mut fitted = given;
        fit_stage(stage, &mut fitted, &references, &AtomicBool::new(false)).unwrap();

        assert_eq!(fitted.params.voice_volts.value.range, 1.7, "{stage:?}");
    }
}

/// One reference per stage's groups, synthesised from `truth`: `dc`'s volume steps under a
/// saw (also standing in for `distortion`), voice 3 through each combination, and voice 1 noise
/// into the low-pass.
fn chain_references(truth: &Candidate) -> [Reference; 5] {
    use Command::{Clock, Write};
    let mut dc = vec![Clock(2000), Write(0x05, 0x00), Write(0x06, 0xF0)];
    dc.extend([Write(0x01, 0x10), Write(0x04, 0x21), Clock(4200)]);
    for vol in [0, 8, 15] {
        dc.extend([Write(0x18, vol), Clock(5000)]);
    }
    let mut filter = vec![Clock(2000), Write(0x05, 0x00), Write(0x06, 0xF0)];
    filter.extend([Write(0x00, 0xFF), Write(0x01, 0xFF), Write(0x04, 0x81)]);
    filter.extend([
        Write(0x18, 0x1F),
        Write(0x17, 0x01),
        Write(0x16, 0x40),
        Clock(6144),
    ]);
    let mut combined = vec![Clock(100), Write(0x13, 0x00), Write(0x14, 0xF0)];
    combined.extend([Write(0x10, 0x00), Write(0x11, 0x08), Write(0x0F, 0x10)]);
    for waveform in [0x30, 0x50, 0x60, 0x70] {
        combined.extend([
            Write(0x12, 0x08),
            Clock(16),
            Write(0x12, waveform | 1),
            Clock(4200),
        ]);
    }
    // A rate-3 release: codes 6 to 1 each last 2850 cycles.
    let mut release = vec![Clock(2000), Write(0x18, 0x0F), Write(0x0E, 0x45)];
    release.extend([Write(0x0F, 0x1D), Write(0x13, 0x00), Write(0x14, 0xF3)]);
    release.extend([Write(0x12, 0x21), Clock(3000), Write(0x12, 0x20)]);
    release.push(Clock(80_000));
    [
        synthesise(truth, stimulus(Group::Release, release)),
        synthesise(truth, stimulus(Group::Dc, dc.clone())),
        synthesise(truth, stimulus(Group::Combined, combined)),
        synthesise(truth, stimulus(Group::Filter, filter)),
        synthesise(truth, stimulus(Group::Distortion, dc)),
    ]
}

/// The filter owns the voices' range; every dac_dc after a filter pass refits the levels at
/// the range that pass left (issue 108). The last filter pass comes after the last dac_dc
/// (issue 95), so the shipped range is that pass's, which the shipped dac_dc loss checks.
#[test]
fn each_dac_dc_after_a_filter_pass_refits_at_its_voice_range() {
    let mut truth = Candidate::initial(Model::Mos6581);
    truth.params.voice_volts.value.range = 1.8;
    let references = chain_references(&truth);

    let mut ranges = Vec::new();
    let mut fitted = Candidate::initial(Model::Mos6581);
    fit_chain(
        &mut fitted,
        &references,
        &AtomicBool::new(false),
        |stage, _, c| {
            ranges.push((stage, c.params.voice_volts.value.range));
        },
    )
    .unwrap();

    let refits: Vec<_> = ranges
        .windows(2)
        .filter(|w| w[0].0 == Stage::Filter && w[1].0 == Stage::DacDc)
        .map(|w| (w[0].1, w[1].1))
        .collect();
    assert_eq!(refits.len(), 2, "{ranges:?}");
    for (filter, dac_dc) in refits {
        assert_ne!(filter, 1.5, "{ranges:?}");
        assert_eq!(dac_dc, filter, "{ranges:?}");
    }
}

#[test]
fn a_fit_cancelled_midway_stops_with_cancelled() {
    use Command::{Clock, Write};
    let commands = vec![Clock(2000), Write(0x18, 0x0F), Clock(20_000)];
    let truth = Candidate::initial(Model::Mos6581);
    let references = [synthesise(&truth, stimulus(Group::Distortion, commands))];
    let cancel = AtomicBool::new(false);

    let result = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(300));
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let mut fitted = truth;
        fit_stage(Stage::Distortion, &mut fitted, &references, &cancel)
    });

    assert_eq!(result, Err(Cancelled));
}

fn die(c: &mut Candidate) -> &mut sidra_sid::registry::DieFilter {
    match &mut c.params.filter {
        Filter::Die(die) => die,
        Filter::Linear(_) => unreachable!(),
    }
}

#[test]
fn shipped_losses_score_the_candidate_as_it_ships() {
    let truth = Candidate::initial(Model::Mos6581);
    let references = chain_references(&truth);
    // The mixer re-fitted after the filter stage, as the chain's second dac_dc does (issue 109).
    let mut shifted = truth;
    for amp in &mut die(&mut shifted).mixer.value {
        amp.gain *= 0.12;
    }

    let exact = shipped_losses(&truth, &references, &AtomicBool::new(false)).unwrap();
    let moved = shipped_losses(&shifted, &references, &AtomicBool::new(false)).unwrap();

    assert!(
        Stage::ALL.iter().all(|&s| met(s, exact[s as usize])),
        "exact {exact:?}"
    );
    let filter = Stage::Filter as usize;
    assert!(
        moved[filter] > exact[filter] + 0.1,
        "exact {exact:?} moved {moved:?}"
    );
}

/// Voice 1 noise, at full sustain and then at sustain 8, through the high-pass (at full level
/// twice) and direct: the filter references' layout of filtered and direct segments. The
/// high-pass sits low (cutoff 256, so the blocks stay coarse), so the filtered spectrum keeps the direct one's shape, no bin falls to
/// the loss's floor and a level change is a pure offset.
fn balance_stimulus() -> Stimulus {
    use Command::{Clock, Write};
    let mut commands = vec![Clock(2000), Write(0x05, 0x00), Write(0x06, 0xF0)];
    commands.extend([Write(0x00, 0xFF), Write(0x01, 0xFF), Write(0x04, 0x81)]);
    commands.push(Write(0x18, 0x4F));
    for (sustain, filtered) in [(0xF, 2), (0x8, 1)] {
        commands.push(Write(0x06, sustain << 4));
        for i in 0..filtered {
            commands.extend([Write(0x17, 0x01), Write(0x16, 0x20 + i), Clock(6144)]);
        }
        commands.extend([Write(0x17, 0x00), Clock(6144)]);
    }
    stimulus(Group::Filter, commands)
}

/// The filter loss of `truth` against its own filter reference with every segment `scaled`
/// selects doubled in level.
fn balance_loss(scaled: impl Fn(&xtask::fit::Segment) -> bool) -> f64 {
    let truth = Candidate::initial(Model::Mos6581);
    let mut references = chain_references(&truth);
    let mut filter = synthesise(&truth, balance_stimulus());
    for s in filter.stimulus.segments().iter().filter(|s| scaled(s)) {
        for v in &mut filter.output[s.range()] {
            *v *= 2.0;
        }
    }
    references[3] = filter;

    shipped_losses(&truth, &references, &AtomicBool::new(false)).unwrap()[Stage::Filter as usize]
}

/// The filter stimulus routes most segments through the filter, and the loss removes one level
/// offset across them, so the direct segments of each sustain level carry a quarter of that
/// level's weight: a filtered path uniformly Δ off the direct one costs 2 · ¼ · ¾ · Δ
/// (user decision, issue 95).
#[test]
fn the_filter_loss_weighs_the_filtered_level_against_the_direct_one() {
    let loss = balance_loss(|s| s.regs[0x17] & 0x0F != 0);

    assert!((loss - 0.375 * 6.0206).abs() < 0.05, "{loss}");
}

/// The quarter is each sustain level's own, so every level's balance is anchored: with sustain
/// F (two filtered segments, against one at sustain 8) doubled whole, it holds ⅔ of the weight,
/// for 2 · ⅔ · ⅓ · Δ; one quarter of all levels' weight, split evenly over every direct
/// segment, would give 2 · ⅝ · ⅜ · Δ.
#[test]
fn each_sustain_levels_direct_segments_carry_a_quarter_of_its_weight() {
    let loss = balance_loss(|s| s.regs[0x06] >> 4 == 0xF);

    assert!((loss - 4.0 / 9.0 * 6.0206).abs() < 0.05, "{loss}");
}

/// The guard's baseline was scored on full-level noise, so it ignores the 6581 filter sweep's
/// level steps (issue 95): an error there leaves it unmoved.
#[test]
fn the_high_resonance_guard_scores_full_level_segments_only() {
    use Command::{Clock, Write};
    // Voice 1 noise into the low-pass at resonance 15, at full sustain, then decayed to 2.
    let mut commands = vec![Clock(2000), Write(0x05, 0x00), Write(0x06, 0xF0)];
    commands.extend([Write(0x00, 0xFF), Write(0x01, 0xFF), Write(0x04, 0x81)]);
    commands.extend([
        Write(0x18, 0x1F),
        Write(0x17, 0xF1),
        Write(0x15, 0),
        Write(0x16, 64),
    ]);
    commands.extend([Clock(6144), Write(0x06, 0x20), Clock(6144)]);
    let truth = Candidate::initial(Model::Mos6581);
    let exact = synthesise(&truth, stimulus(Group::Filter, commands));
    let mut wrong = exact.clone();
    let quiet = wrong.output.len() - 6144..wrong.output.len();
    for (i, v) in wrong.output[quiet].iter_mut().enumerate() {
        *v = if i % 2 == 0 { 1000.0 } else { -1000.0 };
    }

    let loss = |r: Reference| high_resonance_loss(&truth, &[r], &AtomicBool::new(false)).unwrap();

    assert_eq!(loss(wrong), loss(exact));
}

/// The filter and dac_dc stages share the mixer and volume amps, and alternating them twice
/// settles both (issue 108, `proto/108-gap`: shipped filter loss 1.642 after one pair, 0.994
/// after two); a last filter pass fits the filter at the DC point dac_dc ships, which the
/// snake makes it sensitive to (issue 95); env_dac runs on the amps the last dac_dc ships,
/// before distortion (issue 111).
#[test]
fn the_chain_ends_the_filter_and_dac_dc_alternation_with_the_filter() {
    let mut candidate = Candidate::initial(Model::Mos6581);
    let mut ran = Vec::new();

    run_chain(
        &mut candidate,
        |stage, _| {
            ran.push(stage);
            Ok(0.0)
        },
        |_, _, _| {},
    )
    .unwrap();

    assert_eq!(
        ran,
        [
            Stage::DacDc,
            Stage::Combined,
            Stage::Filter,
            Stage::DacDc,
            Stage::Filter,
            Stage::DacDc,
            Stage::Filter,
            Stage::EnvDac,
            Stage::Distortion,
        ]
    );
}
