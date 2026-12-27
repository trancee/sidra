//! SID 6581/8580: digital and analog model, board stage and parameter registry.

#![no_std]

extern crate alloc;

mod board;
pub mod dac;
mod envelope;
mod filter;
/// PROTOTYPE (issue 114), throwaway: filter structure switches as f64 bits; 0 = off.
pub mod proto {
    use core::sync::atomic::{AtomicU64, Ordering};
    pub static LEAK_VG: AtomicU64 = AtomicU64::new(0);
    pub static LEAK_KP: AtomicU64 = AtomicU64::new(0);
    /// H2: the integrators' own amp, as factors on the filter amp's centre, gain, swing.
    pub static INT_CENTRE: AtomicU64 = AtomicU64::new(0);
    pub static INT_GAIN: AtomicU64 = AtomicU64::new(0);
    pub static INT_SWING: AtomicU64 = AtomicU64::new(0);
    /// H3: the gate divider's tap on vx (1.0) instead of vin.
    pub static GATE_VX: AtomicU64 = AtomicU64::new(0);
    /// Trace of the BP integrator: calls to skip, then count, sum g, min/max vin, vx, vp−vx.
    pub static TRACE_ON: AtomicU64 = AtomicU64::new(0);
    pub static TRACE_SKIP: AtomicU64 = AtomicU64::new(u64::MAX);
    pub static TRACE_CALLS: AtomicU64 = AtomicU64::new(0);
    pub static TRACE: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];
    pub fn reset(skip: u64) {
        TRACE_SKIP.store(skip, Ordering::Relaxed);
        TRACE_CALLS.store(0, Ordering::Relaxed);
        for (i, a) in TRACE.iter().enumerate() {
            set(a, [0.0, 0.0, 1e9, -1e9, 1e9, -1e9, 1e9, -1e9, 0.0, 0.0, 0.0][i]);
        }
    }
    pub fn record(g: f64, vin: f64, vx: f64, od: f64) {
        let c = TRACE_CALLS.fetch_add(1, Ordering::Relaxed);
        if c < TRACE_SKIP.load(Ordering::Relaxed) {
            return;
        }
        let t = &TRACE;
        set(&t[0], get(&t[0]) + 1.0);
        set(&t[1], get(&t[1]) + g);
        for (i, v) in [(8, vin), (9, vx), (10, od)] {
            set(&t[i], get(&t[i]) + v);
        }
        for (i, v) in [(2, vin), (4, vx), (6, od)] {
            set(&t[i], get(&t[i]).min(v));
            set(&t[i + 1], get(&t[i + 1]).max(v));
        }
    }
    pub fn set(a: &AtomicU64, v: f64) { a.store(v.to_bits(), Ordering::Relaxed) }
    pub fn get(a: &AtomicU64) -> f64 { f64::from_bits(a.load(Ordering::Relaxed)) }
}
pub mod math;
/// Generated parameter sets; `fitted.rs` is hashed (E6), so rustfmt must leave it alone.
#[rustfmt::skip]
pub mod params {
    pub mod fitted;
}
pub mod registry;

use alloc::vec::Vec;
pub use board::{Board, BoardKind};
use envelope::Envelope;
use filter::Filter;
use registry::{Params, Pulldown};

/// The SID revision; they differ in filter, waveform and DAC behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Mos6581,
    Mos8580,
}

/// Accumulator MSB, the sync and ring source bit.
const MSB: u32 = 0x80_0000;
/// Accumulator bit 19, whose rising edge clocks the noise LFSR.
const BIT19: u32 = 0x08_0000;

/// Control register bits.
const SYNC: u8 = 0x02;
const RING: u8 = 0x04;
const TEST: u8 = 0x08;
const TRI: u8 = 0x10;
const SAW: u8 = 0x20;
const PULSE: u8 = 0x40;
const NOISE: u8 = 0x80;
const WAVEFORMS: u8 = 0xF0;
/// The selectors whose lines interconnect in combination: triangle, saw and pulse.
const TSP: u8 = 0x70;

/// The noise LFSR's power-on state: its cells float high.
const LFSR_ONES: u32 = 0x7F_FFFF;

#[derive(Clone, Copy, Debug)]
struct Voice {
    /// The frequency, low byte first.
    freq: [u8; 2],
    /// The pulse width, low byte first; the high byte keeps 4 bits.
    pw: [u8; 2],
    control: u8,
    /// Attack/decay and sustain/release nibbles.
    ad: u8,
    sr: u8,
    env: Envelope,
    /// The latched pulse comparator, one cycle behind the accumulator.
    pulse: bool,
    /// The 24-bit phase accumulator.
    acc: u32,
    /// The 23-bit noise LFSR.
    lfsr: u32,
    /// The shifted LFSR, latched in shift phase 1 and made active in phase 2.
    latch: u32,
    /// Accumulator bit 19 rose last cycle, so this cycle is shift phase 1.
    shift_phase1: bool,
    /// Shift phase 1 ran last cycle, so this cycle is phase 2.
    shift_phase2: bool,
    /// Consecutive cycles the test bit has been held.
    test_cycles: u32,
    /// The selector output, which the DAC input holds while no waveform is selected.
    held: u16,
    /// Consecutive cycles with no waveform selected.
    unselected_cycles: u32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            freq: [0; 2],
            pw: [0; 2],
            control: 0,
            ad: 0,
            sr: 0,
            env: Envelope::default(),
            pulse: false,
            // All ones, odd bits stored inverted (VICE testprogs r46460 SID/oscinit README).
            acc: 0x55_5555,
            // Bit 0 low: noise reads $FE at power-on (r46460 SID/oscinit noise_init_value.asm).
            lfsr: LFSR_ONES - 1,
            latch: LFSR_ONES,
            shift_phase1: false,
            shift_phase2: false,
            test_cycles: 0,
            held: 0,
            unselected_cycles: 0,
        }
    }
}

impl Pulldown {
    /// Applies the neighbour pull-down to the 12-bit AND of a combined waveform.
    pub fn apply(&self, and: u16) -> u16 {
        pull_down(and, self)
    }
}

fn pull_down(and: u16, p: &Pulldown) -> u16 {
    let bit = |i: usize| and >> i & 1 != 0;
    (0..12usize)
        .filter(|&i| bit(i))
        .filter(|&i| {
            let pull: f64 = (0..12)
                .filter(|&j| !bit(j))
                .map(|j| {
                    if j > i {
                        p.above[j - i - 1]
                    } else {
                        p.below[i - j - 1]
                    }
                })
                .sum();
            pull < p.threshold + p.slope * i as f64
        })
        .fold(0, |out, i| out + (1 << i))
}

/// The LFSR bits that drive noise output bits 11 down to 4.
const NOISE_TAPS: [u32; 8] = [20, 18, 14, 11, 9, 5, 2, 0];

fn noise(lfsr: u32) -> u16 {
    NOISE_TAPS
        .iter()
        .fold(0, |out, &bit| out * 2 + ((lfsr >> bit) & 1) as u16)
        << 4
}

/// Pulls low every LFSR cell whose noise output bit the waveform selector holds at 0.
fn noise_writeback(lfsr: u32, output: u16) -> u32 {
    NOISE_TAPS
        .iter()
        .zip((4..12).rev())
        .filter(|&(_, out)| output >> out & 1 == 0)
        .fold(lfsr, |lfsr, (&bit, _)| lfsr & !(1 << bit))
}

impl Voice {
    /// The waveform output; `source_msb` is the ring source's accumulator MSB.
    fn waveform(&self, source_msb: bool) -> u16 {
        let mut out = 0xFFF;
        if self.control & SAW != 0 {
            out &= (self.acc >> 12) as u16;
        }
        if self.control & TRI != 0 {
            // TriXOR = !Saw & ((!V3 & Ring) ^ bit23) (VICE testprogs r46460 SID/ringmod README).
            let ring = self.control & RING != 0 && !source_msb;
            let fold = if self.control & SAW == 0 && (self.acc & MSB != 0) != ring {
                0x7FF
            } else {
                0
            };
            out &= ((((self.acc >> 12) as u16) ^ fold) & 0x7FF) << 1;
        }
        if self.control & NOISE != 0 {
            out &= noise(self.lfsr);
        }
        if self.control & PULSE != 0 && !self.pulse && self.control & TEST == 0 {
            out = 0;
        }
        out
    }
}

/// One SID chip, clocked once per φ2 cycle.
#[derive(Clone, Debug)]
pub struct Sid {
    model: Model,
    params: Params,
    /// Pulled-down outputs by combination (saw+tri, pulse+tri, pulse+saw, pulse+saw+tri),
    /// then by AND.
    combined: [Vec<u16>; 4],
    voices: [Voice; 3],
    /// The value left on the internal data bus by the last write or read-only register read.
    bus: u8,
    /// φ2 cycles since the bus was last refreshed.
    bus_age: u32,
    /// The paddle ADCs' shared 9-bit counter and the POTX/POTY latches.
    pot_counter: u16,
    pots: [u8; 2],
    /// The paddle positions on the POT pins; `None` is an open pin.
    pot_inputs: [Option<u8>; 2],
    /// Normalised waveform (12-bit) and envelope (8-bit) DAC outputs by input code.
    wave_dac: Vec<f64>,
    env_dac: Vec<f64>,
    filter: Filter,
    /// The filter, mode and volume registers (`$D415–$D418`).
    filter_regs: filter::Registers,
    /// The audio output after the last cycle, in volts.
    out: f64,
    /// Voices heard as if at envelope 0; their oscillators still run.
    muted: [bool; 3],
}

impl Sid {
    /// A `model` chip with the registry's parameters.
    pub fn new(model: Model) -> Self {
        Self::with_params(model, Params::of(model))
    }

    pub fn model(&self) -> Model {
        self.model
    }

    /// Sets the φ2 clock, in Hz, the filter integrates at, so its cutoffs stay in hertz; PAL's
    /// until set. The filter's state carries over.
    pub fn set_clock(&mut self, hz: u32) {
        self.filter.set_dt(1.0 / f64::from(hz));
    }

    /// A `model` chip with `params` in place of the registry's (chip presets, fitting).
    pub fn with_params(model: Model, params: &Params) -> Self {
        let c = &params.combined;
        let combined = [c.saw_tri, c.pulse_tri, c.pulse_saw, c.pulse_saw_tri]
            .map(|p| (0..0x1000).map(|and| p.value.apply(and)).collect());
        Self {
            model,
            params: *params,
            combined,
            voices: [Voice::default(); 3],
            bus: 0,
            bus_age: 0,
            pot_counter: 0,
            pots: [0; 2],
            pot_inputs: [None; 2],
            wave_dac: dac::table(&params.dac.wave.value, 12),
            env_dac: {
                let leak = params.dac.env_leak.value;
                dac::table(&params.dac.env.value, 8)
                    .into_iter()
                    .map(|level| leak + (1.0 - leak) * level)
                    .collect()
            },
            filter: Filter::new(&params.filter),
            filter_regs: filter::Registers::default(),
            out: 0.0,
            muted: [false; 3],
        }
    }

    /// Mutes or unmutes voice `voice` (0–2): a muted voice reaches the filter and mixer as if
    /// at envelope 0 through a tight envelope DAC (no leak, as sidplayfp's `-u`), while its
    /// oscillator still syncs and ring-modulates its neighbour.
    pub fn set_muted(&mut self, voice: usize, muted: bool) {
        self.muted[voice] = muted;
    }

    /// Writes register `reg` (`$00–$1F`); it takes effect from the next cycle.
    pub fn write(&mut self, reg: u8, value: u8) {
        (self.bus, self.bus_age) = (value, 0);
        let regs = &mut self.filter_regs;
        match reg {
            0x15 => regs.fc = regs.fc & !0x07 | u16::from(value & 0x07),
            0x16 => regs.fc = regs.fc & 0x07 | u16::from(value) << 3,
            0x17 => regs.res_filt = value,
            0x18 => regs.mode_vol = value,
            _ => {}
        }
        let (n, offset) = (usize::from(reg / 7), reg % 7);
        let Some(voice) = self.voices.get_mut(n) else {
            return;
        };
        match offset {
            0 => voice.freq[0] = value,
            1 => voice.freq[1] = value,
            2 => voice.pw[0] = value,
            3 => voice.pw[1] = value & 0x0F,
            4 => voice.control = value,
            5 => voice.ad = value,
            _ => voice.sr = value,
        }
    }

    /// Reads register `reg`: POTX/POTY at `$19/$1A`, OSC3 at `$1B`, ENV3 at `$1C`, and the
    /// fading data bus elsewhere.
    pub fn read(&mut self, reg: u8) -> u8 {
        self.bus = match reg {
            0x19 => self.pots[0],
            0x1A => self.pots[1],
            0x1B => (self.waveform(2) >> 4) as u8,
            0x1C => self.envelope(2),
            _ => return self.bus,
        };
        self.bus_age = 0;
        self.bus
    }

    /// Runs `cycles` φ2 cycles.
    pub fn clock(&mut self, cycles: u32) {
        for _ in 0..cycles {
            self.convert_pots();
            let before = self.voices.map(|voice| voice.acc);
            let outputs: [u16; 3] = core::array::from_fn(|v| self.waveform(v));
            for (voice, &output) in self.voices.iter_mut().zip(&outputs) {
                voice
                    .env
                    .clock(voice.control, voice.ad, voice.sr, &self.params);
                // The test bit holds the LFSR in shift phase 1; releasing it runs phase 2.
                let test = voice.control & TEST != 0;
                if voice.shift_phase2 && !test {
                    voice.lfsr = voice.latch;
                }
                voice.shift_phase2 = voice.shift_phase1 || test;
                if voice.shift_phase2 {
                    if voice.control & NOISE != 0 {
                        voice.lfsr = noise_writeback(voice.lfsr, output);
                    }
                    let tap22 = if test { 1 } else { voice.lfsr >> 22 };
                    let feedback = (voice.lfsr >> 17 ^ tap22) & 1;
                    voice.latch = ((voice.lfsr << 1) + feedback) & LFSR_ONES;
                }
                voice.test_cycles = if test {
                    voice.test_cycles.saturating_add(1)
                } else {
                    0
                };
                // The held cells float high; the latch shifts them from the next cycle.
                if voice.test_cycles >= self.params.noise_settle.value {
                    voice.lfsr = LFSR_ONES;
                }
                let bit19 = voice.acc & BIT19;
                voice.pulse = (voice.acc >> 12) as u16 >= u16::from_le_bytes(voice.pw);
                voice.acc = (voice.acc + u32::from(u16::from_le_bytes(voice.freq))) & 0xFF_FFFF;
                voice.shift_phase1 = bit19 == 0 && voice.acc & BIT19 != 0;
            }
            let rose = core::array::from_fn::<bool, 3, _>(|v| {
                before[v] & MSB == 0 && self.voices[v].acc & MSB != 0
            });
            for (v, voice) in self.voices.iter_mut().enumerate() {
                let synced = voice.control & SYNC != 0 && rose[(v + 2) % 3];
                if voice.control & TEST != 0 || synced {
                    voice.acc = 0;
                }
            }
            if self.model == Model::Mos6581 {
                // The 6581's saw MSB is unlatched: a low combined output bit 11 pulls it down.
                for v in 0..3 {
                    if self.voices[v].control & SAW != 0 && self.waveform(v) & 0x800 == 0 {
                        self.voices[v].acc &= !MSB;
                    }
                }
            }
            for v in 0..3 {
                if self.voices[v].control & WAVEFORMS != 0 {
                    self.voices[v].held = self.selector(v);
                    self.voices[v].unselected_cycles = 0;
                } else {
                    let voice = &mut self.voices[v];
                    voice.unselected_cycles = voice.unselected_cycles.saturating_add(1);
                    if voice.unselected_cycles >= self.params.waveform0_fade.value {
                        voice.held = 0;
                    }
                }
            }
            self.out = self.mix();
        }
        self.bus_age = self.bus_age.saturating_add(cycles);
        if self.bus_age >= self.params.bus_fade.value {
            self.bus = 0;
        }
    }

    /// Connects pin `pot` (0 = POTX, 1 = POTY) to a paddle at `position`, or opens it with
    /// `None`. It is sampled from the next conversion.
    pub fn set_pot(&mut self, pot: usize, position: Option<u8>) {
        self.pot_inputs[pot] = position;
    }

    /// One φ2 cycle of the paddle ADCs: the pins charge while counter bit 8 is clear and latch
    /// the count when they cross the threshold; an open pin latches $FF at the window's end.
    fn convert_pots(&mut self) {
        if let Ok(count) = u8::try_from(self.pot_counter) {
            for (latch, input) in self.pots.iter_mut().zip(self.pot_inputs) {
                if count == input.unwrap_or(0xFF) {
                    *latch = count;
                }
            }
        }
        self.pot_counter = (self.pot_counter + 1) % 0x200;
    }

    /// The audio output after the last cycle, in volts, DC included.
    pub fn output(&self) -> f32 {
        self.out as f32
    }

    /// Runs the voices' DAC outputs through the filter, mixer and volume stage. The envelope
    /// DAC's 0 bits pull a voice to the waveform DAC's zero level, so a silent voice sits there,
    /// apart from the envelope DAC's leak; a muted voice sits there exactly.
    fn mix(&mut self) -> f64 {
        let zero = self.wave_dac[usize::from(self.params.voice_dc.value)];
        let volts = self.params.voice_volts.value;
        let voices = core::array::from_fn(|v| {
            let wave = self.wave_dac[usize::from(self.waveform(v))];
            let env = match self.muted[v] {
                true => 0.0,
                false => self.env_dac[usize::from(self.envelope(v))],
            };
            volts.zero + volts.range * (wave - zero) * env
        });
        self.filter.clock(voices, self.filter_regs)
    }

    /// Voice `voice`'s (0–2) 8-bit envelope counter, the envelope DAC's input.
    pub fn envelope(&self, voice: usize) -> u8 {
        self.voices[voice].env.counter
    }

    /// Voice `voice`'s (0–2) 12-bit waveform output, the waveform DAC's input.
    pub fn waveform(&self, voice: usize) -> u16 {
        if self.voices[voice].control & WAVEFORMS == 0 {
            return self.voices[voice].held;
        }
        self.selector(voice)
    }

    /// The waveform selector's output: the AND of the selected waveforms, pulled down.
    fn selector(&self, voice: usize) -> u16 {
        let source = &self.voices[(voice + 2) % 3];
        let and = self.voices[voice].waveform(source.acc & MSB != 0);
        let combination = match self.voices[voice].control & TSP {
            0x30 => 0,
            0x50 => 1,
            0x60 => 2,
            0x70 => 3,
            _ => return and,
        };
        self.combined[combination][usize::from(and)]
    }
}
