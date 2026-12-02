# Parse PSID v1–v4 and RSID headers

Type: slice
Status: open
Label: ready-for-agent
Milestone: M3
Blocked by: [16-m2-milestone.md](16-m2-milestone.md)

## What

Implement `SidFile::parse(&[u8])` in `sidra-sidfile` for PSID v1–v4 and RSID, following `docs/SID_file_format_v5.txt`. Cover load address handling, the speed bits, the clock and model flags, and the v3/v4 extra SID addresses.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every corpus file parses, and its fields match a table test.
- [ ] The speed bit index is `min(s−1, 31)` for v2+ without psidSpecific and `(s−1) mod 32` for v1 or psidSpecific (tests).
- [ ] v3/v4 `+7A`/`+7B` map to `$Dxx0` only for even `$42–$7E` or `$E0–$FE`; "unknown" models resolve to SID 1's model.
- [ ] RSIDs with load, play or speed ≠ 0 are rejected.
- [ ] Malformed, truncated, boundary, oversized and unknown-version inputs return errors and never panic (U10, S2; fuzz test).

## Spec references

- [spec §3.6 SID file parsing (sidra-sidfile), including v5](../../sid-emulation/spec.md#36-sid-file-parsing-sidra-sidfile-including-v5)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [Multi-SID mixing and output channel layout](../../sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)
