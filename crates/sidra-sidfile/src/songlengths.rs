//! The HVSC `Songlengths.md5` database, new format only (`docs/Songlengths_format.txt`).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::fmt;
use core::time::Duration;

/// The largest database read; HVSC's is about 6 MiB.
const MAX_LEN: usize = 64 << 20;

/// Each tune's song lengths, keyed by the MD5 of the whole file.
#[derive(Clone, Debug, Default)]
pub struct Songlengths {
    entries: BTreeMap<[u8; 16], Vec<Option<Duration>>>,
}

/// Why a database was rejected; `line` is 1-based, 0 for the whole file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatabaseError {
    pub line: usize,
    pub kind: DatabaseErrorKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseErrorKind {
    /// Larger than 64 MiB.
    TooLarge,
    /// The first line is not `[Database]`: an `.ssl` file or something else.
    NotNewFormat,
    /// A length carries an old-format attribute such as `(G)`.
    OldFormat,
    /// Not a comment, a blank line or `md5=m:ss[.SSS] …`.
    Malformed,
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            DatabaseErrorKind::TooLarge => "larger than 64 MiB",
            DatabaseErrorKind::NotNewFormat => {
                "not a new-format Songlengths.md5 (the first line must be `[Database]`)"
            }
            DatabaseErrorKind::OldFormat => "an old-format song length with an attribute",
            DatabaseErrorKind::Malformed => "not `md5=m:ss[.SSS] …`",
        };
        match self.line {
            0 => write!(f, "{what}"),
            line => write!(f, "line {line}: {what}"),
        }
    }
}

impl Songlengths {
    /// Parses a whole database; any malformed line rejects it.
    pub fn parse(bytes: &[u8]) -> Result<Self, DatabaseError> {
        let error = |line, kind| DatabaseError { line, kind };
        if bytes.len() > MAX_LEN {
            return Err(error(0, DatabaseErrorKind::TooLarge));
        }
        let mut lines = bytes
            .split(|&b| b == b'\n')
            .map(|line| line.strip_suffix(b"\r").unwrap_or(line));
        if lines.next() != Some(b"[Database]") {
            return Err(error(1, DatabaseErrorKind::NotNewFormat));
        }
        let mut entries = BTreeMap::new();
        for (n, line) in lines.enumerate() {
            if line.is_empty() || line[0] == b';' {
                continue;
            }
            let (md5, lengths) = entry(line).map_err(|kind| error(n + 2, kind))?;
            entries.entry(md5).or_insert(lengths);
        }
        Ok(Self { entries })
    }

    /// The song lengths of the tune with this MD5, `None` where unknown (`0:00`).
    pub fn lengths(&self, md5: &[u8; 16]) -> Option<&[Option<Duration>]> {
        self.entries.get(md5).map(Vec::as_slice)
    }
}

type Entry = ([u8; 16], Vec<Option<Duration>>);

/// `md5=m:ss[.SSS] …`, with 32 hex digits of either case.
fn entry(line: &[u8]) -> Result<Entry, DatabaseErrorKind> {
    use DatabaseErrorKind::Malformed;
    let (key, value) = match line.get(32) {
        Some(b'=') => (&line[..32], &line[33..]),
        _ => return Err(Malformed),
    };
    let mut md5 = [0; 16];
    for (byte, pair) in md5.iter_mut().zip(key.as_chunks::<2>().0) {
        *byte = hex(pair[0]).ok_or(Malformed)? << 4 | hex(pair[1]).ok_or(Malformed)?;
    }
    if value.contains(&b'(') {
        return Err(DatabaseErrorKind::OldFormat);
    }
    let lengths: Vec<_> = value
        .split(|&b| b == b' ')
        .map(length)
        .collect::<Option<_>>()
        .ok_or(Malformed)?;
    Ok((md5, lengths))
}

fn hex(digit: u8) -> Option<u8> {
    (digit as char).to_digit(16).map(|d| d as u8)
}

/// `m:ss[.SSS]`: any minutes, seconds 00–59, and 1–3 digits of a fraction of a second; `None`
/// inside for `0:00`, which is unknown.
fn length(text: &[u8]) -> Option<Option<Duration>> {
    let colon = text.iter().position(|&b| b == b':')?;
    let (minutes, rest) = (&text[..colon], &text[colon + 1..]);
    let (seconds, fraction) = match rest.iter().position(|&b| b == b'.') {
        Some(dot) => (&rest[..dot], Some(&rest[dot + 1..])),
        None => (rest, None),
    };
    let minutes = number(minutes)?;
    let seconds = number(seconds).filter(|&s| s < 60 && seconds.len() == 2)?;
    let millis = match fraction {
        Some(f) if (1..=3).contains(&f.len()) => number(f)? * [100, 10, 1][f.len() - 1],
        Some(_) => return None,
        None => 0,
    };
    let total = minutes
        .checked_mul(60_000)?
        .checked_add(seconds * 1000 + millis)?;
    Some((total != 0).then(|| Duration::from_millis(total)))
}

/// Decimal digits only, at least one.
fn number(digits: &[u8]) -> Option<u64> {
    if digits.is_empty() {
        return None;
    }
    digits.iter().try_fold(0u64, |n, &d| {
        let d = (d as char).to_digit(10)?;
        n.checked_mul(10)?.checked_add(u64::from(d))
    })
}
