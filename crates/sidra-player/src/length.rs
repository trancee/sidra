//! Song lengths (spec §3.12): where a song's length comes from.

use core::time::Duration;

use sidra_sidfile::{SidFile, Songlengths};

/// Where a [`SongLength`] came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthSource {
    /// Given by the user.
    Override,
    /// The tune's v5 song length table.
    Embedded,
    /// `Songlengths.md5`.
    Database,
    /// No source knew it.
    Default,
}

/// A song's length, if known, and its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SongLength {
    pub length: Option<Duration>,
    pub source: LengthSource,
}

impl SongLength {
    /// What a renderer plays when no source knows the length.
    pub const RENDER_DEFAULT: Duration = Duration::from_secs(180);

    /// Song `song` (1-based) of `tune`: the override, then the embedded table, then `database`;
    /// an unknown or `0:00` entry falls through to the next source.
    pub fn resolve(
        tune: &SidFile,
        song: u16,
        override_: Option<Duration>,
        database: Option<&Songlengths>,
    ) -> Self {
        let entry = |lengths: &[Option<Duration>]| {
            lengths
                .get(usize::from(song).wrapping_sub(1))
                .copied()
                .flatten()
                .filter(|length| !length.is_zero())
        };
        let candidates = [
            (override_, LengthSource::Override),
            (
                tune.song_lengths.as_deref().and_then(entry),
                LengthSource::Embedded,
            ),
            (
                database
                    .and_then(|db| db.lengths(&tune.md5))
                    .and_then(entry),
                LengthSource::Database,
            ),
        ];
        candidates
            .into_iter()
            .find_map(|(length, source)| {
                length.map(|length| Self {
                    length: Some(length),
                    source,
                })
            })
            .unwrap_or(Self {
                length: None,
                source: LengthSource::Default,
            })
    }
}
