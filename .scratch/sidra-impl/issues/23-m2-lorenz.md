# Run the Lorenz suite with LOAD and GETIN traps

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [22-m2-cold-boot.md](22-m2-cold-boot.md), [20-m2-cia-races.md](20-m2-cia-races.md)

## What

After a cold boot, run each Lorenz PRG on its own with ROMs from the normal ROM lookup (default `files/ROM/`). Hook the suite into T1 in `verify`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] A PRG passes when the KERNAL `LOAD` trap at `$FFD5` fires. It fails on a `GETIN` wait at `$FFE4` or at the cycle limit.
- [x] `CHROUT` (`$FFD2`) output is captured and shown for failures.
- [x] `branchwrap` is skipped per `verification/suites.toml`.
- [x] Every other Lorenz test passes, and the ANE/LXA constant is final and cited.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
- ../../../verification/suites.toml

## Resolution

- `xtask/src/t1/lorenz.rs` cold-boots once, then runs every PRG on a clone: it copies the PRG, sets the BASIC pointers, types `RUN` and steps with `Machine::run_until`. Traps (`LOAD` → pass, `GETIN` → fail, `CHROUT` capture) fire only while the KERNAL is mapped (`Machine::kernal_mapped`), because `trap16`/`trap17` run code in the RAM under it. `finish` passes on returning to `READY.` with "COMPLETED". Tests run in parallel, 200M-cycle limit each.
- Result: 268/268 pass; `branchwrap` excluded.
- ANE/LXA: a single `MAGIC = $EE` (Lorenz `aneb`/`lxab` compute with `ORA #$EE`; `trap1`–`15` need bits 0 and 4 clear; 64doc line 314). This replaces the M1 `$EF`/`$EE` split.
- New CIA behavior: PB6/PB7 timer outputs (pulse and toggle modes; `cia1pb6/7`, `cia2pb6/7`, `cia1tab`).
- `run_until` calls its callback once per instruction boundary, including when a RDY stall holds the fetch.
