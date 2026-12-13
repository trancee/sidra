use sidra_sid::registry::{Amp, Combined, Ladder, Param, Provenance, Pulldown, Vcr, VoiceVolts};

/// The waveform DAC code a voice at envelope 0 outputs.
pub const VOICE_DC: Param<u16> = Param {
    value: 0x5F5,
    provenance: Provenance::Fitted,
    source: "fit:dac_dc",
};

/// The oracle's sample units per board-output volt, for the player's output level.
pub const OUTPUT_GAIN: Param<f64> = Param {
    value: 7960.773129153545,
    provenance: Provenance::Fitted,
    source: "fit:dac_dc",
};

/// Combined-waveform pull-downs.
#[rustfmt::skip]
pub const COMBINED: Combined = Combined {
    saw_tri: Param {
        value: Pulldown {
            above: [6.0, 2.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            below: [4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0],
            threshold: 5.0,
            slope: 0.0,
        },
        provenance: Provenance::Fitted,
        source: "fit:combined",
    },
    pulse_tri: Param {
        value: Pulldown {
            above: [278.0, 272.0, 256.0, 250.0, 244.0, 238.0, 148.0, 0.0, 0.0, 0.0, 0.0],
            below: [232.0, 198.0, 170.0, 150.0, 134.0, 120.0, 108.0, 100.0, 90.0, 88.0, 88.0],
            threshold: 697.0,
            slope: -8.0,
        },
        provenance: Provenance::Fitted,
        source: "fit:combined",
    },
    pulse_saw: Param {
        value: Pulldown {
            above: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            below: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            threshold: 0.0,
            slope: 0.0,
        },
        provenance: Provenance::Fitted,
        source: "fit:combined",
    },
    pulse_saw_tri: Param {
        value: Pulldown {
            above: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            below: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            threshold: 0.0,
            slope: 0.0,
        },
        provenance: Provenance::Fitted,
        source: "fit:combined",
    },
};

/// The filter integrators' voltage-controlled resistor.
pub const VCR: Param<Vcr> = Param {
    value: Vcr {
        vt: 0.5583593024273326,
        kp: 6.237503869467096e-5,
        n: 0.7491870052504311,
        ut: 0.026,
        theta: 0.0,
    },
    provenance: Provenance::Placeholder,
    source: "fit:filter (missed: 0.735 log_psd_db vs target 0.6)",
};

/// The filter's resonance amp, HP summer and integrators' op-amp.
pub const FILTER_AMP: Param<Amp> = Param {
    value: Amp {
        centre: 6.0,
        gain: 5.559030008902447,
        swing: 6.0,
        tail: 0.0,
    },
    provenance: Provenance::Placeholder,
    source: "fit:filter (missed: 0.735 log_psd_db vs target 0.6)",
};

/// The cutoff DAC.
pub const FC_DAC: Param<Ladder> = Param {
    value: Ladder {
        r: 21.78,
        two_r: 45.364838034054515,
        terminated: false,
    },
    provenance: Provenance::Placeholder,
    source: "fit:filter (missed: 0.735 log_psd_db vs target 0.6)",
};

/// The cutoff DAC's drive, in volts.
pub const FC_VOLTS: Param<f64> = Param {
    value: 7.12454753077908,
    provenance: Provenance::Placeholder,
    source: "fit:filter (missed: 0.735 log_psd_db vs target 0.6)",
};

/// A filtered voice's input resistor, in kΩ.
pub const VOICE_RESISTOR: Param<f64> = Param {
    value: 446.5594513014149,
    provenance: Provenance::Placeholder,
    source: "fit:filter (missed: 0.735 log_psd_db vs target 0.6)",
};

/// The resonance amp's feedback resistor, in kΩ.
pub const RES_FEEDBACK: Param<f64> = Param {
    value: 30.56347420008875,
    provenance: Provenance::Placeholder,
    source: "fit:filter (missed: 0.735 log_psd_db vs target 0.6)",
};

/// The filter outputs' input resistor to the mixer, in kΩ.
pub const MODE_RESISTOR: Param<f64> = Param {
    value: 295.8356852178962,
    provenance: Provenance::Placeholder,
    source: "fit:distortion (missed: 23.552 snr_db vs target 40)",
};

/// The mixer op-amp.
pub const AMP: Param<Amp> = Param {
    value: Amp {
        centre: 6.3376016186662305,
        gain: 1.5170888829087144,
        swing: 5.6623983813337695,
        tail: 0.0,
    },
    provenance: Provenance::Fitted,
    source: "fit:dac_dc",
};

/// The volume op-amp.
pub const VOL_AMP: Param<Amp> = Param {
    value: Amp {
        centre: 7.205455316418138,
        gain: 7.870807912200037,
        swing: 4.794544683581862,
        tail: 0.0,
    },
    provenance: Provenance::Fitted,
    source: "fit:dac_dc",
};

/// EXT IN's DC bias, in volts.
pub const EXT_IN: Param<f64> = Param {
    value: 7.018478718456198,
    provenance: Provenance::Fitted,
    source: "fit:dac_dc",
};

/// A voice's output in volts.
pub const VOICE_VOLTS: Param<VoiceVolts> = Param {
    value: VoiceVolts {
        zero: 7.154194986112599,
        range: 4.4420653435691655,
    },
    provenance: Provenance::Fitted,
    source: "fit:dac_dc",
};
