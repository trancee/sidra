# Parse the v5 header extensions

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M3
Blocked by: [27-m3-sidfile-header.md](27-m3-sidfile-header.md)

## What

Add the v5 fields: multiSidConfig (2–15 SIDs), the model bits 4–5 for all chips, the panning hints (bits 6–9), the FM OPL flag (bit 11) and the embedded song-length table (bit 10).

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid` parses as 3 SIDs at `$D400/$D420/$D440` with L/C/R and Direct.
- [x] Flag bit 11 tunes are rejected with a clear error.
- [x] The embedded song-length table is parsed and stripped from the payload. A malformed table is still stripped, its entries become unknown, a warning is issued, and the file is accepted (tests).
- [x] U10 negative tests cover every v5 field.

## Resolution

`SidFile::parse` accepts PSID v5. Tests sit at the public `parse` seam: the corpus row, synthetic headers in `tests/parse.rs`, and a proptest that now also mutates a v5 seed.

- **multiSidConfig (`+7A`) and start (`+7B`)**: 2–15 SIDs, generated from the 7 step patterns (`$20`, `$40`, `$80`, `$100`, `$20/$60`, `$20/$E0`, `$100/$300`). Addresses in `$D7E1–$DDFF` skip by `+$600`. A valid `+7B` page moves SID 2 there and the steps continue from it; an invalid one means the standard start. Validation is strict: a count of 1, configs 7–15, or a nonzero config/start for a single SID give `Error::BadMultiSidConfig`; a count beyond `$DFE0` gives `Error::TooManySids`.
- **Model and panning**: bits 4–5 set every chip's model. Bits 6–9 become `PanLayout` / `PanMode` (Standard/Direct before v5). The L/C/R assignment per chip is left to issue 68.
- **FM OPL (bit 11)**: `Error::FmOpl`, v5 only; earlier versions treat the bit as reserved.
- **Song lengths (bit 10)**: `song_lengths: Option<Vec<Option<Duration>>>`. The `songs × 4` BCD table is stripped from the end before the load-address prefix is handled. A malformed entry becomes `None` and adds `Warning::MalformedSongLength { song }` to `SidFile::warnings`, and the file is still accepted. A file shorter than its table gives `Truncated`; a table with no C64 data before it gives `EmptyPayload`.
- **Variable-length metadata**: name, author and released share the 96 bytes at `+16`, separated by null padding, and may each exceed 32 bytes. If any string is missing (including the spec's unterminated 32-character name), all three come from the fixed 32-byte fields.

Coverage is 100 % for lines and regions. Mutants: 177 caught, 2 unviable, 4 missed, all equivalent: `len < 8`, `|`→`^` on disjoint bits (×2), and `< $DE00`, which no step reaches before the skip.

## Spec references

- [spec §3.6 SID file parsing (sidra-sidfile), including v5](../../sid-emulation/spec.md#36-sid-file-parsing-sidra-sidfile-including-v5)
- [Multi-SID mixing and output channel layout](../../sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)
- [Songlength handling](../../sid-emulation/issues/20-songlength-handling.md)
