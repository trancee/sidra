# Run nestest with a register and cycle trace

Type: slice
Status: open
Label: ready-for-agent
Milestone: M1
Blocked by: [12-m1-cpu-illegal.md](12-m1-cpu-illegal.md), [13-m1-cpu-interrupts.md](13-m1-cpu-interrupts.md)

## What

Run the fetched nestest ROM in automation mode: the PRG is mapped at `$8000` and `$C000` and execution starts at `$C000`. Compare every step with the pinned `nestest.log`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every step matches `nestest.log` in PC, A, X, Y, P, SP and `CYC`, including the illegal opcodes.
- [ ] The first divergence is reported with the log line and our state.
- [ ] The test reads the files from `.cache/suites/nestest/` after hash verification and never commits them.
- [ ] It runs in `cargo xtask verify` T1.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
- ../../../verification/suites.toml
