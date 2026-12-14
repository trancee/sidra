# Implement song-length lookup

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Parse `Songlengths.md5` (new format only) following the pinned `docs/` copy, find it in the spec §3.12 search order, and apply the precedence override > embedded v5 > database > default. Lengths become exact cycle counts.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The MD5 is of the whole file, including any v5 table (test).
- [x] `00:00.000` means unknown; `render` then uses 3:00 and warns.
- [x] Output ends at the exact cycle, rounded to the nearest sample (test).
- [x] Old-format and `.ssl` files are rejected, and malformed databases never panic (U10, S2).
- [x] Each length carries its source (override, embedded, database, default).

## Spec references

- [spec §3.12 Song lengths](../../sid-emulation/spec.md#312-song-lengths)
- [Songlength handling](../../sid-emulation/issues/20-songlength-handling.md)

## Progress

Resolved on `feat/53-songlengths`.

- `sidra-sidfile`: a hand-rolled RFC 1321 `md5` (tested against the RFC vectors), `SidFile.md5` of the whole file, and a strict `Songlengths` parser: `[Database]` first, one bad line or `(G)`-style attribute rejects the database with its line, 64 MiB cap, first entry wins for a repeated MD5. HVSC's real 5.2 MB database (CRLF, 122k lines) parses.
- `sidra-player`: `SongLength::resolve` gives the length and its `LengthSource` (override > embedded > database > default); an unknown or `0:00` entry falls through to the next source. `Player::frames` converts a length to whole cycles at the tune's clock, then the nearest sample.
- `sidra-cli`: `--songlengths` > `$SIDRA_SONGLENGTHS` > config `songlengths` > `DOCUMENTS/Songlengths.md5` above the tune. A named database that is missing or invalid, or a found one that is invalid, exits 3 naming the file and line. An unknown length renders 3:00 with a warning. `--duration` takes the same exact-cycle path.
- `info` and `window.sidra.state` reporting of the source arrive with their issues.
