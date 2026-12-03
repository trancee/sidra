//! The SID-write stream as text (spec §3.14): sidra's native format, which declares its
//! schema version (Constitution C6), and VICE's `-sounddev dump` format
//! (`docs/VICE_sound_dump_format.txt`, Constitution C10).
//!
//! Native, version 1: the line `sidra-dump 1`, then one line per write,
//! `<cycle> <chip> <register> <value>` in decimal, with the cycle counted from the load.
//!
//! VICE: one line per write, `<delta> <register> <value>` in decimal, with the delta counted
//! from the previous write (the first from the load) and no chip column.

use core::fmt::{self, Write};

use alloc::vec::Vec;

use crate::Observer;

/// The native format's schema version.
pub const VERSION: u32 = 1;

/// One SID register write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    /// Cycles since the load.
    pub cycle: u64,
    /// The SID's index: 0 is SID #1.
    pub chip: u8,
    /// The register offset within the chip.
    pub reg: u8,
    /// The byte written.
    pub value: u8,
}

/// An observer that keeps every SID write, timed in machine cycles.
#[derive(Clone, Debug, Default)]
pub struct Dump(pub Vec<Record>);

impl Observer for Dump {
    fn sid_write(&mut self, cycle: u64, chip: u8, reg: u8, value: u8) {
        self.0.push(Record {
            cycle,
            chip,
            reg,
            value,
        });
    }
}

/// Writes `records` in the native format.
pub fn write(records: &[Record], out: &mut impl Write) -> fmt::Result {
    writeln!(out, "sidra-dump {VERSION}")?;
    for r in records {
        writeln!(out, "{} {} {} {}", r.cycle, r.chip, r.reg, r.value)?;
    }
    Ok(())
}

/// Writes `records` in VICE's format, folding every chip onto one register range.
pub fn write_vice(records: &[Record], out: &mut impl Write) -> fmt::Result {
    let mut last = 0;
    for r in records {
        writeln!(out, "{} {} {}", r.cycle - last, r.reg, r.value)?;
        last = r.cycle;
    }
    Ok(())
}

/// Why a dump could not be read, and on which line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadError {
    /// The 1-based line number.
    pub line: usize,
    pub kind: ReadErrorKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReadErrorKind {
    /// The first line is not `sidra-dump <version>`.
    MissingHeader,
    /// A version this sidra cannot read.
    UnsupportedVersion(u32),
    /// A line with the wrong number of space-separated fields.
    Fields { found: usize },
    /// A field that is not a decimal number in its range.
    Number,
    /// A cycle no later than the one before.
    Backwards,
    /// A VICE delta that takes the cycle past `u64::MAX`.
    Overflow,
    /// The text does not end with a line feed.
    Truncated,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match self.kind {
            ReadErrorKind::MissingHeader => write!(f, "expected the header `sidra-dump {VERSION}`"),
            ReadErrorKind::UnsupportedVersion(v) => {
                write!(
                    f,
                    "unsupported version {v} (this sidra reads version {VERSION})"
                )
            }
            ReadErrorKind::Fields { found } => write!(f, "wrong number of fields ({found})"),
            ReadErrorKind::Number => write!(f, "a field is not a number in range"),
            ReadErrorKind::Backwards => write!(f, "the cycle does not increase"),
            ReadErrorKind::Overflow => write!(f, "the cycle count overflows"),
            ReadErrorKind::Truncated => write!(f, "the last line has no line feed"),
        }
    }
}

impl core::error::Error for ReadError {}

/// The numbered lines of `text`, or an error if the last one has no line feed.
fn lines(text: &str) -> Result<impl Iterator<Item = (usize, &str)>, ReadError> {
    if !text.is_empty() && !text.ends_with('\n') {
        let line = text.lines().count();
        return Err(ReadError {
            line,
            kind: ReadErrorKind::Truncated,
        });
    }
    Ok(text
        .split_terminator('\n')
        .enumerate()
        .map(|(i, l)| (i + 1, l)))
}

/// Parses a line of exactly `N` decimal fields: the first a `u64`, the rest `u8`.
fn fields<const N: usize>(line: usize, text: &str) -> Result<(u64, [u8; N]), ReadError> {
    let err = |kind| ReadError { line, kind };
    let parts: Vec<&str> = text.split(' ').collect();
    if parts.len() != N + 1 {
        return Err(err(ReadErrorKind::Fields { found: parts.len() }));
    }
    let number = |_| err(ReadErrorKind::Number);
    let first = parts[0].parse().map_err(number)?;
    let mut rest = [0; N];
    for (byte, part) in rest.iter_mut().zip(&parts[1..]) {
        *byte = part.parse().map_err(number)?;
    }
    Ok((first, rest))
}

/// Reads the native format.
pub fn read(text: &str) -> Result<Vec<Record>, ReadError> {
    let mut lines = lines(text)?;
    let header = lines
        .next()
        .and_then(|(_, l)| l.strip_prefix("sidra-dump "));
    match header.map(str::parse::<u32>) {
        Some(Ok(VERSION)) => {}
        Some(Ok(v)) => {
            return Err(ReadError {
                line: 1,
                kind: ReadErrorKind::UnsupportedVersion(v),
            });
        }
        _ => {
            return Err(ReadError {
                line: 1,
                kind: ReadErrorKind::MissingHeader,
            });
        }
    }
    let mut records: Vec<Record> = Vec::new();
    for (line, text) in lines {
        let (cycle, [chip, reg, value]) = fields(line, text)?;
        if records.last().is_some_and(|r| cycle <= r.cycle) {
            return Err(ReadError {
                line,
                kind: ReadErrorKind::Backwards,
            });
        }
        records.push(Record {
            cycle,
            chip,
            reg,
            value,
        });
    }
    Ok(records)
}

/// Reads VICE's format, with every write on SID #1.
pub fn read_vice(text: &str) -> Result<Vec<Record>, ReadError> {
    let mut cycle = 0u64;
    lines(text)?
        .map(|(line, text)| {
            let (delta, [reg, value]) = fields(line, text)?;
            cycle = cycle.checked_add(delta).ok_or(ReadError {
                line,
                kind: ReadErrorKind::Overflow,
            })?;
            Ok(Record {
                cycle,
                chip: 0,
                reg,
                value,
            })
        })
        .collect()
}
