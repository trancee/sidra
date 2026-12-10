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

/// PROTOTYPE (issue 86) pipeline knobs: RU, RG, S_A, S_DR, DU_A, DU_DR, FU; KNOB_ON enables.
pub static KNOBS: [core::sync::atomic::AtomicU8; 12] = [const { core::sync::atomic::AtomicU8::new(0) }; 12];
pub static TRACE_ON: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static mut TR: u32 = 0;
static mut TP: usize = 0;
pub static mut TRACE_FN: Option<fn(core::fmt::Arguments)> = None;
fn tp(a: core::fmt::Arguments) { unsafe { if let Some(f) = TRACE_FN { f(a) } } }
static mut SINCE: u32 = 0;
pub static KNOB_ON: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
fn knob(i: usize) -> u32 {
    u32::from(KNOBS[i].load(core::sync::atomic::Ordering::Relaxed))
}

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
    gh: u32,
    uh: u32,
    pending: Option<(u8, Rate)>,
    prescaler_since: u32,
    ec: u32,
    edge_old: Rate,
    last_rate: Rate,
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
            gh: 0,
            uh: 0,
            pending: None,
            prescaler_since: 0,
            ec: 99,
            edge_old: Rate::Release,
            last_rate: Rate::Release,
        }
    }
}

impl Envelope {
    /// Runs one φ2 cycle with the voice's control, AD and SR registers; an attack step lands
    /// `attack_delay` cycles after its prescaler match.
    pub(crate) fn clock(&mut self, control: u8, ad: u8, sr: u8, attack_delay: u8) {
        if KNOB_ON.load(core::sync::atomic::Ordering::Relaxed) {
            return self.clock_knob(control, ad, sr);
        }
        let gate = control & 1 != 0;
        if gate && !self.gate && TRACE_ON.load(core::sync::atomic::Ordering::Relaxed) && (ad == 1 || ad == 0xff || ad == 0x0f) {
            unsafe { TP = self as *const _ as usize; SINCE = self.prescaler_since; TR = 24; tp(format_args!("\nsince={:2} ", { let v = SINCE; v })); }
        }
        if gate != self.gate {
            self.up = gate;
        }
        self.gate = gate;
        self.prescaler_since += 1;

        let rate = self.rate_delayed;
        unsafe { if TR > 0 && TP == self as *const _ as usize { TR -= 1; tp(format_args!("{}{:02x}{} ", match rate {Rate::Attack=>'A',Rate::Decay=>'D',Rate::Release=>'R'}, self.counter, if self.prescaler == PERIODS[usize::from(match rate {Rate::Attack=>ad>>4,Rate::Decay=>ad&15,Rate::Release=>sr&15})]-1 {'*'} else {' '})); } }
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
        self.prescaler_since = 0;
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

    fn clock_knob(&mut self, control: u8, ad: u8, sr: u8) {
        let gate = control & 1 != 0;
        if gate && !self.gate && TRACE_ON.load(core::sync::atomic::Ordering::Relaxed) && (ad == 1 || ad == 0xff || ad == 0x0f) {
            unsafe { TP = self as *const _ as usize; SINCE = self.prescaler_since; TR = 16; tp(format_args!("\nsince={:2} ", { let v = SINCE; v })); }
        }
        self.prescaler_since += 1;
        if gate != self.gate {
            self.up = gate;
        }
        self.gate = gate;
        self.gh = self.gh << 1 | u32::from(gate);
        self.uh = self.uh << 1 | u32::from(self.up);
        let bit = |h: u32, k: u32| h >> k & 1 != 0;
        let ideal = match (self.up, gate) {
            (true, _) => Rate::Attack,
            (false, true) => Rate::Decay,
            (false, false) => Rate::Release,
        };
        if gate != bit(self.gh, 1) {
            self.edge_old = self.last_rate;
            self.ec = 0;
        } else {
            self.ec = self.ec.saturating_add(1);
        }
        let dwin = gate && self.ec >= knob(0) && self.ec < knob(0) + knob(1);
        let rate = if gate {
            if self.ec < knob(0) && knob(9) == 0 { self.edge_old } else if self.ec < knob(0) || dwin { Rate::Attack } else { ideal }
        } else if self.ec < knob(7) { self.edge_old } else { ideal };
        self.last_rate = rate;
        self.frozen &= !bit(self.uh, knob(6));
        match self.pending {
            Some((0, kind)) => {
                self.pending = None;
                self.land(kind, sr);
            }
            Some((left, kind)) => self.pending = Some((left - 1, kind)),
            None => {}
        }
        let prate = if dwin { Rate::Decay } else if gate && self.ec < knob(0) { self.edge_old } else { rate };
        let nibble = match prate {
            Rate::Attack => ad >> 4,
            Rate::Decay => ad & 0x0F,
            Rate::Release => sr & 0x0F,
        };
        let period = PERIODS[usize::from(nibble)];
        unsafe { if TR > 0 && TP == self as *const _ as usize { TR -= 1; tp(format_args!("{}{}{:02x}{:<5} ", match rate {Rate::Attack=>'A',Rate::Decay=>'D',Rate::Release=>'R'}, if dwin {'d'} else {' '}, self.counter, self.prescaler)); } }
        if self.prescaler != period - 1 {
            self.prescaler = (self.prescaler + 1) % PRESCALER_STATES;
            return;
        }
        self.prescaler = 0;
        self.prescaler_since = 0;
        if rate != Rate::Attack && self.divider != self.divider_period - 1 {
            self.divider = (self.divider + 1) % DIVIDER_STATES;
            return;
        }
        self.divider = 0;
        let delay = match rate { Rate::Attack => knob(2), Rate::Decay => knob(8), Rate::Release => knob(3) } as u8;
        if delay == 0 {
            self.land(rate, sr);
        } else {
            self.pending = Some((delay - 1, rate));
        }
    }

    fn land(&mut self, kind: Rate, sr: u8) {
        let tap = if kind == Rate::Attack { knob(4) } else { knob(5) };
        let up = self.uh >> tap & 1 != 0;
        self.frozen &= !up;
        self.step(up, kind == Rate::Decay && self.counter == (sr >> 4) * 0x11);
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
