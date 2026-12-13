//! The ADSR envelope generator: an 8-bit counter clocked by a 15-bit LFSR rate prescaler and,
//! outside attack, a 5-bit exponential divider (spec §3.9).

use crate::registry::Params;

/// Cycles per counter step for rate nibbles $0–$F; the prescaler resets when it reaches
/// `period − 1`, not on a rate change, which is the ADSR delay bug.
const PERIODS: [u16; 16] = [
    9, 32, 63, 95, 149, 220, 267, 313, 392, 977, 1954, 3126, 3907, 11720, 19532, 31251,
];

/// The 15-bit prescaler LFSR's sequence length; it is modelled by its sequence position.
const PRESCALER_STATES: u16 = 0x7FFF;

/// The 5-bit exponential divider LFSR's sequence length.
const DIVIDER_STATES: u8 = 31;

/// Counter values that latch a new exponential divider in either direction.
const BREAKPOINTS: [(u8, u8); 7] = [
    (0xFF, 1),
    (0x5D, 2),
    (0x36, 4),
    (0x1A, 8),
    (0x0E, 16),
    (0x06, 30),
    (0x00, 1),
];

/// Which rate nibble the prescaler compares against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Rate {
    Attack,
    Decay,
    #[default]
    Release,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Envelope {
    /// The 8-bit envelope counter (ENV3).
    pub(crate) counter: u8,
    /// The prescaler's position in its LFSR sequence since the last match.
    prescaler: u16,
    /// The exponential divider's position and its latched period.
    divider: u8,
    divider_period: u8,
    /// The gate seen last cycle, for edge detection.
    gate: bool,
    /// The direction flip-flop: set by gate on, reset by gate off or the counter reaching $FF.
    up: bool,
    /// The direction last cycle: decay and release steps, and the thaw of a frozen zero, see it
    /// one cycle late (fitted to VICE testprogs r46460 SID/env_test, env_test_ra_ff00).
    up_delayed: bool,
    /// Cycles since the last gate edge, saturating, and the rate in force before it.
    since_edge: u8,
    edge_rate: Rate,
    /// The rate used last cycle.
    rate: Rate,
    /// The counter stops at $00 until the next gate on.
    frozen: bool,
    /// Cycles left before a matched attack step lands, and the direction taken at the match.
    pending_attack: Option<(u8, bool)>,
    /// PROTOTYPE: pending decay/release step (left, up, sustained).
    pending_other: Option<(u8, bool, bool)>,
}

/// PROTOTYPE knobs: [attack delay, other delay, gate-on hold, gate-off hold] (255 = registry).
pub static PROTO_KN: [core::sync::atomic::AtomicU8; 8] = [const { core::sync::atomic::AtomicU8::new(255) }; 8];
/// PROTOTYPE: gate-on edge log (prescaler, divider, divider period, counter).
pub static PROTO_LOG: [core::sync::atomic::AtomicU32; 512] = [const { core::sync::atomic::AtomicU32::new(0) }; 512];
pub static PROTO_N: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
fn kn(i: usize, d: u8) -> u8 { let v = PROTO_KN[i].load(core::sync::atomic::Ordering::Relaxed); if v == 255 { d } else { v } }

impl Default for Envelope {
    fn default() -> Self {
        Self {
            counter: 0,
            prescaler: 0,
            divider: 0,
            divider_period: 1,
            gate: false,
            up: false,
            up_delayed: false,
            since_edge: u8::MAX,
            edge_rate: Rate::Release,
            rate: Rate::Release,
            frozen: true,
            pending_attack: None,
            pending_other: None,
        }
    }
}

impl Envelope {
    /// Runs one φ2 cycle with the voice's control, AD and SR registers and the model's pipeline
    /// timing (`attack_step_delay`, `gate_on_rate_hold`, `gate_off_rate_hold`).
    pub(crate) fn clock(&mut self, control: u8, ad: u8, sr: u8, params: &Params) {
        let attack_delay = kn(0, params.attack_step_delay.value);
        let other_delay = kn(1, 0);
        let gate = control & 1 != 0;
        if gate == self.gate {
            self.since_edge = self.since_edge.saturating_add(1);
        } else {
            self.up = gate;
            if gate {
                let n = PROTO_N.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                PROTO_LOG[n % 512].store(u32::from(self.prescaler) << 24 | u32::from(self.divider) << 16 | u32::from(self.divider_period) << 8 | u32::from(self.counter), core::sync::atomic::Ordering::Relaxed);
            }
            self.since_edge = 0;
            self.edge_rate = self.rate;
        }
        self.gate = gate;

        let held = if gate {
            kn(2, params.gate_on_rate_hold.value)
        } else {
            kn(3, params.gate_off_rate_hold.value)
        };
        let rate = if self.since_edge < held {
            self.edge_rate
        } else {
            match (self.up, gate) {
                (true, _) => Rate::Attack,
                (false, true) => Rate::Decay,
                (false, false) => Rate::Release,
            }
        };
        self.rate = rate;
        let up = self.up_delayed;
        self.up_delayed = self.up;
        self.frozen &= !up;
        match self.pending_attack {
            Some((0, up)) => {
                self.pending_attack = None;
                self.frozen &= !up;
                self.step(up, false);
            }
            Some((left, up)) => self.pending_attack = Some((left - 1, up)),
            None => {}
        }
        match self.pending_other {
            Some((0, up, sus)) => {
                self.pending_other = None;
                self.step(up, sus);
            }
            Some((left, up, sus)) => self.pending_other = Some((left - 1, up, sus)),
            None => {}
        }

        // The cycle after the held ones compares against the decay period but steps as attack:
        // "a single cycle at decay rate" (VICE testprogs r46460 SID/env_test readme.txt).
        let compared = if gate && self.since_edge == held {
            Rate::Decay
        } else {
            rate
        };
        let nibble = match compared {
            Rate::Attack => ad >> 4,
            Rate::Decay => ad & 0x0F,
            Rate::Release => sr & 0x0F,
        };
        let period = PERIODS[usize::from(nibble)];
        if self.prescaler != period - 1 {
            self.prescaler = (self.prescaler + 1) % PRESCALER_STATES;
            return;
        }
        self.prescaler = 0;
        if rate != Rate::Attack && self.divider != self.divider_period - 1 {
            self.divider = (self.divider + 1) % DIVIDER_STATES;
            return;
        }
        self.divider = 0;
        if rate == Rate::Attack && attack_delay > 0 {
            self.pending_attack = Some((attack_delay - 1, up));
        } else if rate == Rate::Attack {
            self.frozen &= !self.up;
            self.step(self.up, false);
        } else if other_delay > 0 && kn(4, 1) == 1 && self.frozen {
        } else if other_delay > 0 {
            let up = match kn(5, 0) { 1 => self.up, 2 if self.divider_period > 1 => self.up, 3 => if self.divider_period > 1 || kn(7,0)==5 { self.up } else { up }, _ => up };
            let d = if up && kn(6, 0) == 1 { attack_delay } else { other_delay };
            let d = match kn(7, 0) { 1 if self.counter == 0xFF => attack_delay, 2 if self.edge_rate == Rate::Attack => attack_delay, 3 if self.up_delayed != up => attack_delay, 4 if self.divider_period == 1 => attack_delay, 5 if self.divider_period == 1 => attack_delay, _ => d };
            self.pending_other = Some((d.max(1) - 1, up, rate == Rate::Decay && self.counter == (sr >> 4) * 0x11));
        } else {
            self.step(up, rate == Rate::Decay && self.counter == (sr >> 4) * 0x11);
        }
    }

    /// Moves the counter one step, unless frozen or held at the sustain level.
    fn step(&mut self, up: bool, sustained: bool) {
        if self.frozen || (!up && sustained) {
            return;
        }
        if up {
            self.counter = self.counter.wrapping_add(1);
            self.up &= self.counter != 0xFF;
        } else {
            self.counter = self.counter.wrapping_sub(1);
            self.frozen = self.counter == 0;
        }
        if let Some(&(_, period)) = BREAKPOINTS.iter().find(|&&(at, _)| at == self.counter) {
            self.divider_period = period;
        }
    }
}
