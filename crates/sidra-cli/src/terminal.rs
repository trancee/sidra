//! The terminal side of `play`: raw mode, key events and redrawing the display block.

use std::io::{self, Write};
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{cursor, queue, terminal};

use crate::keys::Key;

/// Raw mode on the terminal, restored when dropped (also while unwinding from a panic).
pub struct Raw;

impl Raw {
    pub fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        Ok(Self)
    }

    /// The keys pressed since the last call, without waiting.
    pub fn keys(&self) -> Vec<Key> {
        let mut keys = Vec::new();
        while event::poll(Duration::ZERO).unwrap_or(false) {
            if let Ok(Event::Key(press)) = event::read()
                && press.kind == KeyEventKind::Press
            {
                keys.extend(match press.code {
                    KeyCode::Char('c') if press.modifiers.contains(KeyModifiers::CONTROL) => {
                        Some(Key::Interrupt)
                    }
                    KeyCode::Char(c) => Some(Key::Char(c)),
                    KeyCode::Up => Some(Key::Up),
                    KeyCode::Down => Some(Key::Down),
                    KeyCode::Left => Some(Key::Left),
                    KeyCode::Right => Some(Key::Right),
                    _ => None,
                });
            }
        }
        keys
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
    }
}

/// A block of lines redrawn in place on stderr.
#[derive(Default)]
pub struct Block {
    /// Lines drawn last time; the cursor is on the last one.
    lines: u16,
}

impl Block {
    /// Replaces the block with `text`'s lines, leaving the cursor at the end of the last.
    pub fn draw(&mut self, text: &str) -> io::Result<()> {
        let mut err = io::stderr().lock();
        if self.lines > 1 {
            queue!(err, cursor::MoveUp(self.lines - 1))?;
        }
        queue!(
            err,
            cursor::MoveToColumn(0),
            terminal::Clear(terminal::ClearType::FromCursorDown)
        )?;
        let lines: Vec<&str> = text.lines().collect();
        write!(err, "{}", lines.join("\r\n"))?;
        self.lines = lines.len() as u16;
        err.flush()
    }
}
