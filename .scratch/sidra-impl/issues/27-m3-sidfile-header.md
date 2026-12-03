# Parse PSID v1–v4 and RSID headers

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M3
Blocked by: [16-m2-milestone.md](16-m2-milestone.md)

## What

Implement `SidFile::parse(&[u8])` in `sidra-sidfile` for PSID v1–v4 and RSID, following `docs/SID_file_format_v5.txt`. Cover load address handling, the speed bits, the clock and model flags, and the v3/v4 extra SID addresses.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Every corpus file parses, and its fields match a table test.
- [x] The speed bit index is `min(s−1, 31)` for v2+ without psidSpecific and `(s−1) mod 32` for v1 or psidSpecific (tests).
- [x] v3/v4 `+7A`/`+7B` map to `$Dxx0` only for even `$42–$7E` or `$E0–$FE`; "unknown" models resolve to SID 1's model.
- [x] RSIDs with load, play or speed ≠ 0 are rejected.
- [x] Malformed, truncated, boundary, oversized and unknown-version inputs return errors and never panic (U10, S2; fuzz test).

## Resolution

`SidFile::parse` (owned `SidFile`, `Speed`, `SidModel`, `VideoStandard`, `Chip`, 14-variant `Error`) in `crates/sidra-sidfile/src/lib.rs`.

- Corpus table (`tests/corpus.rs`, `#[ignore = "needs files/"]`): all 24 non-v5 files match `sidplayfp -v` 2.16.2 and `xxd`. `sidplayfp` prints ASCII, so Hermit's `Mihály Horváth` comes from the raw `$E1` bytes.
- Synthetic headers (`tests/parse.rs`, 21 tests): Windows-1252 including `0x80–0x9F` and unterminated 32-byte fields; v1 has no flags; `+7A` from v3 and `+7B` from v4; invalid or duplicate extra-SID bytes mean no SID; model fallback; both speed indexings; video standard; every `Error` variant and its message.
- Also enforced (spec MUSTs): data offset per version, 1–256 songs, start song in range, MUS rejected, non-empty payload ending by `$FFFF`, init inside the payload, RSID version ≥ 2, load ≥ `$07E8`, init not in ROM/I/O, C64 BASIC flag ⇒ init 0 (`init_address: None`).
- Version 5 returns `UnsupportedVersion(5)` until issue 28.
- Robustness (`tests/robustness.rs`, proptest): arbitrary bytes and mutated v4/RSID headers never panic, and anything accepted satisfies the MUSTs.
- Gates: 100 % line and region coverage; `cargo mutants -p sidra-sidfile`: 92 caught, 2 unviable, 3 missed, all equivalent (`len < 8`→`<= 8`, where the data-offset length check still returns `Truncated`; two `|`→`^` on disjoint bits).

## Spec references

- [spec §3.6 SID file parsing (sidra-sidfile), including v5](../../sid-emulation/spec.md#36-sid-file-parsing-sidra-sidfile-including-v5)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [Multi-SID mixing and output channel layout](../../sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)
