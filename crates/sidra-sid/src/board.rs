//! The C64 board's per-chip analog output stage (spec §3.10).

use crate::filter::PAL_DT;
use crate::{Model, math, registry};

/// A C64 mainboard revision; the 250407 and 250425 carry a 6581, the 250469 an 8580.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardKind {
    B250407,
    B250425,
    B250469,
}

impl BoardKind {
    /// The board a `model` chip ships on, the default unless overridden.
    pub const fn for_model(model: Model) -> Self {
        match model {
            Model::Mos6581 => Self::B250407,
            Model::Mos8580 => Self::B250469,
        }
    }
}

/// One chip's output stage on the board: an RC low-pass into an emitter follower, then a
/// DC-blocking high-pass. It runs once per φ2 cycle on the chip's output voltage.
#[derive(Clone, Debug)]
pub struct Board {
    kind: BoardKind,
    /// The low-pass's time constant (s) and the high-pass's corner (rad/s).
    tau: f64,
    corner: f64,
    /// The low-pass's and high-pass's one-pole coefficients, 1 − e^(−dt/τ) at the φ2 period dt.
    lowpass_alpha: f64,
    highpass_alpha: f64,
    vbe: f64,
    /// The low-pass capacitor's voltage.
    lowpass: f64,
    /// The DC the high-pass's coupling capacitor holds.
    blocked: f64,
}

impl Board {
    /// A `kind` board with the registry's parameters.
    pub fn new(kind: BoardKind) -> Self {
        Self::with_params(kind, registry::Board::of(kind))
    }

    /// A `kind` board with `p` in place of the registry's (fitting).
    pub fn with_params(kind: BoardKind, p: &registry::Board) -> Self {
        let rc = p.lowpass.value;
        let tau = rc.r * 1e3 * rc.c;
        let corner = 2.0 * core::f64::consts::PI * p.highpass.value;
        let mut board = Self {
            kind,
            tau,
            corner,
            lowpass_alpha: 0.0,
            highpass_alpha: 0.0,
            vbe: p.vbe.value,
            lowpass: 0.0,
            blocked: 0.0,
        };
        board.set_dt(PAL_DT);
        board
    }

    fn set_dt(&mut self, dt: f64) {
        self.lowpass_alpha = 1.0 - math::exp(-dt / self.tau);
        self.highpass_alpha = 1.0 - math::exp(-dt * self.corner);
    }

    /// Sets the φ2 clock, in Hz, the board runs at, so its corners stay in hertz; PAL's until
    /// set.
    pub fn set_clock(&mut self, hz: u32) {
        self.set_dt(1.0 / f64::from(hz));
    }

    pub fn kind(&self) -> BoardKind {
        self.kind
    }

    /// Charges both capacitors to their steady state under a constant `input` volts, as if
    /// the board had run since power-on with the chip's output held there.
    pub fn settle(&mut self, input: f32) {
        self.lowpass = f64::from(input);
        self.blocked = (self.lowpass - self.vbe).max(0.0);
    }

    /// Advances one φ2 cycle with the chip's output at `input` volts; returns the board's
    /// output in volts.
    pub fn clock(&mut self, input: f32) -> f32 {
        self.lowpass += self.lowpass_alpha * (f64::from(input) - self.lowpass);
        let emitter = (self.lowpass - self.vbe).max(0.0);
        self.blocked += self.highpass_alpha * (emitter - self.blocked);
        (emitter - self.blocked) as f32
    }
}
