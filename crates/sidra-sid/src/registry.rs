//! Parameter registry: per-model constants, each tagged with its provenance and source.

use crate::Model;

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

impl<T> Param<T> {
    const fn entry(&self, name: &'static str) -> Entry {
        Entry {
            name,
            provenance: self.provenance,
            source: self.source,
        }
    }
}

/// Neighbour-bit pull-down in a combined waveform. A 1-bit of the AND drops to 0 when the
/// summed weight of the 0-bits around it reaches `threshold`. A 0-bit `d` places away weighs
/// `strength · falloff^(d−1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulldown {
    pub strength: f64,
    pub falloff: f64,
    pub threshold: f64,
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
        strength: 0.0,
        falloff: 0.0,
        threshold: 1.0,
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

/// An R/2R resistor ladder DAC. `two_r` includes the bit driver's output resistance; an
/// unterminated ladder has no 2R leg to ground at its LSB end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladder {
    pub r: f64,
    pub two_r: f64,
    pub terminated: bool,
}

/// The waveform (12-bit) and envelope (8-bit) DACs of a voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dac {
    pub wave: Param<Ladder>,
    pub env: Param<Ladder>,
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
    /// φ2 cycles from a prescaler match to the attack step it triggers.
    pub attack_step_delay: Param<u8>,
    pub combined: Combined,
    pub dac: Dac,
    /// The waveform DAC input code whose level a voice at envelope 0 outputs.
    pub voice_dc: Param<u16>,
}

/// ~3 s at the PAL φ2 rate (985,248 Hz); the README doesn't name the model.
const WAVEFORM0_FADE: Param<u32> = Param {
    value: 2_955_744,
    provenance: Provenance::Documented,
    source: "VICE testprogs SID/osc3-wave0 README: OSC3 reads $00 ~3 s after waveform 0",
};

/// Release and decay steps land on the match cycle; attack steps need two more cycles.
const ATTACK_STEP_DELAY: Param<u8> = Param {
    value: 2,
    provenance: Provenance::Fitted,
    source: "fitted to VICE testprogs r46460 SID/env_test (env_test_ra_0000, env_test_adra_2)",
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
    combined: COMBINED_AND_ONLY,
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
        // kΩ; 2R = leg + mean driver resistance (282.98 Ω wave, 308.28 Ω zero).
        env: Param {
            value: Ladder {
                r: 18.82,
                two_r: 37.73 + 0.29563,
                terminated: false,
            },
            provenance: Provenance::Die,
            source: "SID_schematics wiki, 6581 analog schematic (6581R2 die): R/2.02R, LSB end open",
        },
    },
    voice_dc: Param {
        value: 0x380,
        provenance: Provenance::Documented,
        source: "VICE testprogs SID/zerolevel README: \"zero\" level 0x380 on a 6581R4AR",
    },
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
    },
    voice_dc: Param {
        value: 0x800,
        provenance: Provenance::Placeholder,
        source: "the ideal mid-scale zero until the 8580 is measured or fitted (M7)",
    },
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
    pub const fn entries(&self) -> [Entry; 11] {
        [
            self.noise_settle.entry("noise_settle"),
            self.waveform0_fade.entry("waveform0_fade"),
            self.bus_fade.entry("bus_fade"),
            self.attack_step_delay.entry("attack_step_delay"),
            self.combined.saw_tri.entry("combined.saw_tri"),
            self.combined.pulse_tri.entry("combined.pulse_tri"),
            self.combined.pulse_saw.entry("combined.pulse_saw"),
            self.combined.pulse_saw_tri.entry("combined.pulse_saw_tri"),
            self.dac.wave.entry("dac.wave"),
            self.dac.env.entry("dac.env"),
            self.voice_dc.entry("voice_dc"),
        ]
    }
}
