//! SID 6581/8580: digital and analog model, board stage and parameter registry.

#![no_std]

extern crate alloc;

/// The SID revision; they differ in filter, waveform and DAC behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Mos6581,
    Mos8580,
}

/// Accumulator MSB, the sync and ring source bit.
const MSB: u32 = 0x80_0000;

/// Control register bits.
const SYNC: u8 = 0x02;
const RING: u8 = 0x04;
const TEST: u8 = 0x08;
const TRI: u8 = 0x10;
const SAW: u8 = 0x20;
const PULSE: u8 = 0x40;
/// The waveform selectors implemented so far: triangle, saw and pulse.
const WAVEFORMS: u8 = 0x70;

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// The frequency, low byte first.
    freq: [u8; 2],
    /// The pulse width, low byte first; the high byte keeps 4 bits.
    pw: [u8; 2],
    control: u8,
    /// The latched pulse comparator, one cycle behind the accumulator.
    pulse: bool,
    /// The 24-bit phase accumulator.
    acc: u32,
}

impl Voice {
    /// The waveform output; `source_msb` is the ring source's accumulator MSB.
    fn waveform(&self, source_msb: bool) -> u16 {
        if self.control & WAVEFORMS == 0 {
            return 0;
        }
        let mut out = 0xFFF;
        if self.control & SAW != 0 {
            out &= (self.acc >> 12) as u16;
        }
        if self.control & TRI != 0 {
            let ring = self.control & RING != 0 && source_msb;
            let fold = if (self.acc & MSB != 0) != ring {
                0x7FF
            } else {
                0
            };
            out &= ((((self.acc >> 12) as u16) ^ fold) & 0x7FF) << 1;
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
    voices: [Voice; 3],
}

impl Sid {
    pub fn new(model: Model) -> Self {
        Self {
            model,
            voices: [Voice::default(); 3],
        }
    }

    /// Writes register `reg` (`$00–$1F`); it takes effect from the next cycle.
    pub fn write(&mut self, reg: u8, value: u8) {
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
            _ => {}
        }
    }

    /// Reads register `reg`: OSC3 at `$1B`.
    pub fn read(&mut self, reg: u8) -> u8 {
        match reg {
            0x1B => (self.waveform(2) >> 4) as u8,
            _ => 0,
        }
    }

    /// Runs `cycles` φ2 cycles.
    pub fn clock(&mut self, cycles: u32) {
        for _ in 0..cycles {
            let before = self.voices.map(|voice| voice.acc);
            for voice in &mut self.voices {
                voice.pulse = (voice.acc >> 12) as u16 >= u16::from_le_bytes(voice.pw);
                voice.acc = (voice.acc + u32::from(u16::from_le_bytes(voice.freq))) & 0xFF_FFFF;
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
        }
    }

    /// Voice `voice`'s (0–2) 12-bit waveform output, the waveform DAC's input.
    pub fn waveform(&self, voice: usize) -> u16 {
        let source = &self.voices[(voice + 2) % 3];
        self.voices[voice].waveform(source.acc & MSB != 0)
    }
}
