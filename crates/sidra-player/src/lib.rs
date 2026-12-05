//! High-level player API: resampler and multi-SID mixing.

#![no_std]

extern crate alloc;

mod resampler;

pub use resampler::Resampler;

use alloc::vec::Vec;
use sidra_sid::{Model, Sid};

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
}

impl SidBank {
    /// One chip per model: chip 0 at `$D400`, the rest at the machine's extra SID addresses.
    pub fn new(models: &[Model]) -> Self {
        Self {
            chips: models.iter().map(|&model| Sid::new(model)).collect(),
            cycle: 0,
        }
    }

    /// Chip `chip`, for its outputs.
    pub fn chip(&self, chip: usize) -> &Sid {
        &self.chips[chip]
    }
}

impl sidra_machine::Sid for SidBank {
    fn catch_up(&mut self, cycle: u64) {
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
