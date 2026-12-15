//! The `play` display (spec §3.14): a header about the tune and a live status line, written
//! to a terminal's stderr unless `--quiet`.

use std::time::Duration;

use sidra_player::LengthSource;

/// What the header shows that stays put while a tune plays.
pub struct Header {
    pub title: String,
    pub author: String,
    pub released: String,
    /// The format and version, such as `PSID v2`.
    pub format: String,
    /// Each chip's model and address.
    pub chips: Vec<(&'static str, u16)>,
    /// `PAL` or `NTSC`.
    pub clock: &'static str,
    pub songs: u16,
}

/// What the status line shows.
pub struct Status {
    pub elapsed: Duration,
    pub length: Option<Duration>,
    /// Audio seconds rendered per second spent rendering.
    pub speed: f32,
    /// Each chip's three voices, true when muted.
    pub muted: Vec<[bool; 3]>,
    pub looping: bool,
    pub paused: bool,
    pub seeking: bool,
}

/// Whether to show the display: on a terminal, unless `--quiet`.
pub fn shown(quiet: bool, terminal: bool) -> bool {
    terminal && !quiet
}

/// The header lines for subtune `song` of `length` from `source` (unknown when `None`).
pub fn header(
    header: &Header,
    song: u16,
    length: Option<Duration>,
    source: LengthSource,
) -> String {
    let mut out = String::new();
    let mut line = |label: &str, value: &str| {
        out.push_str(&format!("{label:<10}{value}\n"));
    };
    line("Title", &header.title);
    line("Author", &header.author);
    line("Released", &header.released);
    line("Format", &header.format);
    for (n, (model, address)) in (1..).zip(&header.chips) {
        line(&format!("SID #{n}"), &format!("{model} at ${address:04X}"));
    }
    line("Clock", header.clock);
    line("Subtune", &format!("{song}/{}", header.songs));
    let source = match source {
        LengthSource::Override => "--duration",
        LengthSource::Embedded => "embedded",
        LengthSource::Database => "Songlengths.md5",
        LengthSource::Default => "",
    };
    line(
        "Length",
        &length.map_or("unknown".into(), |l| {
            format!(
                "{}:{:02}.{:03} ({source})",
                l.as_secs() / 60,
                l.as_secs() % 60,
                l.subsec_millis()
            )
        }),
    );
    out
}

/// `m:ss.t`, the tenths truncated.
fn tenths(time: Duration) -> String {
    format!(
        "{}:{:02}.{}",
        time.as_secs() / 60,
        time.as_secs() % 60,
        time.subsec_millis() / 100
    )
}

/// The status line, without a line end.
pub fn status(status: &Status) -> String {
    let mut out = format!(
        "{} / {}  Full  {:.1}×",
        tenths(status.elapsed),
        status.length.map_or("?:??".into(), tenths),
        status.speed
    );
    let muted: Vec<String> = (1..)
        .zip(&status.muted)
        .filter(|(_, voices)| voices.contains(&true))
        .map(|(n, voices)| {
            let voices: Vec<String> = (1..)
                .zip(voices)
                .filter(|&(_, &muted)| muted)
                .map(|(voice, _)| voice.to_string())
                .collect();
            format!("{} on SID #{n}", voices.join("."))
        })
        .collect();
    if !muted.is_empty() {
        out.push_str(&format!("  muted {}", muted.join(", ")));
    }
    for (on, word) in [
        (status.looping, "loop"),
        (status.paused, "paused"),
        (status.seeking, "seeking…"),
    ] {
        if on {
            out.push_str("  ");
            out.push_str(word);
        }
    }
    out
}

/// The key list shown under the status line.
pub const HELP: &str = "\
q quit  space pause  ↓/↑ next/previous subtune  ←/→ seek ±10 s
1/2/3 mute a voice  c select the next chip  l loop  ? help";

#[cfg(test)]
mod tests {
    use super::*;

    fn cybernoid() -> Header {
        Header {
            title: "Cybernoid".into(),
            author: "Jeroen Tel".into(),
            released: "1988 Hewson".into(),
            format: "PSID v2".into(),
            chips: vec![("6581", 0xD400)],
            clock: "PAL",
            songs: 6,
        }
    }

    fn playing() -> Status {
        Status {
            elapsed: Duration::from_millis(12_345),
            length: Some(Duration::from_millis(195_000)),
            speed: 1.44,
            muted: vec![[false; 3]],
            looping: false,
            paused: false,
            seeking: false,
        }
    }

    #[test]
    fn the_display_shows_only_on_a_terminal_without_quiet() {
        assert!(shown(false, true));
        assert!(!shown(true, true));
        assert!(!shown(false, false));
    }

    #[test]
    fn the_header_aligns_the_tune_and_subtune_fields() {
        assert_eq!(
            header(
                &cybernoid(),
                1,
                Some(Duration::from_millis(195_000)),
                LengthSource::Database
            ),
            "\
Title     Cybernoid
Author    Jeroen Tel
Released  1988 Hewson
Format    PSID v2
SID #1    6581 at $D400
Clock     PAL
Subtune   1/6
Length    3:15.000 (Songlengths.md5)
"
        );
    }

    #[test]
    fn the_header_lists_each_chip_and_names_each_length_source() {
        let mut tune = cybernoid();
        tune.chips.push(("8580", 0xD420));
        let length = |l, source| {
            let text = header(&tune, 2, l, source);
            text.lines().last().unwrap().to_string()
        };
        let minute = Some(Duration::from_secs(61));

        assert!(header(&tune, 2, None, LengthSource::Default).contains(
            "SID #1    6581 at $D400\nSID #2    8580 at $D420\nClock     PAL\nSubtune   2/6\n"
        ));
        assert_eq!(
            length(minute, LengthSource::Override),
            "Length    1:01.000 (--duration)"
        );
        assert_eq!(
            length(minute, LengthSource::Embedded),
            "Length    1:01.000 (embedded)"
        );
        assert_eq!(length(None, LengthSource::Default), "Length    unknown");
    }

    #[test]
    fn the_status_line_shows_elapsed_and_length_fidelity_and_speed() {
        assert_eq!(status(&playing()), "0:12.3 / 3:15.0  Full  1.4×");
    }

    #[test]
    fn the_status_line_shows_an_unknown_length_as_question_marks() {
        let status = status(&Status {
            elapsed: Duration::from_secs(600),
            length: None,
            ..playing()
        });

        assert_eq!(status, "10:00.0 / ?:??  Full  1.4×");
    }

    #[test]
    fn the_status_line_shows_mutes_per_chip_then_loop_pause_and_seeking() {
        let status = status(&Status {
            muted: vec![
                [true, true, false],
                [false, false, false],
                [false, false, true],
            ],
            looping: true,
            paused: true,
            seeking: true,
            ..playing()
        });

        assert_eq!(
            status,
            "0:12.3 / 3:15.0  Full  1.4×  muted 1.2 on SID #1, 3 on SID #3  loop  paused  seeking…"
        );
    }

    #[test]
    fn the_help_lists_every_key() {
        for key in [
            "q", "space", "↓", "↑", "←", "→", "1", "2", "3", "c", "l", "?",
        ] {
            assert!(HELP.contains(key), "{key}");
        }
    }
}
