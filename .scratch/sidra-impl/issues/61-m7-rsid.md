# Start RSID tunes, including BASIC-flag tunes

Type: slice
Status: open
Label: ready-for-agent
Milestone: M7
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Start RSIDs from the exact KERNAL rev 3 cold-reset state with a `SYS`-style entry, and run BASIC-flag tunes by typing `RUN` after loading.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The start state matches spec §3.8 (raster `$137` with IRQ disabled, CIA1 TA at 60 Hz with IRQ on, `$01=$37`, `$0314=$EA31`, `$02A6` from detection) (test).
- [ ] `$030C` holds song−1 for both entry styles.
- [ ] For BASIC-flag tunes the BASIC end pointers are set and `RUN` + Return is placed in `$0277` with the count at `$C6` (test).
- [ ] RoboCop songs 1–7 and Myth, Arkanoid and Analoque play (T0 smoke).

## Spec references

- [spec §3.8 RSID start-up](../../sid-emulation/spec.md#38-rsid-start-up)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
