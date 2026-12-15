//! Subtune advance, looping, seeking and muting for `play` (spec §3.14), on the emulation
//! thread: the keys' commands applied to a tune that renders frames.

use crate::keys::Command;

/// A tune the jukebox can play: the loaded subtune's frames, where they are, and its voices.
pub trait Tune {
    type Error;
    /// Loads subtune `song` (1-based), returning its length in frames when known. Unmutes
    /// every voice.
    fn load(&mut self, song: u16) -> Result<Option<u64>, Self::Error>;
    /// Renders `out.len() / 2` interleaved stereo frames.
    fn render(&mut self, out: &mut [f32]);
    /// Frames rendered since the subtune was loaded.
    fn position(&self) -> u64;
    /// Moves to `frame` frames after the load, keeping the mutes.
    fn seek(&mut self, frame: u64);
    /// Mutes or unmutes voice `voice` (0–2) of chip `chip` (0-based).
    fn set_muted(&mut self, chip: usize, voice: usize, muted: bool);
}

/// Plays a tune's subtunes in turn from a starting one, stopping after the last.
pub struct Jukebox<T> {
    tune: T,
    songs: u16,
    song: u16,
    length: Option<u64>,
    /// Frames per second.
    rate: u64,
    looping: bool,
    /// The muted (chip, voice) pairs, kept across subtunes.
    muted: Vec<(usize, usize)>,
    ended: bool,
}

impl<T: Tune> Jukebox<T> {
    /// Loads `song` of `songs` on `tune`, at `rate` frames per second, with `muted` voices.
    pub fn new(
        tune: T,
        songs: u16,
        song: u16,
        rate: u32,
        looping: bool,
        muted: &[(usize, usize)],
    ) -> Result<Self, T::Error> {
        let mut jukebox = Self {
            tune,
            songs,
            song,
            length: None,
            rate: u64::from(rate),
            looping,
            muted: muted.to_vec(),
            ended: false,
        };
        jukebox.load(song)?;
        Ok(jukebox)
    }

    /// Loads `song` and mutes the muted voices on it.
    fn load(&mut self, song: u16) -> Result<(), T::Error> {
        self.length = self.tune.load(song)?;
        self.song = song;
        for &(chip, voice) in &self.muted {
            self.tune.set_muted(chip, voice, true);
        }
        Ok(())
    }

    /// What reaching the subtune's end does: repeat it, or move to the next.
    fn end(&mut self) -> Result<(), T::Error> {
        if self.looping {
            self.tune.seek(0);
            Ok(())
        } else {
            self.next()
        }
    }

    /// The next subtune; past the last, the first when looping, else the end.
    fn next(&mut self) -> Result<(), T::Error> {
        if self.song < self.songs {
            self.load(self.song + 1)
        } else if self.looping {
            self.load(1)
        } else {
            self.ended = true;
            Ok(())
        }
    }

    /// The playing subtune, 1-based.
    pub fn song(&self) -> u16 {
        self.song
    }

    /// Frames into the playing subtune.
    pub fn position(&self) -> u64 {
        self.tune.position()
    }

    /// Whether voice `voice` of chip `chip` is muted.
    pub fn is_muted(&self, chip: usize, voice: usize) -> bool {
        self.muted.contains(&(chip, voice))
    }

    /// Applies a key's command; `Quit` is the caller's.
    pub fn apply(&mut self, command: Command) -> Result<(), T::Error> {
        match command {
            Command::Seek(seconds) => {
                let target = self
                    .tune
                    .position()
                    .saturating_add_signed(seconds * self.rate as i64);
                if self.length.is_some_and(|length| target >= length) {
                    return self.end();
                }
                self.tune.seek(target);
            }
            Command::Next => return self.next(),
            Command::Previous if self.song > 1 => return self.load(self.song - 1),
            Command::Previous => self.tune.seek(0),
            Command::Mute { chip, voice } => {
                let muted = !self.is_muted(chip, voice);
                self.muted.retain(|&pair| pair != (chip, voice));
                if muted {
                    self.muted.push((chip, voice));
                }
                self.tune.set_muted(chip, voice, muted);
            }
            Command::Loop(looping) => self.looping = looping,
            Command::Quit => {}
        }
        Ok(())
    }

    /// Renders up to `out.len() / 2` frames, moving on at each subtune's end; fewer once the
    /// last has ended.
    pub fn render(&mut self, out: &mut [f32]) -> Result<usize, T::Error> {
        let frames = out.len() / 2;
        let mut done = 0;
        while done < frames && !self.ended {
            let left = self
                .length
                .map_or(u64::MAX, |length| length - self.tune.position());
            if left == 0 {
                self.end()?;
                continue;
            }
            let n = (frames - done).min(usize::try_from(left).unwrap_or(usize::MAX));
            self.tune.render(&mut out[2 * done..2 * (done + n)]);
            done += n;
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Subtunes of the given lengths whose frames are (song, position).
    struct Fake {
        lengths: Vec<Option<u64>>,
        song: u16,
        position: u64,
        muted: Vec<(usize, usize)>,
    }

    impl Tune for Fake {
        type Error = ();
        fn load(&mut self, song: u16) -> Result<Option<u64>, ()> {
            self.song = song;
            self.position = 0;
            self.muted.clear();
            Ok(self.lengths[usize::from(song) - 1])
        }
        fn render(&mut self, out: &mut [f32]) {
            for frame in out.chunks_mut(2) {
                frame.copy_from_slice(&[f32::from(self.song), self.position as f32]);
                self.position += 1;
            }
        }
        fn position(&self) -> u64 {
            self.position
        }
        fn seek(&mut self, frame: u64) {
            self.position = frame;
        }
        fn set_muted(&mut self, chip: usize, voice: usize, muted: bool) {
            self.muted.retain(|&pair| pair != (chip, voice));
            if muted {
                self.muted.push((chip, voice));
            }
        }
    }

    /// A jukebox at 1 frame per second over subtunes of `lengths`, starting at `song`.
    fn jukebox(lengths: &[Option<u64>], song: u16, looping: bool) -> Jukebox<Fake> {
        let fake = Fake {
            lengths: lengths.to_vec(),
            song: 0,
            position: 0,
            muted: Vec::new(),
        };
        Jukebox::new(fake, lengths.len() as u16, song, 1, looping, &[]).unwrap()
    }

    /// Renders up to `frames` frames as (song, position) pairs.
    fn play(jukebox: &mut Jukebox<Fake>, frames: usize) -> Vec<(u16, u64)> {
        let mut out = vec![0.0; 2 * frames];
        let n = jukebox.render(&mut out).unwrap();
        out[..2 * n]
            .chunks(2)
            .map(|f| (f[0] as u16, f[1] as u64))
            .collect()
    }

    #[test]
    fn each_subtune_plays_to_its_length_then_the_next_until_the_last_ends() {
        let mut jukebox = jukebox(&[Some(9), Some(2), Some(1)], 2, false);

        assert_eq!(play(&mut jukebox, 5), [(2, 0), (2, 1), (3, 0)]);
        assert_eq!(play(&mut jukebox, 5), []);
    }

    #[test]
    fn looping_repeats_the_subtune() {
        let mut jukebox = jukebox(&[Some(2), Some(9)], 1, true);

        assert_eq!(
            play(&mut jukebox, 5),
            [(1, 0), (1, 1), (1, 0), (1, 1), (1, 0)]
        );
    }

    #[test]
    fn l_turns_the_loop_on_and_off() {
        let mut jukebox = jukebox(&[Some(1), Some(1)], 1, false);

        jukebox.apply(Command::Loop(true)).unwrap();
        assert_eq!(play(&mut jukebox, 2), [(1, 0), (1, 0)]);
        jukebox.apply(Command::Loop(false)).unwrap();
        assert_eq!(play(&mut jukebox, 2), [(2, 0)]);
    }

    #[test]
    fn a_subtune_of_unknown_length_plays_on() {
        let mut jukebox = jukebox(&[None], 1, false);

        assert_eq!(play(&mut jukebox, 1000).len(), 1000);
    }

    #[test]
    fn next_and_previous_load_the_neighbouring_subtunes_from_their_start() {
        let mut jukebox = jukebox(&[None, None, None], 2, false);
        play(&mut jukebox, 3);

        jukebox.apply(Command::Next).unwrap();
        assert_eq!(play(&mut jukebox, 1), [(3, 0)]);
        jukebox.apply(Command::Previous).unwrap();
        jukebox.apply(Command::Previous).unwrap();
        assert_eq!(play(&mut jukebox, 1), [(1, 0)]);
        assert_eq!((jukebox.song(), jukebox.position()), (1, 1));
    }

    #[test]
    fn previous_on_the_first_subtune_restarts_it() {
        let mut jukebox = jukebox(&[None, None], 1, false);
        play(&mut jukebox, 3);

        jukebox.apply(Command::Previous).unwrap();

        assert_eq!(play(&mut jukebox, 1), [(1, 0)]);
    }

    #[test]
    fn next_on_the_last_subtune_stops_or_with_the_loop_wraps_to_the_first() {
        let mut stopping = jukebox(&[None, None], 2, false);
        let mut looping = jukebox(&[None, None], 2, true);

        stopping.apply(Command::Next).unwrap();
        looping.apply(Command::Next).unwrap();

        assert_eq!(play(&mut stopping, 1), []);
        assert_eq!(play(&mut looping, 1), [(1, 0)]);
    }

    #[test]
    fn seeking_moves_ten_seconds_at_a_time_and_stops_at_the_start() {
        let mut jukebox = jukebox(&[None], 1, false);
        play(&mut jukebox, 5);

        jukebox.apply(Command::Seek(10)).unwrap();
        assert_eq!(play(&mut jukebox, 1), [(1, 15)]);
        jukebox.apply(Command::Seek(-10)).unwrap();
        jukebox.apply(Command::Seek(-10)).unwrap();
        assert_eq!(play(&mut jukebox, 1), [(1, 0)]);
    }

    #[test]
    fn seeking_past_the_end_moves_on_as_reaching_it_would() {
        let mut advancing = jukebox(&[Some(15), Some(9)], 1, false);
        let mut looping = jukebox(&[Some(15), Some(9)], 1, true);

        for jukebox in [&mut advancing, &mut looping] {
            jukebox.apply(Command::Seek(10)).unwrap();
            jukebox.apply(Command::Seek(10)).unwrap();
        }

        assert_eq!(play(&mut advancing, 1), [(2, 0)]);
        assert_eq!(play(&mut looping, 1), [(1, 0)]);
    }

    #[test]
    fn mutes_toggle_and_carry_over_to_the_next_subtune() {
        let fake = Fake {
            lengths: vec![Some(1), Some(1)],
            song: 0,
            position: 0,
            muted: Vec::new(),
        };
        let mut jukebox = Jukebox::new(fake, 2, 1, 1, false, &[(0, 0), (0, 1)]).unwrap();

        jukebox.apply(Command::Mute { chip: 0, voice: 1 }).unwrap();
        jukebox.apply(Command::Mute { chip: 0, voice: 2 }).unwrap();
        play(&mut jukebox, 2);

        assert_eq!(jukebox.song(), 2);
        assert_eq!(jukebox.tune.muted, [(0, 0), (0, 2)]);
        assert!(jukebox.is_muted(0, 2) && !jukebox.is_muted(0, 1));
    }

    #[test]
    fn quit_is_left_to_the_caller() {
        let mut jukebox = jukebox(&[None], 1, false);

        jukebox.apply(Command::Quit).unwrap();

        assert_eq!(play(&mut jukebox, 1), [(1, 0)]);
    }
}
