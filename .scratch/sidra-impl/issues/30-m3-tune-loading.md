# Load PSID tunes into the booted machine and switch subtunes

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M3
Blocked by: [29-m3-psid-driver.md](29-m3-psid-driver.md), [28-m3-sidfile-v5.md](28-m3-sidfile-v5.md)

## What

After the cold boot, load the payload, install the driver and call init for the chosen subtune. A subtune change restores the post-boot snapshot. Default CIA and VIC revisions follow spec §3.3 and §3.4.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Loading a tune boots once; changing subtune restores the post-boot snapshot and is bit-identical to a fresh boot plus load (test).
- [x] The default CIA follows the effective model of SID #1 (6526 with a 6581, 6526A with an 8580), and an explicit CIA override wins (test).
- [x] The VIC revision defaults from the video standard; Supremacy (clock "unknown") runs as PAL.
- [x] Init output is rendered from the first cycle (observer test).

## Resolution

- `sidra_machine::session::Session<S, O>` cold-boots once (`BOOT_LIMIT` 5 M cycles), keeps the booted machine (observer included) as a snapshot, then runs the PSID driver. `select(song)` clones the snapshot and swaps it in only on success. Tested bit-identical to a fresh `new` (cycle, RAM, registers, SID-write stream).
- `Hardware::for_tune(&SidFile, Overrides)`: SID #1 unknown/both → 6581; 8580 → CIA 6526A, else 6526; NTSC video → NTSC, else PAL; VIC from the standard; the mains frequency (`PowerLine`) follows the standard (tested via CIA TOD). Every override wins.
- `LoadError::{Config, Boot, Driver}`; `Config` added because `Machine::new` can fail, with `Display`/`Error` for `ConfigError`.
- Observer test: init's `$D400` write is seen within 200 cycles of the load.
- Shared stub-KERNAL fixtures moved to `tests/common/mod.rs`.
- Ignored real-ROM test: Supremacy resolves to PAL/6569, and song 1 → 2 matches a fresh load.

## Spec references

- [spec §3.5 Power-on state and boot](../../sid-emulation/spec.md#35-power-on-state-and-boot)
- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §3.4 VIC-II timing (headless)](../../sid-emulation/spec.md#34-vic-ii-timing-headless)
- [spec §4.6 Corpus](../../sid-emulation/spec.md#46-corpus)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
