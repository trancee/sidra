//! The ADSR envelope generator: an 8-bit counter clocked by a 15-bit LFSR rate prescaler and,
//! outside attack, a 5-bit exponential divider (spec §3.9).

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
    /// The rate selection one cycle ago and the direction one and two cycles ago (die pipeline).
    rate_delayed: Rate,
    up_delayed: [bool; 2],
    /// The counter stops at $00 until the next gate on.
    frozen: bool,
    /// Cycles left before a matched attack step lands.
    pending_attack: Option<u8>,
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            counter: 0,
            prescaler: 0,
            divider: 0,
            divider_period: 1,
            gate: false,
            up: false,
            rate_delayed: Rate::Release,
            up_delayed: [false; 2],
            frozen: true,
            pending_attack: None,
        }
    }
}

impl Envelope {
    /// Runs one φ2 cycle with the voice's control, AD and SR registers; an attack step lands
    /// `attack_delay` cycles after its prescaler match.
    pub(crate) fn clock(&mut self, control: u8, ad: u8, sr: u8, attack_delay: u8) {
        let gate = control & 1 != 0;
        if gate != self.gate {
            self.up = gate;
        }
        self.gate = gate;

        let rate = self.rate_delayed;
        self.rate_delayed = match (self.up, gate) {
            (true, _) => Rate::Attack,
            (false, true) => Rate::Decay,
            (false, false) => Rate::Release,
        };
        let up = self.up_delayed[1];
        self.up_delayed = [self.up, self.up_delayed[0]];
        self.frozen &= !up;
        match self.pending_attack {
            Some(0) => {
                // The direction is sampled when the step lands, not at the match.
                self.pending_attack = None;
                self.step(self.up, false);
            }
            Some(left) => self.pending_attack = Some(left - 1),
            None => {}
        }

        let nibble = match rate {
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
            self.pending_attack = Some(attack_delay - 1);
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
