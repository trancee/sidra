//! The `play` keys (spec §3.14): what each key press asks of the jukebox, and the state the
//! display shows that only the keys change.

/// A key press, independent of the terminal library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Up,
    Down,
    Left,
    Right,
    /// Ctrl-C, which raw mode delivers as a key.
    Interrupt,
}

/// What a key asks of the emulation thread, or of the player as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Move by this many seconds within the subtune.
    Seek(i64),
    Next,
    Previous,
    /// Toggle voice `voice` (0–2) of chip `chip` (0-based).
    Mute {
        chip: usize,
        voice: usize,
    },
    Loop(bool),
    Quit,
}

/// The key-driven state: the selected chip, pause, loop and help.
#[derive(Debug, PartialEq, Eq)]
pub struct Deck {
    chips: usize,
    /// The chip that `1`–`3` mute, 0-based.
    pub chip: usize,
    pub paused: bool,
    pub looping: bool,
    pub help: bool,
}

impl Deck {
    /// The state at start-up for a tune with `chips` SIDs.
    pub fn new(chips: usize, looping: bool) -> Self {
        Self {
            chips,
            chip: 0,
            paused: false,
            looping,
            help: false,
        }
    }

    /// Applies `key`, returning what it asks of the emulation thread.
    pub fn press(&mut self, key: Key) -> Option<Command> {
        match key {
            Key::Char('q') | Key::Interrupt => Some(Command::Quit),
            Key::Left => Some(Command::Seek(-10)),
            Key::Right => Some(Command::Seek(10)),
            Key::Down => Some(Command::Next),
            Key::Up => Some(Command::Previous),
            Key::Char(' ') => {
                self.paused = !self.paused;
                None
            }
            Key::Char('l') => {
                self.looping = !self.looping;
                Some(Command::Loop(self.looping))
            }
            Key::Char('?') => {
                self.help = !self.help;
                None
            }
            Key::Char('c') => {
                self.chip = (self.chip + 1) % self.chips;
                None
            }
            Key::Char(digit @ '1'..='3') => Some(Command::Mute {
                chip: self.chip,
                voice: usize::from(digit as u8 - b'1'),
            }),
            Key::Char(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands that pressing `keys` in turn sends.
    fn press(deck: &mut Deck, keys: impl IntoIterator<Item = Key>) -> Vec<Command> {
        keys.into_iter().filter_map(|key| deck.press(key)).collect()
    }

    #[test]
    fn q_and_ctrl_c_quit() {
        let mut deck = Deck::new(1, false);

        assert_eq!(
            press(&mut deck, [Key::Char('q'), Key::Interrupt]),
            [Command::Quit, Command::Quit]
        );
    }

    #[test]
    fn the_arrows_seek_ten_seconds_and_change_subtune() {
        let mut deck = Deck::new(1, false);

        assert_eq!(
            press(&mut deck, [Key::Left, Key::Right, Key::Down, Key::Up]),
            [
                Command::Seek(-10),
                Command::Seek(10),
                Command::Next,
                Command::Previous
            ]
        );
    }

    #[test]
    fn space_pauses_and_resumes_without_a_command() {
        let mut deck = Deck::new(1, false);

        assert_eq!(press(&mut deck, [Key::Char(' ')]), []);
        assert!(deck.paused);
        press(&mut deck, [Key::Char(' ')]);
        assert!(!deck.paused);
    }

    #[test]
    fn l_toggles_the_loop() {
        let mut deck = Deck::new(1, true);

        assert_eq!(
            press(&mut deck, [Key::Char('l'), Key::Char('l')]),
            [Command::Loop(false), Command::Loop(true)]
        );
        assert!(deck.looping);
    }

    #[test]
    fn question_mark_toggles_the_help() {
        let mut deck = Deck::new(1, false);

        assert_eq!(press(&mut deck, [Key::Char('?')]), []);
        assert!(deck.help);
        press(&mut deck, [Key::Char('?')]);
        assert!(!deck.help);
    }

    #[test]
    fn digits_mute_voices_on_the_chip_that_c_selects_in_turn() {
        let mut deck = Deck::new(2, false);

        assert_eq!(
            press(
                &mut deck,
                [
                    Key::Char('1'),
                    Key::Char('c'),
                    Key::Char('2'),
                    Key::Char('c'),
                    Key::Char('3'),
                ]
            ),
            [
                Command::Mute { chip: 0, voice: 0 },
                Command::Mute { chip: 1, voice: 1 },
                Command::Mute { chip: 0, voice: 2 },
            ]
        );
    }

    #[test]
    fn c_keeps_the_only_chip_selected() {
        let mut deck = Deck::new(1, false);

        press(&mut deck, [Key::Char('c')]);

        assert_eq!(deck.chip, 0);
    }

    #[test]
    fn other_keys_do_nothing() {
        let mut deck = Deck::new(1, false);

        assert_eq!(press(&mut deck, [Key::Char('x'), Key::Char('4')]), []);
        assert_eq!(deck, Deck::new(1, false));
    }
}
