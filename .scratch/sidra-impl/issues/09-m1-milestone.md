# M1: 6510 CPU including illegal opcodes

Type: milestone
Status: resolved
Label: ready-for-agent
Milestone: M1
Blocked by: [10-m1-cpu-core.md](10-m1-cpu-core.md), [11-m1-cpu-control.md](11-m1-cpu-control.md), [12-m1-cpu-illegal.md](12-m1-cpu-illegal.md), [13-m1-cpu-interrupts.md](13-m1-cpu-interrupts.md), [14-m1-dormann.md](14-m1-dormann.md), [15-m1-nestest.md](15-m1-nestest.md)

## What

Milestone issue for M1. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [x] T1: the in-scope Dormann tests (`6502_functional_test`, `6502_decimal_test`, `6502_interrupt_test`) pass on a bare 64K bus.
- [x] T1: nestest matches the pinned `nestest.log` in PC, A, X, Y, P, SP and `CYC`, illegal opcodes included.
- [x] Both run from `cargo xtask verify`, and the M0 quality gate still passes.

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)

## Resolution

The gate passed on `main` at `fb2dfb0` (2026-12-03). Slices 10–15 are all resolved.

- **Dormann (T1):** `6502_functional_test` and `6502_decimal_test` pass on a bare 64K bus. `6502_interrupt_test` stops at the documented NMOS BRK/NMI hijack trap (`$075C`), as a real NMOS part does, and passes once the two NMOS traps (`$075C`, `$06F3`) are skipped. Both runs are asserted, as agreed with the user (issue 14). The 65C02 extended test is excluded as out of scope.
- **nestest (T1):** all 8991 steps match `nestest.log` in PC, A, X, Y, P, SP and `CYC`, illegal opcodes included. It runs on `Cpu::without_decimal()`, because the 2A03 has no decimal mode (issue 15).
- **Wiring:** both run from `cargo xtask verify`, which exits 0. T0, T2 and browser report the milestone where they arrive.
- **M0 gate:** `cargo xtask quality` passes (fmt, clippy `-D warnings`, 100 % coverage of the core crates), and so does `cargo xtask check`.
