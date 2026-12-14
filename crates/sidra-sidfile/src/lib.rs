//! PSID/RSID file parser and `Songlengths.md5` database.
//!
//! [`SidFile::parse`] follows the HVSC SID file format v5 (`docs/SID_file_format_v5.txt`).

#![no_std]

extern crate alloc;

mod md5;
mod songlengths;

pub use md5::md5;
pub use songlengths::{DatabaseError, DatabaseErrorKind, Songlengths};

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use core::time::Duration;

/// Whether a tune runs in a player environment or on a fully booted C64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Psid,
    Rsid,
}

/// The video standard a tune was written for (flags bits 2–3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoStandard {
    Unknown,
    Pal,
    Ntsc,
    /// Plays correctly on both.
    Both,
}

/// The SID model a tune was written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidModel {
    Unknown,
    Mos6581,
    Mos8580,
    /// Plays correctly on both.
    Both,
}

/// How often the play routine is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    /// Once per frame, from the vertical blank interrupt.
    Vbi,
    /// From CIA 1 timer A (60 Hz unless the tune reprograms it).
    Cia,
}

/// The v5 stereo arrangement hint (flags bits 6–7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanLayout {
    /// Alternate L and R; one SID is centred.
    Standard,
    /// Alternate L, C and R; one SID is centred.
    Lcr,
    /// Centre the first SIDs, then alternate L and R.
    CenterFirst,
    /// Every SID in the centre.
    FullyCentered,
}

/// How the v5 [`PanLayout`] is applied (flags bits 8–9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanMode {
    Direct,
    Reverse,
    Group,
    Spread,
}

/// Where a player may put its driver (`startPage`/`pageLength`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relocation {
    /// The tune writes nothing outside its load range, so any page around it is free (and v1).
    Clean,
    /// No page is free.
    NoFreePage,
    /// `count` free pages from page `start`, as the header gives them.
    Pages { start: u8, count: u8 },
}

/// One SID chip the tune uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    pub address: u16,
    pub model: SidModel,
}

/// A parsed SID file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SidFile {
    pub format: Format,
    pub version: u16,
    /// Where the payload is loaded.
    pub load_address: u16,
    /// The init routine; `None` for an RSID that runs its C64 BASIC program instead.
    pub init_address: Option<u16>,
    /// The play routine; 0 when the tune installs its own interrupt handler.
    pub play_address: u16,
    pub songs: u16,
    /// The 1-based subtune played first.
    pub start_song: u16,
    pub video_standard: VideoStandard,
    /// SID 1 at `$D400` first, then the extra SIDs.
    pub chips: Vec<Chip>,
    pub relocation: Relocation,
    /// Standard for v1–v4.
    pub pan_layout: PanLayout,
    /// Direct for v1–v4.
    pub pan_mode: PanMode,
    pub name: String,
    pub author: String,
    pub released: String,
    /// The C64 data, without a load-address prefix or song-length table.
    pub payload: Vec<u8>,
    /// The v5 embedded song lengths, one per song; `None` for a malformed entry.
    pub song_lengths: Option<Vec<Option<Duration>>>,
    /// The MD5 of the whole file, header and song-length table included: its
    /// `Songlengths.md5` key.
    pub md5: [u8; 16],
    /// Problems that did not stop the file from being accepted.
    pub warnings: Vec<Warning>,
    speed: u32,
    /// Speed bits repeat every 32 songs instead of bit 31 covering the rest.
    speed_wraps: bool,
}

/// A problem in an accepted SID file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Warning {
    /// The embedded length of this 1-based song is not valid BCD `MM:SS.mmm`, so it is unknown.
    MalformedSongLength { song: u16 },
}

/// Why a SID file was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The file does not start with `PSID` or `RSID`.
    NotASidFile,
    /// Only versions 1–5 are read (2–5 for RSID).
    UnsupportedVersion(u16),
    /// The data offset is not the header size of the version (`$76` for v1, `$7C` after).
    BadDataOffset(u16),
    /// A tune has 1–256 songs.
    BadSongCount(u16),
    /// The start song is not one of the songs.
    BadStartSong(u16),
    /// Compute! Sidplayer MUS data (flags bit 0), which needs a built-in player.
    MusData,
    /// There is no C64 data after the header and load address.
    EmptyPayload,
    /// The C64 data would load past `$FFFF`.
    PayloadTooLarge,
    /// The init address is not inside the loaded C64 data.
    InitOutsidePayload(u16),
    /// An RSID sets its load address, play address or speed, which are reserved.
    RsidReservedField,
    /// An RSID loads below `$07E8`, into the zero page, stack, system area or screen.
    RsidLoadTooLow(u16),
    /// An RSID's init address points into BASIC ROM, I/O or KERNAL ROM.
    RsidInitInRomOrIo(u16),
    /// An RSID with the C64 BASIC flag sets an init address instead of 0.
    RsidBasicWithInit(u16),
    /// A v5 multiSidConfig (`+7A`) or sidAddressConfigStart (`+7B`) that no configuration
    /// allows: one SID, an address configuration above 6, or either field set for a single SID.
    BadMultiSidConfig { config: u8, start: u8 },
    /// The v5 address configuration runs out of addresses before this many SIDs.
    TooManySids(u8),
    /// A v5 tune needs an FM OPL chip (SFX Sound Expander, flags bit 11).
    FmOpl,
    /// The file ends inside the header or before its payload.
    Truncated,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotASidFile => f.write_str("not a PSID or RSID file"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported SID file version {v}"),
            Self::BadDataOffset(o) => write!(f, "data offset ${o:04X} does not match the version"),
            Self::BadSongCount(n) => write!(f, "{n} songs, expected 1 to 256"),
            Self::BadStartSong(n) => write!(f, "start song {n} is not one of the songs"),
            Self::MusData => f.write_str("Compute! Sidplayer MUS data is not supported"),
            Self::EmptyPayload => f.write_str("no C64 data"),
            Self::PayloadTooLarge => f.write_str("the C64 data loads past $FFFF"),
            Self::InitOutsidePayload(a) => {
                write!(f, "init address ${a:04X} is outside the C64 data")
            }
            Self::RsidReservedField => {
                f.write_str("an RSID sets a reserved load, play or speed field")
            }
            Self::RsidLoadTooLow(a) => write!(f, "an RSID loads at ${a:04X}, below $07E8"),
            Self::RsidInitInRomOrIo(a) => write!(f, "an RSID inits at ${a:04X}, in ROM or I/O"),
            Self::RsidBasicWithInit(a) => {
                write!(
                    f,
                    "a C64 BASIC RSID sets init address ${a:04X} instead of 0"
                )
            }
            Self::BadMultiSidConfig { config, start } => write!(
                f,
                "invalid multi-SID configuration ${config:02X} with start ${start:02X}"
            ),
            Self::TooManySids(n) => write!(f, "{n} SIDs do not fit the address configuration"),
            Self::FmOpl => f.write_str("FM OPL (SFX Sound Expander) tunes are not supported"),
            Self::Truncated => f.write_str("truncated SID file"),
        }
    }
}

impl core::error::Error for Error {}

const SID_1: u16 = 0xD400;

/// The address steps of each v5 multiSidConfig address configuration, applied cyclically.
const V5_STEPS: [&[u32]; 7] = [
    &[0x20],
    &[0x40],
    &[0x80],
    &[0x100],
    &[0x20, 0x60],
    &[0x20, 0xE0],
    &[0x100, 0x300],
];

impl SidFile {
    /// The play-routine timing of 1-based `song`.
    #[must_use]
    pub fn speed(&self, song: u16) -> Speed {
        let index = song.wrapping_sub(1);
        let bit = if self.speed_wraps {
            index % 32
        } else {
            index.min(31)
        };
        if self.speed >> bit & 1 == 1 {
            Speed::Cia
        } else {
            Speed::Vbi
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let word = |at: usize| u16::from_be_bytes([bytes[at], bytes[at + 1]]);
        let format = match bytes.get(..4) {
            Some(b"PSID") => Format::Psid,
            Some(b"RSID") => Format::Rsid,
            _ => return Err(Error::NotASidFile),
        };
        if bytes.len() < 8 {
            return Err(Error::Truncated);
        }
        let version = word(4);
        let first = if format == Format::Rsid { 2 } else { 1 };
        if !(first..=5).contains(&version) {
            return Err(Error::UnsupportedVersion(version));
        }
        let data_offset = word(6);
        if data_offset != if version == 1 { 0x76 } else { 0x7C } {
            return Err(Error::BadDataOffset(data_offset));
        }
        let data_offset = usize::from(data_offset);
        let Some(mut data) = bytes.get(data_offset..) else {
            return Err(Error::Truncated);
        };
        let mut load_address = word(8);
        let init = word(0x0A);
        let play_address = word(0x0C);
        let speed = u32::from(word(0x12)) << 16 | u32::from(word(0x14));
        if format == Format::Rsid && (load_address != 0 || play_address != 0 || speed != 0) {
            return Err(Error::RsidReservedField);
        }
        let songs = word(0x0E);
        if !(1..=256).contains(&songs) {
            return Err(Error::BadSongCount(songs));
        }
        let start_song = word(0x10);
        if !(1..=songs).contains(&start_song) {
            return Err(Error::BadStartSong(start_song));
        }
        let flags = if version >= 2 { word(0x76) } else { 0 };
        let relocation = match if version >= 2 { bytes[0x78] } else { 0 } {
            0x00 => Relocation::Clean,
            0xFF => Relocation::NoFreePage,
            start => Relocation::Pages {
                start,
                count: bytes[0x79],
            },
        };
        if flags & 1 != 0 {
            return Err(Error::MusData);
        }
        if version == 5 && flags & 0x0800 != 0 {
            return Err(Error::FmOpl);
        }
        let (name, author, released) = (version == 5)
            .then(|| packed_metadata(&bytes[0x16..0x76]))
            .flatten()
            .unwrap_or_else(|| {
                (
                    text(&bytes[0x16..0x36]),
                    text(&bytes[0x36..0x56]),
                    text(&bytes[0x56..0x76]),
                )
            });
        let mut warnings = Vec::new();
        let song_lengths = if version == 5 && flags & 0x0400 != 0 {
            let Some(split) = data.len().checked_sub(usize::from(songs) * 4) else {
                return Err(Error::Truncated);
            };
            let (c64, table) = data.split_at(split);
            data = c64;
            Some(
                (1..)
                    .zip(table.as_chunks::<4>().0)
                    .map(|(song, entry)| {
                        let length = song_length(entry);
                        if length.is_none() {
                            warnings.push(Warning::MalformedSongLength { song });
                        }
                        length
                    })
                    .collect(),
            )
        } else {
            None
        };
        if load_address == 0 {
            let prefix = data.get(..2).ok_or(Error::Truncated)?;
            load_address = u16::from_le_bytes([prefix[0], prefix[1]]);
            data = &data[2..];
        }
        if format == Format::Rsid && load_address < 0x07E8 {
            return Err(Error::RsidLoadTooLow(load_address));
        }
        if data.is_empty() {
            return Err(Error::EmptyPayload);
        }
        if usize::from(load_address) + data.len() > 0x1_0000 {
            return Err(Error::PayloadTooLarge);
        }
        let init_address = if format == Format::Rsid && flags & 0b10 != 0 {
            if init != 0 {
                return Err(Error::RsidBasicWithInit(init));
            }
            None
        } else {
            let init = if init == 0 { load_address } else { init };
            if init < load_address || usize::from(init - load_address) >= data.len() {
                return Err(Error::InitOutsidePayload(init));
            }
            if format == Format::Rsid && matches!(init, 0xA000..=0xBFFF | 0xD000..=0xFFFF) {
                return Err(Error::RsidInitInRomOrIo(init));
            }
            Some(init)
        };
        let model = |bits: u16| match bits & 3 {
            0 => SidModel::Unknown,
            1 => SidModel::Mos6581,
            2 => SidModel::Mos8580,
            _ => SidModel::Both,
        };
        let first = model(flags >> 4);
        let mut chips = Vec::from([Chip {
            address: SID_1,
            model: first,
        }]);
        if version == 5 {
            let (config, start) = (bytes[0x7A], bytes[0x7B]);
            let count = config & 0x0F;
            let single = count == 0 && config == 0 && start == 0;
            let Some(steps) = V5_STEPS
                .get(usize::from(config >> 4))
                .filter(|_| count >= 2 || single)
            else {
                return Err(Error::BadMultiSidConfig { config, start });
            };
            let mut address = u32::from(SID_1);
            let mut stepped = usize::from(count.saturating_sub(1));
            if let Some(second) = sid_page(start) {
                address = u32::from(second);
                chips.push(Chip {
                    address: second,
                    model: first,
                });
                stepped -= 1;
            }
            for &step in steps.iter().cycle().take(stepped) {
                address += step;
                if address > 0xD7E0 && address < 0xDE00 {
                    address += 0x600;
                }
                if address > 0xDFE0 {
                    return Err(Error::TooManySids(count));
                }
                chips.push(Chip {
                    address: address as u16,
                    model: first,
                });
            }
        } else {
            let mut second = None;
            for (at, shift, since) in [(0x7A, 6, 3), (0x7B, 8, 4)] {
                let page = if version >= since { bytes[at] } else { 0 };
                if let Some(address) = sid_page(page).filter(|&a| second != Some(a)) {
                    second = Some(address);
                    let model = match model(flags >> shift) {
                        SidModel::Unknown => first,
                        model => model,
                    };
                    chips.push(Chip { address, model });
                }
            }
        }
        let (pan_layout, pan_mode) = if version == 5 {
            (
                [
                    PanLayout::Standard,
                    PanLayout::Lcr,
                    PanLayout::CenterFirst,
                    PanLayout::FullyCentered,
                ][usize::from(flags >> 6 & 3)],
                [
                    PanMode::Direct,
                    PanMode::Reverse,
                    PanMode::Group,
                    PanMode::Spread,
                ][usize::from(flags >> 8 & 3)],
            )
        } else {
            (PanLayout::Standard, PanMode::Direct)
        };
        Ok(Self {
            format,
            version,
            load_address,
            init_address,
            play_address,
            songs,
            start_song,
            video_standard: match flags >> 2 & 3 {
                0 => VideoStandard::Unknown,
                1 => VideoStandard::Pal,
                2 => VideoStandard::Ntsc,
                _ => VideoStandard::Both,
            },
            chips,
            pan_layout,
            relocation,
            pan_mode,
            name,
            author,
            released,
            payload: data.to_vec(),
            song_lengths,
            md5: md5(bytes),
            warnings,
            speed,
            speed_wraps: version == 1 || flags & 0b10 != 0,
        })
    }
}

/// A BCD `MM SS 0m mm` song-length entry: minutes 0–99, seconds 0–59, milliseconds 0–999.
fn song_length(entry: &[u8; 4]) -> Option<Duration> {
    let digits: Vec<u8> = entry.iter().flat_map(|&b| [b >> 4, b & 0x0F]).collect();
    if digits.iter().any(|&d| d > 9) || digits[2] > 5 || digits[4] != 0 {
        return None;
    }
    let number = |ds: &[u8]| ds.iter().fold(0_u64, |n, &d| n * 10 + u64::from(d));
    let seconds = number(&digits[..2]) * 60 + number(&digits[2..4]);
    Some(Duration::from_millis(seconds * 1000 + number(&digits[5..])))
}

/// The `$Dxx0` address of an extra-SID byte: even `$42–$7E` or `$E0–$FE`.
fn sid_page(page: u8) -> Option<u16> {
    (page.is_multiple_of(2) && matches!(page, 0x42..=0x7E | 0xE0..=0xFE))
        .then(|| 0xD000 | u16::from(page) << 4)
}

/// The v5 name, author and released strings, each non-empty and separated by null padding;
/// released may fill the area without a terminator.
fn packed_metadata(area: &[u8]) -> Option<(String, String, String)> {
    let mut rest = area;
    // An unterminated name or author leaves released empty, so only released may end the area.
    let mut field = || {
        rest = &rest[rest.iter().take_while(|&&b| b == 0).count()..];
        let len = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
        let (field, after) = rest.split_at(len);
        rest = after;
        (len > 0).then(|| text(field))
    };
    Some((field()?, field()?, field()?))
}

/// A Windows-1252 field, up to its first null byte or its end.
fn text(field: &[u8]) -> String {
    field
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| match b {
            0x80..=0x9F => WINDOWS_1252[usize::from(b - 0x80)],
            _ => char::from(b),
        })
        .collect()
}

/// Windows-1252 `0x80–0x9F`; the five undefined bytes keep their C1 code points.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];
