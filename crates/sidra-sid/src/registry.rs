//! Parameter registry: per-model constants, each tagged with its provenance and source.

use alloc::vec;
use alloc::vec::Vec;

use crate::params::fitted;
use crate::{BoardKind, Model};

/// Where a parameter's value comes from (spec §3.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance {
    /// Read off die photographs or schematics.
    Die,
    /// Measured on real hardware by this project.
    Measured,
    /// A hardware figure quoted in published documentation.
    Documented,
    /// Fitted black-box against a reference oracle.
    Fitted,
    /// A stand-in until a measurement or fit replaces it.
    Placeholder,
}

/// One registry value with its provenance and citation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Param<T> {
    pub value: T,
    pub provenance: Provenance,
    pub source: &'static str,
}

/// One registry value's name, provenance and citation, for listing (spec §3.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: &'static str,
    pub provenance: Provenance,
    pub source: &'static str,
}

impl<T: Copy> Param<T> {
    /// This fitted value if its stage met its target (`Fitted`), else `prefit`: a missed
    /// stage's best guess never displaces a documented or placeholder value.
    pub const fn fitted_or(self, prefit: Self) -> Self {
        match self.provenance {
            Provenance::Fitted => self,
            _ => prefit,
        }
    }
}

impl<T> Param<T> {
    const fn entry(&self, name: &'static str) -> Entry {
        Entry {
            name,
            provenance: self.provenance,
            source: self.source,
        }
    }
}

/// Neighbour-bit pull-down in a combined waveform. A 1-bit of the AND drops to 0 when the summed
/// pull of the 0-bits around it reaches its threshold. The bit lines are laid out uniformly, so a
/// 0-bit's pull depends only on its signed distance: the bit-line drive is asymmetric, and the
/// profile on each side is measured rather than assumed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulldown {
    /// `above[d − 1]` is the pull of a 0-bit `d` places higher.
    pub above: [f64; 11],
    /// `below[d − 1]` is the pull of a 0-bit `d` places lower.
    pub below: [f64; 11],
    /// Bit `i`'s threshold is `threshold + slope · i`.
    pub threshold: f64,
    pub slope: f64,
}

/// Pull-down per waveform combination; the selector lines interconnect only when the pulse,
/// or the saw and triangle together, are selected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Combined {
    pub saw_tri: Param<Pulldown>,
    pub pulse_tri: Param<Pulldown>,
    pub pulse_saw: Param<Pulldown>,
    pub pulse_saw_tri: Param<Pulldown>,
}

/// A plain AND until M5's fit sets the pull-down.
const AND_ONLY: Param<Pulldown> = Param {
    value: Pulldown {
        above: [0.0; 11],
        below: [0.0; 11],
        threshold: 1.0,
        slope: 0.0,
    },
    provenance: Provenance::Placeholder,
    source: "plain AND until fitted (M5); no licence-clean sample set exists",
};

const COMBINED_AND_ONLY: Combined = Combined {
    saw_tri: AND_ONLY,
    pulse_tri: AND_ONLY,
    pulse_saw: AND_ONLY,
    pulse_saw_tri: AND_ONLY,
};

/// The 6581's pull-downs: each fitted one once the combined stage meets its target.
const COMBINED_6581: Combined = Combined {
    saw_tri: fitted::COMBINED.saw_tri.fitted_or(AND_ONLY),
    pulse_tri: fitted::COMBINED.pulse_tri.fitted_or(AND_ONLY),
    pulse_saw: fitted::COMBINED.pulse_saw.fitted_or(AND_ONLY),
    pulse_saw_tri: fitted::COMBINED.pulse_saw_tri.fitted_or(AND_ONLY),
};

/// An R/2R resistor ladder DAC. `two_r` includes the bit driver's output resistance; an
/// unterminated ladder has no 2R leg to ground at its LSB end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladder {
    pub r: f64,
    pub two_r: f64,
    pub terminated: bool,
}

/// The waveform (12-bit) and envelope (8-bit) DACs of a voice. `env_leak` is the fraction of
/// the waveform the envelope DAC passes at code 0: its level is `leak + (1 − leak) · ladder`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dac {
    pub wave: Param<Ladder>,
    pub env: Param<Ladder>,
    pub env_leak: Param<f64>,
}

/// The 6581's envelope DAC as on the die, in kΩ; 2R = leg + mean driver resistance
/// (282.98 Ω wave, 308.28 Ω zero).
pub const ENV_DAC_6581_DIE: Param<Ladder> = Param {
    value: Ladder {
        r: 18.82,
        two_r: 37.73 + 0.29563,
        terminated: false,
    },
    provenance: Provenance::Die,
    source: "SID_schematics wiki, 6581 analog schematic (6581R2 die): R/2.02R, LSB end open",
};

/// The 6581's envelope DAC leak before the env_dac stage fits it.
pub const ENV_LEAK_6581_PREFIT: Param<f64> = Param {
    value: 0.0,
    provenance: Provenance::Placeholder,
    source: "a tight envelope DAC until the env_dac stage fits the leak (issue 111)",
};

/// A voice's output in volts: `zero + range · (wave − zero level) · envelope`, from the DAC
/// tables' normalised levels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceVolts {
    pub zero: f64,
    pub range: f64,
}

/// The NMOS inverter op-amp, `centre − swing · tanh(gain · (v − centre) / swing) − tail · (v − centre)`,
/// in volts. Past the knee its driver leaves saturation for the triode region, whose finite
/// slope is `tail`: a saturated amp still follows its input, weakly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Amp {
    pub centre: f64,
    pub gain: f64,
    pub swing: f64,
    pub tail: f64,
}

/// The integrators' voltage-controlled resistor, an EKV-model NMOS transistor: threshold `vt`
/// (V), transconductance `kp` (A/V²), slope factor `n`, thermal voltage `ut` (V) and mobility
/// degradation `theta` (1/V), which divides its current by `1 + theta·Vov`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vcr {
    pub vt: f64,
    pub kp: f64,
    pub n: f64,
    pub ut: f64,
    pub theta: f64,
}

/// The 6581 filter's resistors, in kΩ. Gate dividers are (to FC, to the integrator input);
/// `res` and `vol` are indexed by register bit (RES0–RES3, VOL0–VOL3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resistors {
    pub hp_feedback: f64,
    pub hp_lp: f64,
    pub hp_res: f64,
    pub bp_snake: f64,
    pub lp_snake: f64,
    pub bp_gate: (f64, f64),
    pub lp_gate: (f64, f64),
    pub res: [f64; 4],
    pub direct: f64,
    pub mode: f64,
    pub mix_feedback: f64,
    pub vol: [f64; 4],
    pub vol_feedback: f64,
}

/// The mixer's input counts, 0 to its four direct inputs plus three modes.
pub const MIXER_INPUTS: usize = 8;

/// The input count whose mixer curve the dac and dc stimuli fit, all four inputs direct, and on
/// which the filter amp, the same op-amp design, centres.
pub const MIXER_REFERENCE: usize = 4;

/// The 6581's die-structured filter, mixer and volume amp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DieFilter {
    /// The mixer amp by its connected-input count, the direct inputs and the selected modes
    /// (0–7): the mixer's transfer moves with its input count, more than the inputs' resistors
    /// give (issue 93).
    pub mixer: Param<[Amp; MIXER_INPUTS]>,
    /// The volume amp: a separate inverter, self-biased apart from the mixer's.
    pub vol_amp: Param<Amp>,
    /// EXT IN's DC bias, in volts.
    pub ext_in: Param<f64>,
    /// The resonance amp, the HP summer and the integrators.
    pub filter_amp: Param<Amp>,
    pub vcr: Param<Vcr>,
    /// Integrator capacitors, in farads.
    pub cap: Param<f64>,
    /// The cutoff DAC, MSB tied high, driven between 0 V and `fc_volts`.
    pub fc_dac: Param<Ladder>,
    pub fc_volts: Param<f64>,
    /// The highest VCR gate drive the cutoff DAC reaches, in volts: the cutoff flattens at the
    /// top of its range (issue 101).
    pub fc_ceiling: Param<f64>,
    /// A filtered voice's input resistor to the HP summer, in kΩ.
    pub voice_resistor: Param<f64>,
    /// The resonance amp's feedback resistor, in kΩ.
    pub res_feedback: Param<f64>,
    /// The HP summer's and resonance amp's response time, in seconds: a first-order lag for the
    /// op-amps' finite bandwidth, which lifts the resonance at high cutoffs (issue 102).
    pub opamp_tau: Param<f64>,
    /// The HP summer's resonance conductance grows by `1 + res_slope·fc/2047` (issue 102).
    pub res_slope: Param<f64>,
    /// How far the integrators' snake transistors pinch off above the filter amp's centre, in
    /// volts: their conductance grows with the signal's swing (issue 95).
    pub snake_pinch: Param<f64>,
    pub resistors: Param<Resistors>,
}

/// An ideal linear state-variable filter: cutoff (Hz) and Q interpolated linearly over FC and
/// RES, around output DC `centre` (V).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Svf {
    pub cutoff: (f64, f64),
    pub q: (f64, f64),
    pub centre: f64,
}

/// A model's filter, mixer and volume stage.
// Registry values are `const` and `Copy`, so the die variant can't be boxed.
#[expect(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    Die(DieFilter),
    Linear(Param<Svf>),
}

/// The digital-part parameters of one SID model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// φ2 cycles the test bit must be held before the noise LFSR's cells float to all ones.
    pub noise_settle: Param<u32>,
    /// φ2 cycles a waveform-0 output holds its last value before fading to 0.
    pub waveform0_fade: Param<u32>,
    /// φ2 cycles the value left on the data bus survives before reading back as 0.
    pub bus_fade: Param<u32>,
    /// φ2 cycles from a prescaler match to a step that bypasses the exponential divider: every
    /// attack step, and decay and release steps at divider period 1.
    pub attack_step_delay: Param<u8>,
    /// φ2 cycles from a prescaler match to a decay or release step through the exponential
    /// divider (period above 1).
    pub divider_step_delay: Param<u8>,
    /// φ2 cycles from gate on during which the rate before the edge still selects the
    /// prescaler period and the step kind; the next cycle compares against the decay period.
    pub gate_on_rate_hold: Param<u8>,
    /// φ2 cycles from gate off during which the rate before the edge still applies.
    pub gate_off_rate_hold: Param<u8>,
    pub combined: Combined,
    pub dac: Dac,
    /// The waveform DAC input code whose level a voice at envelope 0 outputs.
    pub voice_dc: Param<u16>,
    pub voice_volts: Param<VoiceVolts>,
    pub filter: Filter,
}

const VOICE_VOLTS: Param<VoiceVolts> = Param {
    value: VoiceVolts {
        zero: 5.0,
        range: 1.5,
    },
    provenance: Provenance::Documented,
    source: "VICE testprogs SID/zerolevel README: a voice spans ~1.5 V above a ~5 V zero",
};

/// kΩ; the 6581R2 polygon (the schematic's author notes the values may contain errors).
const DIE_6581: &str = "SID_schematics wiki, 6581 filter schematic (6581R2 die)";

/// ~3 s at the PAL φ2 rate (985,248 Hz); the README doesn't name the model.
const WAVEFORM0_FADE: Param<u32> = Param {
    value: 2_955_744,
    provenance: Provenance::Documented,
    source: "VICE testprogs SID/osc3-wave0 README: OSC3 reads $00 ~3 s after waveform 0",
};

/// Steps that bypass the exponential divider land two cycles after the match.
const ATTACK_STEP_DELAY: Param<u8> = Param {
    value: 2,
    provenance: Provenance::Fitted,
    source: "fitted to VICE testprogs r46460 SID/env_test (env_test_ra_0000, env_test_ar_2)",
};

/// The exponential divider adds a pipeline cycle to the steps it gates.
const DIVIDER_STEP_DELAY: Param<u8> = Param {
    value: 3,
    provenance: Provenance::Fitted,
    source: "fitted to VICE testprogs r46460 SID/env_test (env_test_ar_3, env_test_adra_1)",
};

const GATE_ON_RATE_HOLD: Param<u8> = Param {
    value: 2,
    provenance: Provenance::Fitted,
    source: "fitted to VICE testprogs r46460 SID/env_test (env_test_ra_0100, env_test_ra_ff00)",
};

const GATE_OFF_RATE_HOLD: Param<u8> = Param {
    value: 2,
    provenance: Provenance::Fitted,
    source: "fitted to VICE testprogs r46460 SID/env_test (env_test_ar_1, env_test_ar_3)",
};

/// The 6581's die filter, shared with the filter's in-crate unit tests.
/// The MSB VOL leg, in kΩ, of a binary ladder with the die legs' total conductance.
const VOL_MSB_LEG: f64 = 99.001_771_496_837_29;

const MIXER: Param<[Amp; MIXER_INPUTS]> = fitted::MIXER.fitted_or(DIE_6581_PREFIT.mixer);
const MIXER_AMP: Param<Amp> = Param {
    value: MIXER.value[MIXER_REFERENCE],
    provenance: MIXER.provenance,
    source: MIXER.source,
};

pub(crate) const DIE_6581_FILTER: DieFilter = DieFilter {
    mixer: MIXER,
    vol_amp: fitted::VOL_AMP.fitted_or(MIXER_AMP),
    ext_in: fitted::EXT_IN.fitted_or(DIE_6581_PREFIT.ext_in),
    // The filter stage's best fit, met or missed: its stimuli cover the filtered voices' DC at
    // every resonance, which the pre-fit values latch silent under (issues 98, 100). Its amp
    // centres on the reference mixer curve, the same op-amp design, as the fit ties it.
    filter_amp: Param {
        value: Amp {
            centre: MIXER_AMP.value.centre,
            ..fitted::FILTER_AMP.value
        },
        ..fitted::FILTER_AMP
    },
    vcr: fitted::VCR,
    fc_dac: fitted::FC_DAC,
    fc_volts: fitted::FC_VOLTS,
    fc_ceiling: DIE_6581_PREFIT.fc_ceiling,
    voice_resistor: fitted::VOICE_RESISTOR,
    res_feedback: fitted::RES_FEEDBACK,
    opamp_tau: DIE_6581_PREFIT.opamp_tau,
    res_slope: DIE_6581_PREFIT.res_slope,
    snake_pinch: DIE_6581_PREFIT.snake_pinch,
    // The die's resistors, but the integrators' snakes from the filter stage and the filtered
    // path's level into the mixer once distortion fits it.
    resistors: Param {
        value: Resistors {
            bp_snake: fitted::BP_SNAKE.value,
            lp_snake: fitted::LP_SNAKE.value,
            mode: fitted::MODE_RESISTOR
                .fitted_or(Param {
                    value: DIE_6581_PREFIT.resistors.value.mode,
                    provenance: DIE_6581_PREFIT.resistors.provenance,
                    source: DIE_6581_PREFIT.resistors.source,
                })
                .value,
            ..DIE_6581_PREFIT.resistors.value
        },
        ..DIE_6581_PREFIT.resistors
    },
    ..DIE_6581_PREFIT
};

/// The 6581's die filter before the fit: the documented, die and placeholder values the fit
/// starts from.
pub const DIE_6581_PREFIT: DieFilter = DieFilter {
    mixer: Param {
        value: [Amp {
            centre: 6.0,
            gain: 20.0,
            swing: 4.5,
            tail: 0.0,
        }; MIXER_INPUTS],
        provenance: Provenance::Placeholder,
        source: "centre: the schematic's ~6 V audio DC; gain and swing until fitted (M5)",
    },
    filter_amp: Param {
        value: Amp {
            centre: 6.0,
            gain: 20.0,
            swing: 4.5,
            tail: 0.0,
        },
        provenance: Provenance::Placeholder,
        source: "the mixer amp's pre-fit values until fitted (M5)",
    },
    vol_amp: Param {
        value: Amp {
            centre: 6.0,
            gain: 20.0,
            swing: 4.5,
            tail: 0.0,
        },
        provenance: Provenance::Placeholder,
        source: "the mixer amp's pre-fit values until fitted (issue 90)",
    },
    ext_in: Param {
        value: 6.0,
        provenance: Provenance::Placeholder,
        source: "the amps' ~6 V centre until fitted (issue 90)",
    },
    vcr: Param {
        value: Vcr {
            vt: 0.5,
            kp: 15e-6,
            n: 1.0,
            ut: 0.026,
            theta: 0.0,
        },
        provenance: Provenance::Placeholder,
        source: "tuned for a ~400 Hz-8.5 kHz cutoff span until fitted (M5)",
    },
    cap: Param {
        value: 470e-12,
        provenance: Provenance::Documented,
        source: "SID_schematics wiki, 6581 filter schematic: C64 470 pF (datasheet 2200 pF)",
    },
    // 2R = leg + ~344 Ω driver; the LSB end is open like the voice DACs'.
    fc_dac: Param {
        value: Ladder {
            r: 21.78,
            two_r: 40.571 + 0.344,
            terminated: false,
        },
        provenance: Provenance::Die,
        source: DIE_6581,
    },
    fc_volts: Param {
        value: 12.0,
        provenance: Provenance::Documented,
        source: "the 6581's 12 V VDD supply, which the FC DAC's drivers swing to",
    },
    fc_ceiling: Param {
        value: 6.0,
        provenance: Provenance::Placeholder,
        source: "issue 101's prototype: reSIDfp's 6581 cutoff flattens above fc 1792; fixed, a joint fit traded it against θ",
    },
    voice_resistor: Param {
        value: 328.79,
        provenance: Provenance::Die,
        source: DIE_6581,
    },
    res_feedback: Param {
        value: 38.667,
        provenance: Provenance::Die,
        source: DIE_6581,
    },
    opamp_tau: Param {
        value: 1.5e-6,
        provenance: Provenance::Placeholder,
        source: "issue 102: reSIDfp's 6581 resonance rises with the cutoff; fixed, a joint fit traded it away",
    },
    res_slope: Param {
        value: 0.8,
        provenance: Provenance::Placeholder,
        source: "issue 102: reSIDfp's 6581 resonance rises with the cutoff; fixed, a joint fit traded it away",
    },
    snake_pinch: Param {
        value: 0.6,
        provenance: Provenance::Placeholder,
        source: "issue 95: reSIDfp's 6581 resonant cutoff rises with the signal level; fixed, not fitted",
    },
    // RES switches conduct on a 0 bit: the literal reading makes more RES damp more,
    // contradicting the datasheet. Open question until fitted (M5).
    resistors: Param {
        value: Resistors {
            hp_feedback: 337.21,
            hp_lp: 336.67,
            hp_res: 366.02,
            bp_snake: 1035.01,
            lp_snake: 1011.52,
            bp_gate: (43.571, 35.625),
            lp_gate: (42.143, 40.174),
            res: [273.79, 138.08, 65.886, 28.385],
            direct: 233.67,
            mode: 251.54,
            mix_feedback: 330.05,
            // The die's VOL legs (790.109, 404.67, 189.23, 100.83 kΩ) carry at 7→8 only 0.7 of a
            // step, against the datasheet's linear volume and the oracle (issue 87): binary
            // weights keep the legs' total conductance.
            vol: [
                8.0 * VOL_MSB_LEG,
                4.0 * VOL_MSB_LEG,
                2.0 * VOL_MSB_LEG,
                VOL_MSB_LEG,
            ],
            vol_feedback: 74.592,
        },
        provenance: Provenance::Die,
        source: DIE_6581,
    },
};

pub const MOS6581: Params = Params {
    noise_settle: Param {
        value: 0x95_0000,
        provenance: Provenance::Placeholder,
        source: "no published 6581 figure; the 8580's documented value until measured",
    },
    waveform0_fade: WAVEFORM0_FADE,
    bus_fade: Param {
        value: 0x1D00,
        provenance: Provenance::Documented,
        source: "VICE testprogs SID/bitfade README (delayfrq0): 6581 ~$1D00 cycles",
    },
    attack_step_delay: ATTACK_STEP_DELAY,
    divider_step_delay: DIVIDER_STEP_DELAY,
    gate_on_rate_hold: GATE_ON_RATE_HOLD,
    gate_off_rate_hold: GATE_OFF_RATE_HOLD,
    combined: COMBINED_6581,
    dac: Dac {
        // kΩ; 2R = leg + mean driver resistance (205.8 Ω high, 227.4 Ω low).
        wave: Param {
            value: Ladder {
                r: 14.844,
                two_r: 29.772 + 0.2166,
                terminated: false,
            },
            provenance: Provenance::Die,
            source: "SID_schematics wiki, 6581 analog schematic (6581R2 die): R/2.02R, LSB end open",
        },
        env: fitted::ENV_DAC.fitted_or(ENV_DAC_6581_DIE),
        env_leak: fitted::ENV_LEAK.fitted_or(ENV_LEAK_6581_PREFIT),
    },
    voice_dc: fitted::VOICE_DC.fitted_or(Param {
        value: 0x380,
        provenance: Provenance::Documented,
        source: "VICE testprogs SID/zerolevel README: \"zero\" level 0x380 on a 6581R4AR",
    }),
    voice_volts: fitted::VOICE_VOLTS.fitted_or(VOICE_VOLTS),
    filter: Filter::Die(DIE_6581_FILTER),
};

pub const MOS8580: Params = Params {
    noise_settle: Param {
        value: 0x95_0000,
        provenance: Provenance::Documented,
        source: "VICE testprogs SID/bitfade README (delaynoise): 8580R5 ~$950000 cycles",
    },
    waveform0_fade: WAVEFORM0_FADE,
    bus_fade: Param {
        value: 0x7_A000,
        provenance: Provenance::Documented,
        source: "VICE testprogs SID/bitfade README (delayfrq0): 8580R5 ~$7A000 (another run ~$108000)",
    },
    attack_step_delay: ATTACK_STEP_DELAY,
    divider_step_delay: DIVIDER_STEP_DELAY,
    gate_on_rate_hold: GATE_ON_RATE_HOLD,
    gate_off_rate_hold: GATE_OFF_RATE_HOLD,
    combined: COMBINED_AND_ONLY,
    dac: Dac {
        wave: Param {
            value: Ladder {
                r: 1.0,
                two_r: 1.986,
                terminated: true,
            },
            provenance: Provenance::Placeholder,
            source: "SID_schematics wiki, 8580 DACs: R/1.986R; termination assumed until M7",
        },
        env: Param {
            value: Ladder {
                r: 1.0,
                two_r: 1.979,
                terminated: true,
            },
            provenance: Provenance::Placeholder,
            source: "SID_schematics wiki, 8580 DACs: R/1.979R; 105.36k to 4.759 V not yet modelled (M7)",
        },
        env_leak: Param {
            value: 0.0,
            provenance: Provenance::Placeholder,
            source: "a tight envelope DAC until the 8580 is measured or fitted (M7)",
        },
    },
    voice_dc: Param {
        value: 0x800,
        provenance: Provenance::Placeholder,
        source: "the ideal mid-scale zero until the 8580 is measured or fitted (M7)",
    },
    voice_volts: VOICE_VOLTS,
    filter: Filter::Linear(Param {
        value: Svf {
            cutoff: (30.0, 12_000.0),
            q: (0.707, 8.0),
            centre: 4.5,
        },
        provenance: Provenance::Placeholder,
        source: "an ideal linear SVF until the 8580 filter is modelled (issue 63)",
    }),
};

impl Params {
    /// The registry's parameters for `model`.
    pub const fn of(model: Model) -> &'static Params {
        match model {
            Model::Mos6581 => &MOS6581,
            Model::Mos8580 => &MOS8580,
        }
    }

    /// Every value of the set, by field name.
    pub fn entries(&self) -> Vec<Entry> {
        let mut entries = vec![
            self.noise_settle.entry("noise_settle"),
            self.waveform0_fade.entry("waveform0_fade"),
            self.bus_fade.entry("bus_fade"),
            self.attack_step_delay.entry("attack_step_delay"),
            self.divider_step_delay.entry("divider_step_delay"),
            self.gate_on_rate_hold.entry("gate_on_rate_hold"),
            self.gate_off_rate_hold.entry("gate_off_rate_hold"),
            self.combined.saw_tri.entry("combined.saw_tri"),
            self.combined.pulse_tri.entry("combined.pulse_tri"),
            self.combined.pulse_saw.entry("combined.pulse_saw"),
            self.combined.pulse_saw_tri.entry("combined.pulse_saw_tri"),
            self.dac.wave.entry("dac.wave"),
            self.dac.env.entry("dac.env"),
            self.dac.env_leak.entry("dac.env_leak"),
            self.voice_dc.entry("voice_dc"),
            self.voice_volts.entry("voice_volts"),
        ];
        match &self.filter {
            Filter::Die(die) => entries.extend([
                die.mixer.entry("filter.mixer"),
                die.filter_amp.entry("filter.filter_amp"),
                die.vol_amp.entry("filter.vol_amp"),
                die.ext_in.entry("filter.ext_in"),
                die.vcr.entry("filter.vcr"),
                die.cap.entry("filter.cap"),
                die.fc_dac.entry("filter.fc_dac"),
                die.fc_volts.entry("filter.fc_volts"),
                die.fc_ceiling.entry("filter.fc_ceiling"),
                die.voice_resistor.entry("filter.voice_resistor"),
                die.res_feedback.entry("filter.res_feedback"),
                die.opamp_tau.entry("filter.opamp_tau"),
                die.res_slope.entry("filter.res_slope"),
                die.snake_pinch.entry("filter.snake_pinch"),
                die.resistors.entry("filter.resistors"),
            ]),
            Filter::Linear(svf) => entries.push(svf.entry("filter.svf")),
        }
        entries
    }
}

/// An RC low-pass: `r` in kΩ, `c` in farads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rc {
    pub r: f64,
    pub c: f64,
}

/// The player's full scale per board-output volt: the oracle's 16-bit units per volt over
/// 32768. The level is a least-squares fit, meaningful even while the dac_dc stage misses its
/// waveform target, so it is used whatever its provenance; the 8580 shares the 6581's until
/// its own fit (M7). Its sign maps sidra's board volts onto the oracle's polarity, which
/// sidplayfp's renders, T2's reference, share (a rising saw ramps up).
pub const OUTPUT_GAIN: Param<f64> = Param {
    value: fitted::OUTPUT_GAIN.value / 32768.0,
    ..fitted::OUTPUT_GAIN
};

/// One C64 board's per-chip output stage (spec §3.10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    /// The RC low-pass between the chip's AUDIO OUT and the emitter follower.
    pub lowpass: Param<Rc>,
    /// The emitter follower's base-emitter drop, in volts.
    pub vbe: Param<f64>,
    /// The DC-blocking high-pass's corner, in Hz.
    pub highpass: Param<f64>,
    /// The pull-down on AUDIO OUT, in kΩ, biasing the 6581's open-source output. The model
    /// treats the chip output as an ideal source, so it does not shape the signal.
    pub pulldown: Option<Param<f64>>,
}

const BOARD_LOWPASS: Param<Rc> = Param {
    value: Rc { r: 10.0, c: 1e-9 },
    provenance: Provenance::Documented,
    source: "C64 250407/250425/250469 schematics: 10 kΩ / 1 nF at SID AUDIO OUT (≈16 kHz)",
};

const BOARD_VBE: Param<f64> = Param {
    value: 0.65,
    provenance: Provenance::Placeholder,
    source: "a typical silicon NPN Vbe until fitted (M5)",
};

const BOARD_HIGHPASS: Param<f64> = Param {
    value: 16.0,
    provenance: Provenance::Placeholder,
    source: "spec §3.10's ≈16 Hz DC-blocking corner until fitted (M5)",
};

/// The 6581 boards, 250407 and 250425, share one set until measurements tell them apart.
pub const BOARD_6581: Board = Board {
    lowpass: BOARD_LOWPASS,
    vbe: BOARD_VBE,
    highpass: BOARD_HIGHPASS,
    pulldown: Some(Param {
        value: 1.0,
        provenance: Provenance::Documented,
        source: "C64 250407/250425 schematics: 1 kΩ from SID AUDIO OUT to ground",
    }),
};

pub const BOARD_8580: Board = Board {
    lowpass: BOARD_LOWPASS,
    vbe: BOARD_VBE,
    highpass: BOARD_HIGHPASS,
    pulldown: None,
};

impl Board {
    /// The registry's parameters for `kind`.
    pub const fn of(kind: BoardKind) -> &'static Board {
        match kind {
            BoardKind::B250407 | BoardKind::B250425 => &BOARD_6581,
            BoardKind::B250469 => &BOARD_8580,
        }
    }

    /// Every value of the set, by field name.
    pub fn entries(&self) -> Vec<Entry> {
        let mut entries = vec![
            self.lowpass.entry("lowpass"),
            self.vbe.entry("vbe"),
            self.highpass.entry("highpass"),
        ];
        entries.extend(self.pulldown.map(|p| p.entry("pulldown")));
        entries
    }
}
