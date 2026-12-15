//! `sidra info` (spec §3.14): tune metadata as aligned text, or as JSON whose shape is
//! `docs/info_json_schema.md` at [`SCHEMA`].

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use sidra_machine::psid::{self, driver_page};
use sidra_player::{LengthSource, SongLength};
use sidra_sidfile::{
    Format, PanLayout, PanMode, Relocation, SidFile, SidModel, Songlengths, Speed, VideoStandard,
    Warning,
};

/// The JSON schema version; bump it on any change to the JSON's shape or meaning.
const SCHEMA: u32 = 1;

#[derive(Serialize)]
pub struct Info {
    schema: u32,
    file: String,
    md5: String,
    format: &'static str,
    version: u16,
    name: String,
    author: String,
    released: String,
    load: Range,
    init: Option<u16>,
    play: u16,
    driver: Option<Range>,
    relocation: Relocation_,
    video_standard: &'static str,
    pan: Option<Pan>,
    chips: Vec<Chip>,
    songs: u16,
    start_song: u16,
    subtunes: Vec<Subtune>,
    warnings: Vec<String>,
}

#[derive(Serialize)]
struct Range {
    first: u16,
    last: u16,
}

#[derive(Serialize)]
#[serde(rename = "Relocation")]
struct Relocation_ {
    mode: &'static str,
    start: Option<u8>,
    count: Option<u8>,
}

#[derive(Serialize)]
struct Pan {
    layout: &'static str,
    mode: &'static str,
}

#[derive(Serialize)]
struct Chip {
    address: u16,
    model: &'static str,
    /// The effective pan, -1 (left) to 1 (right); every chip is centred until M8.
    pan: f32,
}

#[derive(Serialize)]
struct Subtune {
    song: u16,
    speed: &'static str,
    length_ms: Option<u128>,
    source: &'static str,
}

impl Info {
    /// What `info` reports for `tune`, read from `path`, with lengths from `database`.
    pub fn new(path: &Path, tune: &SidFile, database: Option<&Songlengths>) -> Self {
        let mut warnings: Vec<String> = tune
            .warnings
            .iter()
            .map(|w| match w {
                Warning::MalformedSongLength { song } => {
                    format!("song {song}: the embedded length is not valid BCD, so it is unknown")
                }
                other => format!("{other:?}"),
            })
            .collect();
        let driver = (tune.format == Format::Psid).then(|| {
            let (page, driver_warnings) = driver_page(tune);
            warnings.extend(driver_warnings.iter().map(|w| match w {
                psid::Warning::NoFreePage => {
                    "no page is free for the driver, so it is at $0400, where the tune may overwrite it"
                        .to_string()
                }
                other => format!("{other:?}"),
            }));
            let first = u16::from(page) << 8;
            Range {
                first,
                last: first | 0xFF,
            }
        });
        let (mode, start, count) = match tune.relocation {
            Relocation::Clean => ("clean", None, None),
            Relocation::NoFreePage => ("no_free_page", None, None),
            Relocation::Pages { start, count } => ("pages", Some(start), Some(count)),
        };
        Self {
            schema: SCHEMA,
            file: path.display().to_string(),
            md5: tune.md5.iter().map(|b| format!("{b:02x}")).collect(),
            format: match tune.format {
                Format::Psid => "psid",
                Format::Rsid => "rsid",
            },
            version: tune.version,
            name: tune.name.clone(),
            author: tune.author.clone(),
            released: tune.released.clone(),
            load: Range {
                first: tune.load_address,
                last: tune.load_address + (tune.payload.len() - 1) as u16,
            },
            init: tune.init_address,
            play: tune.play_address,
            driver,
            relocation: Relocation_ { mode, start, count },
            video_standard: match tune.video_standard {
                VideoStandard::Unknown => "unknown",
                VideoStandard::Pal => "pal",
                VideoStandard::Ntsc => "ntsc",
                VideoStandard::Both => "both",
            },
            pan: (tune.version == 5).then_some(Pan {
                layout: match tune.pan_layout {
                    PanLayout::Standard => "standard",
                    PanLayout::Lcr => "lcr",
                    PanLayout::CenterFirst => "center_first",
                    PanLayout::FullyCentered => "fully_centered",
                },
                mode: match tune.pan_mode {
                    PanMode::Direct => "direct",
                    PanMode::Reverse => "reverse",
                    PanMode::Group => "group",
                    PanMode::Spread => "spread",
                },
            }),
            chips: tune
                .chips
                .iter()
                .map(|chip| Chip {
                    address: chip.address,
                    model: match chip.model {
                        SidModel::Unknown => "unknown",
                        SidModel::Mos6581 => "6581",
                        SidModel::Mos8580 => "8580",
                        SidModel::Both => "both",
                    },
                    pan: 0.0,
                })
                .collect(),
            songs: tune.songs,
            start_song: tune.start_song,
            subtunes: (1..=tune.songs)
                .map(|song| {
                    let length = SongLength::resolve(tune, song, None, database);
                    Subtune {
                        song,
                        speed: match tune.speed(song) {
                            Speed::Vbi => "vbi",
                            Speed::Cia => "cia",
                        },
                        length_ms: length.length.map(|l| l.as_millis()),
                        source: match length.source {
                            LengthSource::Override => "override",
                            LengthSource::Embedded => "embedded",
                            LengthSource::Database => "database",
                            LengthSource::Default => "default",
                        },
                    }
                })
                .collect(),
            warnings,
        }
    }

    /// Pretty-printed JSON, newline-terminated.
    pub fn json(&self) -> String {
        let mut json = serde_json::to_string_pretty(self).expect("info serializes");
        json.push('\n');
        json
    }

    /// Aligned `Label: value` lines.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let mut line = |label: &str, value: &str| {
            writeln!(out, "{:<12}{value}", format!("{label}:")).unwrap();
        };
        let range = |r: &Range| format!("${:04X}–${:04X}", r.first, r.last);
        line("File", &self.file);
        line(
            "Format",
            &format!("{} v{}", self.format.to_uppercase(), self.version),
        );
        line("Name", &self.name);
        line("Author", &self.author);
        line("Released", &self.released);
        line("MD5", &self.md5);
        line("Load", &range(&self.load));
        line(
            "Init",
            &self
                .init
                .map_or("none (BASIC)".into(), |a| format!("${a:04X}")),
        );
        line(
            "Play",
            &match self.play {
                0 => "none (the tune's own interrupt)".into(),
                a => format!("${a:04X}"),
            },
        );
        line(
            "Driver",
            &self.driver.as_ref().map_or("none (RSID)".into(), range),
        );
        line(
            "Relocation",
            &match (self.relocation.start, self.relocation.count) {
                (Some(start), Some(count)) => format!(
                    "pages ${start:02X}–${:02X}",
                    u16::from(start) + u16::from(count) - 1
                ),
                _ => self.relocation.mode.replace('_', " "),
            },
        );
        line(
            "Clock",
            match self.video_standard {
                "pal" => "PAL",
                "ntsc" => "NTSC",
                "both" => "PAL and NTSC",
                _ => "unknown",
            },
        );
        line(
            "Pan",
            &self
                .pan
                .as_ref()
                .map_or("none".into(), |p| format!("{}, {}", p.layout, p.mode)),
        );
        for (n, chip) in (1..).zip(&self.chips) {
            line(
                &format!("SID {n}"),
                &format!("${:04X} {}, pan {:.2}", chip.address, chip.model, chip.pan),
            );
        }
        line(
            "Subtunes",
            &format!("{}, starting at {}", self.songs, self.start_song),
        );
        for subtune in &self.subtunes {
            let length = subtune.length_ms.map_or("unknown".into(), |ms| {
                let length = Duration::from_millis(ms as u64);
                format!(
                    "{}:{:02}.{:03}",
                    length.as_secs() / 60,
                    length.as_secs() % 60,
                    length.subsec_millis()
                )
            });
            let mark = if subtune.song == self.start_song {
                '*'
            } else {
                ' '
            };
            writeln!(
                out,
                "  {mark} {}  {}  {length:<8}  {}",
                subtune.song, subtune.speed, subtune.source
            )
            .unwrap();
        }
        for warning in &self.warnings {
            writeln!(out, "{:<12}{warning}", "Warning:").unwrap();
        }
        out
    }
}
