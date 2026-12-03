# Run nestest with a register and cycle trace

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M1
Blocked by: [12-m1-cpu-illegal.md](12-m1-cpu-illegal.md), [13-m1-cpu-interrupts.md](13-m1-cpu-interrupts.md)

## What

Run the fetched nestest ROM in automation mode: the PRG is mapped at `$8000` and `$C000` and execution starts at `$C000`. Compare every step with the pinned `nestest.log`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Every step matches `nestest.log` in PC, A, X, Y, P, SP and `CYC`, including the illegal opcodes.
- [x] The first divergence is reported with the log line and our state.
- [x] The test reads the files from `.cache/suites/nestest/` after hash verification and never commits them.
- [x] It runs in `cargo xtask verify` T1.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
- ../../../verification/suites.toml

## Resolution

- `xtask/src/t1/nestest.rs`: `trace(prg, log)` runs the PRG at `$C000` from the log's reset state (P `$24`, SP `$FD`, `CYC` 7) and compares PC, A, X, Y, P, SP and `CYC` before every instruction. All 8991 steps match. `check(root)` hash-verifies the cached files through `oracles::fetch_suites` before reading them.
- **Decision (user): cpu-variant.** The 2A03 has no decimal mode, so `sidra-cpu` gained `Cpu::without_decimal()`: D is just a flag for ADC, SBC and ARR. With decimal mode on, nestest diverges at line 231 (A `$71` against the log's `$6B`).
- No `$8000` mirror and no ROM write guard. nestest never reaches either, and the mutation sweep showed they were untested.
- `verify t1` adds `nestest: pass (8991 steps)`. Any nestest error fails T1.
