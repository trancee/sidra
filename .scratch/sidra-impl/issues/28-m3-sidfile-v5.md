# Parse the v5 header extensions

Type: slice
Status: open
Label: ready-for-agent
Milestone: M3
Blocked by: [27-m3-sidfile-header.md](27-m3-sidfile-header.md)

## What

Add the v5 fields: multiSidConfig (2–15 SIDs), the model bits 4–5 for all chips, the panning hints (bits 6–9), the FM OPL flag (bit 11) and the embedded song-length table (bit 10).

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid` parses as 3 SIDs at `$D400/$D420/$D440` with L/C/R and Direct.
- [ ] Flag bit 11 tunes are rejected with a clear error.
- [ ] The embedded song-length table is parsed and stripped from the payload. A malformed table is still stripped, its entries become unknown, a warning is issued, and the file is accepted (tests).
- [ ] U10 negative tests cover every v5 field.

## Spec references

- [spec §3.6 SID file parsing (sidra-sidfile), including v5](../../sid-emulation/spec.md#36-sid-file-parsing-sidra-sidfile-including-v5)
- [Multi-SID mixing and output channel layout](../../sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)
- [Songlength handling](../../sid-emulation/issues/20-songlength-handling.md)
