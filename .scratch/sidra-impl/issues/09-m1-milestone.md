# M1: 6510 CPU including illegal opcodes

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M1
Blocked by: [10-m1-cpu-core.md](10-m1-cpu-core.md), [11-m1-cpu-control.md](11-m1-cpu-control.md), [12-m1-cpu-illegal.md](12-m1-cpu-illegal.md), [13-m1-cpu-interrupts.md](13-m1-cpu-interrupts.md), [14-m1-dormann.md](14-m1-dormann.md), [15-m1-nestest.md](15-m1-nestest.md)

## What

Milestone issue for M1. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] T1: the in-scope Dormann tests (`6502_functional_test`, `6502_decimal_test`, `6502_interrupt_test`) pass on a bare 64K bus.
- [ ] T1: nestest matches the pinned `nestest.log` in PC, A, X, Y, P, SP and `CYC`, illegal opcodes included.
- [ ] Both run from `cargo xtask verify`, and the M0 quality gate still passes.

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
- [Bundled CPU test suites](../../sid-emulation/issues/27-bundled-cpu-test-suites.md)
