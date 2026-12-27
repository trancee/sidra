//! High-level player API: resampler and multi-SID mixing.

#![no_std]

extern crate alloc;

mod dither;
mod length;
mod player;
mod preset;
mod resampler;

pub use dither::Dither;
pub use length::{LengthSource, SongLength};
pub use player::{Config, Player};
pub use preset::{CombinedPreset, FilterPreset, Preset};
pub use resampler::Resampler;

use alloc::vec::Vec;
use sidra_sid::{Board, BoardKind, Model, Sid, registry};

/// The most cycles clocked per call into a chip; `Sid::clock` takes a `u32`.
const CATCH_UP_CHUNK: u64 = 0x1_0000;

/// The machine's SIDs, clocked lazily through [`sidra_machine::Sid`]: every access first
/// catches all chips up to the access cycle, so a write takes effect from the next cycle and a
/// read sees the state before its cycle's update (OSC3 is sampled at φ2-low).
#[derive(Clone)]
pub struct SidBank {
    chips: Vec<Sid>,
    /// The cycle every chip has been clocked up to.
    cycle: u64,
    audio: Option<Audio>,
}

/// Each chip's board stage and resampler, and the stereo frames rendered but not yet taken.
#[derive(Clone)]
struct Audio {
    boards: Vec<Board>,
    resamplers: Vec<Resampler>,
    /// One chip's resampled output, reused per cycle.
    stem: Vec<f32>,
    /// Interleaved L, R.
    frames: Vec<f32>,
}

impl SidBank {
    /// One chip per model: chip 0 at `$D400`, the rest at the machine's extra SID addresses.
    pub fn new(models: &[Model]) -> Self {
        Self {
            chips: models.iter().map(|&model| Sid::new(model)).collect(),
            cycle: 0,
            audio: None,
        }
    }

    /// From the next cycle on, also runs each chip's board stage and resamples it from
    /// `clock` Hz to `rate` Hz into stereo frames, for [`SidBank::take_frames`]. The chips'
    /// filters and the boards run at `clock`, so their cutoffs stay in hertz. Each board starts
    /// settled on its chip's current output, as though powered on with it.
    pub fn start_audio(&mut self, clock: u32, rate: u32) {
        for chip in &mut self.chips {
            chip.set_clock(clock);
        }
        self.audio = Some(Audio {
            boards: self
                .chips
                .iter()
                .map(|chip| {
                    let mut board = Board::new(BoardKind::for_model(chip.model()));
                    board.set_clock(clock);
                    board.settle(chip.output());
                    board
                })
                .collect(),
            resamplers: self
                .chips
                .iter()
                .map(|_| Resampler::new(clock, rate))
                .collect(),
            stem: Vec::new(),
            frames: Vec::new(),
        });
    }

    /// Mutes or unmutes voice `voice` (0–2) of chip `chip`, if the bank has that chip.
    pub fn set_muted(&mut self, chip: usize, voice: usize, muted: bool) {
        if let Some(sid) = self.chips.get_mut(chip) {
            sid.set_muted(voice, muted);
        }
    }

    /// Moves the oldest rendered frames into `out` (interleaved L, R) and returns how many;
    /// none before [`SidBank::start_audio`].
    pub fn take_frames(&mut self, out: &mut [f32]) -> usize {
        let Some(audio) = &mut self.audio else {
            return 0;
        };
        let n = out.len().min(audio.frames.len()) & !1;
        out[..n].copy_from_slice(&audio.frames[..n]);
        audio.frames.drain(..n);
        n / 2
    }

    /// Chip `chip`, for its outputs.
    pub fn chip(&self, chip: usize) -> &Sid {
        &self.chips[chip]
    }
}

impl sidra_machine::Sid for SidBank {
    fn catch_up(&mut self, cycle: u64) {
        if let Some(audio) = &mut self.audio {
            let gain = registry::OUTPUT_GAIN.value;
            for _ in self.cycle..cycle {
                let mut sum = 0.0;
                for (c, chip) in self.chips.iter_mut().enumerate() {
                    chip.clock(1);
                    let volts = audio.boards[c].clock(chip.output());
                    audio.stem.clear();
                    audio.resamplers[c].push(&[(f64::from(volts) * gain) as f32], &mut audio.stem);
                    sum += audio.stem.first().copied().unwrap_or(0.0);
                }
                // Every chip is centered until panning (M8), each channel divided by the chip
                // count; the chips' resamplers emit in lock-step.
                if !audio.stem.is_empty() {
                    let mix = sum / self.chips.len() as f32;
                    audio.frames.extend([mix, mix]);
                }
            }
            self.cycle = self.cycle.max(cycle);
            return;
        }
        while self.cycle < cycle {
            let step = (cycle - self.cycle).min(CATCH_UP_CHUNK);
            for chip in &mut self.chips {
                chip.clock(step as u32);
            }
            self.cycle += step;
        }
    }

    fn read(&mut self, chip: u8, reg: u8) -> u8 {
        self.chips[usize::from(chip)].read(reg)
    }

    fn write(&mut self, chip: u8, reg: u8, value: u8) {
        self.chips[usize::from(chip)].write(reg, value);
    }
}
