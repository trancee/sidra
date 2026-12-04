# Add the T0 harness and the exemptions file

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M3
Blocked by: [31-m3-dump.md](31-m3-dump.md), [01-m0-milestone.md](01-m0-milestone.md)

## What

Generate and cache the `vsid -sounddev dump` references, compare them with `sidra dump` using the T0 equality rule, and use the deterministic subtune sample. Create `verification/t0-exemptions.toml`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Equality means the same (register, value) sequence with exact cycle gaps within each play call, allowing one constant offset per subtune (tests with synthetic streams).
- [x] Tunes with more than 20 subtunes use the deterministic, evenly spaced sample that includes the start song.
- [x] Exemptions are read per tune and subtune as `{reason, spec section, start offset}`.
- [x] T0 runs from `cargo xtask verify` and passes on every single-SID PSID, with 81 subtunes listed as `[[known]]` failures for [issue 85](85-m3-t0-residuals.md) (user decision).

## Resolution

- **Harness** (`xtask/src/t0.rs`, tests in `xtask/tests/t0.rs`):
  - `compare` drops `vsid`'s pre-init `$D418` = `$0F` write, takes the offset from the first writes, and requires the same (register, value) and cycle + offset for every write before the window's end (60 s less one frame, in sidra's time).
  - `sample` takes every subtune up to 20, else 20 counted on from the start song in steps of songs/20, wrapping round.
  - `List` reads `verification/t0-exemptions.toml`: `[[exemption]]` (spec-vs-vsid, `{tune, subtune, reason, section, start}`, where `start` is the first write not compared) and `[[known]]` (a sidra bug, `{tune, subtune, issue}`). A known failure that starts matching fails the tier until it is removed.
  - `run` covers every single-SID PSID in `files/`, caches `vsid`'s dumps in `.cache/t0/vice-<version>/` (vsid exits 1 at `-limitcycles`, so only the dump file counts), runs the release `sidra dump --vice-compat`, in parallel. `cargo xtask verify t0` builds the CLI first.
- **Driver** (by user decision, HVSC v5 as `vsid` does; spec §3.7 and [issue 14](../../sid-emulation/issues/14-psid-driver-timing-contract.md) amended): init runs at `vsid`'s frame position with SP = `$FF`; the play interrupt is armed before init; the handler saves `$01`, acknowledges, sets `$01` and calls play with A = `$01`; the timing constants were measured black-box against `vsid`.
- **Result:** exact T0 matches rose from 0 to 73 of 154 sampled subtunes. The rest differ by a few cycles in play-call timing and are triaged in issue 85.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §4.6 Corpus](../../sid-emulation/spec.md#46-corpus)
- [spec §3.7 PSID driver](../../sid-emulation/spec.md#37-psid-driver)
- [Reference oracles](../../sid-emulation/issues/05-reference-oracles.md)
- [Verification strategy](../../sid-emulation/issues/08-verification-and-acceptance.md)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
