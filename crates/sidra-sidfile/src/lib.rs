//! PSID/RSID file parser and `Songlengths.md5` database.
//!
//! [`SidFile::parse`] follows the HVSC SID file format v5 (`docs/SID_file_format_v5.txt`).

#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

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
    pub name: String,
    pub author: String,
    pub released: String,
    /// The C64 data, without a load-address prefix.
    pub payload: Vec<u8>,
    speed: u32,
    /// Speed bits repeat every 32 songs instead of bit 31 covering the rest.
    speed_wraps: bool,
}

/// Why a SID file was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The file does not start with `PSID` or `RSID`.
    NotASidFile,
    /// Only versions 1–4 are read.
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
            Self::Truncated => f.write_str("truncated SID file"),
        }
    }
}

impl core::error::Error for Error {}

const SID_1: u16 = 0xD400;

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
        if !(first..=4).contains(&version) {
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
        if flags & 1 != 0 {
            return Err(Error::MusData);
        }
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
        let mut second = None;
        for (at, shift, since) in [(0x7A, 6, 3), (0x7B, 8, 4)] {
            let page = if version >= since { bytes[at] } else { 0 };
            let valid = page % 2 == 0 && matches!(page, 0x42..=0x7E | 0xE0..=0xFE);
            if valid && second != Some(page) {
                second = Some(page);
                let model = match model(flags >> shift) {
                    SidModel::Unknown => first,
                    model => model,
                };
                chips.push(Chip {
                    address: 0xD000 | u16::from(page) << 4,
                    model,
                });
            }
        }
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
            name: text(&bytes[0x16..0x36]),
            author: text(&bytes[0x36..0x56]),
            released: text(&bytes[0x56..0x76]),
            payload: data.to_vec(),
            speed,
            speed_wraps: version == 1 || flags & 0b10 != 0,
        })
    }
}

/// A 32-byte Windows-1252 field, up to its first null byte or all 32 bytes.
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
