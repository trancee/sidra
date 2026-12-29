//! Register-level fit stimuli (issue 17): synthetic probes only, never tune audio.

use sidra_sid::Model;

/// PAL and NTSC φ2 rates, in Hz.
pub const PAL: u32 = 985_248;
pub const NTSC: u32 = 1_022_730;

/// A stimulus group; each feeds one fit stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Waveform and envelope DAC staircases.
    Dac,
    /// `$D418` volume steps with silent voices.
    Dc,
    /// OSC3 scans of the combined waveforms and noise.
    Combined,
    /// Noise into LP/BP/HP across FC × resonance.
    Filter,
    /// 1–3 full-scale voices across volume steps, unfiltered and filtered, and static levels
    /// across routings.
    Distortion,
    /// A saw through slow releases down to envelope 0.
    Release,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Dac,
        Group::Dc,
        Group::Combined,
        Group::Filter,
        Group::Distortion,
        Group::Release,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Group::Dac => "dac",
            Group::Dc => "dc",
            Group::Combined => "combined",
            Group::Filter => "filter",
            Group::Distortion => "distortion",
            Group::Release => "release",
        }
    }
}

/// One harness command: a register write or a run of φ2 cycles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Write(u8, u8),
    Clock(u32),
}

/// One group's command stream for a model at a clock rate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stimulus {
    pub group: Group,
    pub model: Model,
    pub clock: u32,
    pub commands: Vec<Command>,
}

impl Stimulus {
    /// The harness's stdin form: `w <reg> <val>` and `c <cycles>` lines, registers in hex.
    pub fn text(&self) -> String {
        self.commands
            .iter()
            .map(|c| match *c {
                Command::Write(reg, value) => format!("w {reg:02x} {value:02x}\n"),
                Command::Clock(cycles) => format!("c {cycles}\n"),
            })
            .collect()
    }

    /// One segment per `Clock` command, with the registers written before it. The first is
    /// the settle period every stimulus opens with; losses skip it.
    pub fn segments(&self) -> Vec<Segment> {
        let mut regs = [0u8; 0x19];
        let mut start = 0;
        let mut out = Vec::new();
        for command in &self.commands {
            match *command {
                Command::Write(reg, value) => regs[usize::from(reg)] = value,
                Command::Clock(n) => {
                    let len = n as usize;
                    out.push(Segment { start, len, regs });
                    start += len;
                }
            }
        }
        out
    }

    /// The φ2 cycles the stimulus runs for, one captured sample each.
    pub fn cycles(&self) -> u64 {
        self.commands
            .iter()
            .map(|c| match *c {
                Command::Clock(n) => u64::from(n),
                Command::Write(..) => 0,
            })
            .sum()
    }
}

/// A run of samples under one register state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub start: usize,
    pub len: usize,
    /// `$D400`–`$D418` as last written.
    pub regs: [u8; 0x19],
}

impl Segment {
    pub fn range(&self) -> std::ops::Range<usize> {
        self.start..self.start + self.len
    }
}

/// The idle period every stimulus opens with, so the oracle's start-up transients and output
/// high-pass settle before anything is measured.
pub const SETTLE_MS: u32 = 1000;

const FREQ_LO: u8 = 0x00;
const FREQ_HI: u8 = 0x01;
const PW_LO: u8 = 0x02;
const PW_HI: u8 = 0x03;
const CONTROL: u8 = 0x04;
const AD: u8 = 0x05;
const SR: u8 = 0x06;
/// Voice `n`'s (0-based) register offset.
const fn voice(n: u8) -> u8 {
    n * 7
}
const FC_LO: u8 = 0x15;
const FC_HI: u8 = 0x16;
const RES_FILT: u8 = 0x17;
const MODE_VOL: u8 = 0x18;

const GATE: u8 = 0x01;
const TEST: u8 = 0x08;
const TRIANGLE: u8 = 0x10;
const SAWTOOTH: u8 = 0x20;
const PULSE: u8 = 0x40;
const NOISE: u8 = 0x80;

struct Builder {
    clock: u32,
    commands: Vec<Command>,
}

impl Builder {
    fn w(&mut self, reg: u8, value: u8) -> &mut Self {
        self.commands.push(Command::Write(reg, value));
        self
    }

    fn c(&mut self, cycles: u32) -> &mut Self {
        self.commands.push(Command::Clock(cycles));
        self
    }

    /// Runs `ms` milliseconds at the stimulus clock.
    fn ms(&mut self, ms: u32) -> &mut Self {
        let cycles = u64::from(self.clock) * u64::from(ms) / 1000;
        self.c(u32::try_from(cycles).unwrap_or(u32::MAX))
    }

    fn freq(&mut self, v: u8, freq: u16) -> &mut Self {
        let [hi, lo] = freq.to_be_bytes();
        self.w(voice(v) + FREQ_LO, lo).w(voice(v) + FREQ_HI, hi)
    }

    fn pw(&mut self, v: u8, pw: u16) -> &mut Self {
        let [hi, lo] = pw.to_be_bytes();
        self.w(voice(v) + PW_LO, lo).w(voice(v) + PW_HI, hi)
    }

    /// Envelope at full sustain with no attack: AD 0, SR F0.
    fn sustain(&mut self, v: u8) -> &mut Self {
        self.w(voice(v) + AD, 0x00).w(voice(v) + SR, 0xF0)
    }

    fn fc(&mut self, fc: u16) -> &mut Self {
        self.w(FC_LO, (fc & 7) as u8).w(FC_HI, (fc >> 3) as u8)
    }
}

/// Every group's stimulus for `model` at `clock` Hz, in `Group::ALL` order.
pub fn stimuli(model: Model, clock: u32) -> Vec<Stimulus> {
    Group::ALL
        .iter()
        .map(|&group| {
            let mut b = Builder {
                clock,
                commands: Vec::new(),
            };
            b.ms(SETTLE_MS);
            match group {
                Group::Dac => dac(&mut b),
                Group::Dc => dc(&mut b),
                Group::Combined => combined(&mut b),
                Group::Filter => filter(&mut b, model),
                Group::Distortion => distortion(&mut b),
                Group::Release => release(&mut b),
            }
            Stimulus {
                group,
                model,
                clock,
                commands: b.commands,
            }
        })
        .collect()
}

/// A slow sawtooth ramps the waveform DAC through every code at full envelope; then a fixed
/// full-scale pulse walks the envelope DAC up through a slow attack and down through a slow
/// release.
fn dac(b: &mut Builder) {
    b.w(MODE_VOL, 0x0F).sustain(0).freq(0, 0x0040);
    b.w(CONTROL, SAWTOOTH | GATE).ms(270);
    b.w(CONTROL, TEST).freq(0, 0).pw(0, 0).ms(20);
    b.w(AD, 0x80).w(SR, 0xF8).w(CONTROL, PULSE | GATE).ms(150);
    b.w(CONTROL, PULSE).ms(450);
}

/// Every `$D418` volume with silent voices, unfiltered.
fn dc(b: &mut Builder) {
    for vol in 0..16 {
        b.w(MODE_VOL, vol).ms(20);
    }
}

/// Voice 3 from a reset accumulator through one full period of each waveform at three
/// frequencies, so OSC3 sees every phase.
fn combined(b: &mut Builder) {
    b.w(MODE_VOL, 0x0F).sustain(2).pw(2, 0x0800);
    for waveform in [
        TRIANGLE | SAWTOOTH,
        TRIANGLE | PULSE,
        SAWTOOTH | PULSE,
        TRIANGLE | SAWTOOTH | PULSE,
        NOISE,
    ] {
        for freq in [0x0100u16, 0x1000, 0x4000] {
            let period = (1u32 << 24) / u32::from(freq);
            b.w(voice(2) + CONTROL, TEST).c(16).freq(2, freq);
            b.w(voice(2) + CONTROL, waveform | GATE).c(period + 1000);
        }
    }
}

/// Cutoffs under this hold `LOW_FC_MS`: the 2048-cycle log-PSD's first bin (≈481 Hz) lies
/// above their resonance peaks, so the loss reads them with 8192-cycle segments (issue 108).
pub const LOW_FC: u16 = 256;
/// Long enough for about four averaged 8192-cycle segments past the loss's transient.
const LOW_FC_MS: u32 = 40;

/// Voice 1 noise into each filter mode across FC 0–2047 (steps of 128, plus 2047) and every
/// resonance, 10 ms per setting (`LOW_FC_MS` under `LOW_FC`); then the same with the silent voices 2 and 3 filtered too,
/// whose DC the integrators must sink (issue 100), into LP and BP at three cutoffs. On the 6581,
/// voice 1 then decays to each of `LEVELS` and sweeps LP and BP across `LEVEL_RES` and
/// `LEVEL_FC`: its snakes lift the cutoff with the signal level (issue 95). The 6581 also
/// plays voice 1 direct at full level and after each level's sweeps.
fn filter(b: &mut Builder, model: Model) {
    b.sustain(0).freq(0, 0xFFFF).w(CONTROL, NOISE | GATE);
    for mode in [0x10, 0x20, 0x40] {
        b.w(MODE_VOL, mode | 0x0F);
        for res in 0..16u8 {
            b.w(RES_FILT, res << 4 | 0x01);
            for fc in (0..2048).step_by(128).chain([2047]) {
                b.fc(fc).ms(if fc < LOW_FC { LOW_FC_MS } else { 10 });
            }
        }
    }
    for mode in [0x10, 0x20] {
        b.w(MODE_VOL, mode | 0x0F);
        for res in 0..16u8 {
            b.w(RES_FILT, res << 4 | 0x07);
            for fc in [256, 1024, 1792] {
                b.fc(fc).ms(20);
            }
        }
    }
    if model == Model::Mos6581 {
        direct(b);
        for level in LEVELS {
            b.w(SR, level << 4);
            for mode in [0x10, 0x20] {
                b.w(MODE_VOL, mode | 0x0F);
                for res in LEVEL_RES {
                    b.w(RES_FILT, res << 4 | 0x01);
                    for fc in LEVEL_FC {
                        b.fc(fc).ms(if fc < LOW_FC { LOW_FC_MS } else { 20 });
                    }
                }
            }
            direct(b);
        }
    }
}

/// Voice 1 straight to the mixer for 20 ms, at a cutoff the loss reads with coarse segments:
/// the level the filtered one is held against (issue 95).
fn direct(b: &mut Builder) {
    b.w(MODE_VOL, 0x1F).w(RES_FILT, 0x00).fc(1024).ms(20);
}

/// The sustain levels, falling, the 6581's filter sweep repeats at: below 2 the oracle's output
/// sits at its floor (issue 95).
const LEVELS: [u8; 2] = [0x8, 0x2];
/// The resonances and cutoffs of the level sweep, where the snakes move the cutoff most.
const LEVEL_RES: [u8; 4] = [0, 8, 12, 15];
const LEVEL_FC: [u16; 8] = [64, 128, 256, 384, 512, 768, 1024, 1536];

/// One to three full-scale sawtooth voices at each volume step, direct and through the
/// low-pass at mid FC; then the mixer's and volume amp's DC structure (issue 90).
fn distortion(b: &mut Builder) {
    b.fc(1024);
    for v in 0..3 {
        b.sustain(v);
    }
    for filt in [0x00, 0x07] {
        b.w(RES_FILT, filt);
        for voices in 1..=3 {
            for v in 0..3 {
                b.freq(v, 0x1D00 + u16::from(v) * 0x0700);
                let control = if v < voices { SAWTOOTH | GATE } else { 0 };
                b.w(voice(v) + CONTROL, control);
            }
            for vol in [0x0F, 0x0B, 0x07, 0x03] {
                b.w(MODE_VOL, 0x10 | vol).ms(20);
            }
        }
    }
    dc_structure(b);
}

/// A 440 Hz sawtooth on voice 3, gated at full sustain, then through a release at rate $A down
/// to envelope 0 and held there, at volume 15 and 7: the envelope DAC's level per code, and
/// the waveform it leaks at code 0 (issue 111).
fn release(b: &mut Builder) {
    b.w(voice(2) + AD, 0x00)
        .w(voice(2) + SR, 0xFA)
        .freq(2, 0x1D45);
    for vol in [0x0F, 0x07] {
        b.w(MODE_VOL, vol);
        b.w(voice(2) + CONTROL, SAWTOOTH | GATE).ms(300);
        b.w(voice(2) + CONTROL, SAWTOOTH).ms(7000);
    }
}

/// Zero to three voices at a static full level (pulse at PW 0) under direct, low-pass,
/// mode-off, 3OFF and volume-7 routings; then volume steps with silent voices and EXT IN
/// direct, filtered, and down to an empty mixer.
fn dc_structure(b: &mut Builder) {
    for v in 0..3 {
        b.freq(v, 0).pw(v, 0);
    }
    for full in 0..=3 {
        for v in 0..3 {
            b.w(voice(v) + CONTROL, if v < full { PULSE | GATE } else { 0 });
        }
        for (filt, mode) in [
            (0x00, 0x1F),
            (0x07, 0x1F),
            (0x07, 0x0F),
            (0x00, 0x9F),
            (0x01, 0x0F),
            (0x00, 0x1F),
            (0x07, 0x1F),
            (0x00, 0x17),
            (0x07, 0x17),
        ] {
            b.w(RES_FILT, filt).w(MODE_VOL, mode).ms(50);
        }
    }
    for v in 0..3 {
        b.w(voice(v) + CONTROL, 0);
    }
    for filt in [0x07, 0x00, 0x0F, 0x08] {
        b.w(RES_FILT, filt);
        for vol in [0x00, 0x0F, 0x00, 0x08, 0x00, 0x0F] {
            b.w(MODE_VOL, vol).ms(50);
        }
    }
}
