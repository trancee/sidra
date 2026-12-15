//! The high-level player (spec §2.2): a PSID tune on an emulated C64, rendered to stereo.

use core::time::Duration;

use sidra_machine::session::{Hardware, LoadError, Overrides, Session};
use sidra_machine::vic::Standard;
use sidra_machine::{Config as MachineConfig, PowerLine, Roms};
use sidra_sid::Model;
use sidra_sidfile::{SidFile, SidModel};

use alloc::vec::Vec;

use crate::{Dither, SidBank};

/// The player's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// The output sample rate in Hz, within [`Config::RATES`].
    pub rate: u32,
    /// Seeds the 16-bit dither.
    pub seed: u64,
    /// SID model, video standard and chip-revision overrides of the tune's own.
    pub overrides: Overrides,
}

impl Config {
    /// The supported output rates in Hz: the resampler's ÷8 first stage needs the rate below
    /// the φ2 clock / 8 (123.2 kHz on PAL).
    pub const RATES: core::ops::RangeInclusive<u32> = 8_000..=96_000;
    /// The output rate when none is set.
    pub const DEFAULT_RATE: u32 = 48_000;
}

impl Default for Config {
    fn default() -> Self {
        Self {
            rate: Self::DEFAULT_RATE,
            seed: 0,
            overrides: Overrides::default(),
        }
    }
}

/// Plays one tune at a time.
pub struct Player {
    roms: Roms,
    config: Config,
    session: Option<Session<SidBank>>,
    /// The session as loaded, which seeking back restores.
    start: Option<Session<SidBank>>,
    /// Frames rendered since the load.
    position: u64,
    /// The muted (chip, voice) pairs, which seeking back reapplies.
    muted: Vec<(usize, usize)>,
    /// The loaded tune's φ2 clock in Hz.
    clock: u32,
    dither: Dither,
}

impl Player {
    pub fn new(roms: Roms, config: Config) -> Self {
        Self {
            roms,
            config,
            session: None,
            start: None,
            position: 0,
            muted: Vec::new(),
            clock: PowerLine::PAL.clock_hz,
            dither: Dither::new(config.seed),
        }
    }

    /// Boots a machine for `tune` and starts its 1-based `song`; rendering starts there.
    pub fn load(&mut self, tune: &SidFile, song: u16) -> Result<(), LoadError> {
        let hardware = Hardware::for_tune(tune, self.config.overrides);
        let clock = match hardware.standard {
            Standard::Pal => PowerLine::PAL.clock_hz,
            Standard::Ntsc => PowerLine::NTSC.clock_hz,
        };
        let model = match hardware.sid_model {
            SidModel::Mos8580 => Model::Mos8580,
            _ => Model::Mos6581,
        };
        let mut session = Session::new(
            self.roms.clone(),
            MachineConfig::default(),
            hardware,
            SidBank::new(&[model]),
            (),
            tune,
            song,
        )?;
        // Audio starts with the tune, after the boot.
        session
            .machine_mut()
            .sid_mut()
            .start_audio(clock, self.config.rate);
        self.start = Some(session.clone());
        self.session = Some(session);
        self.position = 0;
        self.muted.clear();
        self.clock = clock;
        self.dither = Dither::new(self.config.seed);
        Ok(())
    }

    /// Fills `out` with interleaved L, R frames and returns how many; silence before a tune
    /// is loaded.
    pub fn render(&mut self, out: &mut [f32]) -> usize {
        let frames = out.len() / 2;
        let Some(session) = &mut self.session else {
            out.fill(0.0);
            self.position += frames as u64;
            return frames;
        };
        let rate = u64::from(self.config.rate);
        let clock = u64::from(self.clock);
        let mut done = 0;
        while done < frames {
            let machine = session.machine_mut();
            done += machine
                .sid_mut()
                .take_frames(&mut out[2 * done..2 * frames]);
            if done < frames {
                let missing = (frames - done) as u64;
                machine.run((missing * clock).div_ceil(rate));
            }
        }
        self.position += frames as u64;
        frames
    }

    /// Mutes or unmutes voice `voice` (0–2) of chip `chip` (0-based) in the loaded tune; the
    /// voice's oscillator still syncs and ring-modulates (spec §3.14 `play` keys, T2 stems).
    /// The frames that `length` lasts on the loaded tune: whole cycles at its clock, then the
    /// nearest sample.
    pub fn frames(&self, length: Duration) -> u64 {
        let clock = u128::from(self.clock);
        let cycles = (length.as_nanos() * clock + 500_000_000) / 1_000_000_000;
        let frames = (2 * cycles * u128::from(self.config.rate) + clock) / (2 * clock);
        u64::try_from(frames).unwrap_or(u64::MAX)
    }

    pub fn set_muted(&mut self, chip: usize, voice: usize, muted: bool) {
        self.muted.retain(|&pair| pair != (chip, voice));
        if muted {
            self.muted.push((chip, voice));
        }
        if let Some(session) = &mut self.session {
            session
                .machine_mut()
                .sid_mut()
                .set_muted(chip, voice, muted);
        }
    }

    /// Frames rendered since the tune was loaded.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Moves to `frame` frames after the load, exactly where playing from the load would be:
    /// back by restoring the loaded session, then forward by rendering and discarding. Mutes
    /// carry over; the 16-bit dither does not rewind.
    pub fn seek(&mut self, frame: u64) {
        if frame < self.position
            && let (Some(session), Some(start)) = (&mut self.session, &self.start)
        {
            *session = start.clone();
            for &(chip, voice) in &self.muted {
                session.machine_mut().sid_mut().set_muted(chip, voice, true);
            }
            self.position = 0;
        }
        let mut discard = [0.0; 2 * 256];
        while self.position < frame {
            let n = (frame - self.position).min(256) as usize;
            self.render(&mut discard[..2 * n]);
        }
    }

    /// Like [`Player::render`], quantised to 16 bits with the seeded TPDF dither.
    pub fn render_s16(&mut self, out: &mut [i16]) -> usize {
        let mut samples = alloc::vec![0.0; out.len()];
        let frames = self.render(&mut samples);
        for (to, &from) in out.iter_mut().zip(&samples) {
            *to = self.dither.quantise(from);
        }
        frames
    }
}
