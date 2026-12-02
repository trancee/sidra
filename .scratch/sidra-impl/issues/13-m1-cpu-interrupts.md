# Implement IRQ, NMI, BRK and RDY timing

Type: slice
Status: open
Label: ready-for-agent
Milestone: M1
Blocked by: [11-m1-cpu-control.md](11-m1-cpu-control.md)

## What

Implement interrupt polling and sequencing as listed in spec §3.1, plus RDY stalls (RDY is ignored on write cycles).

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] IRQ is polled at the end of the penultimate cycle (trace test).
- [ ] CLI/SEI/PLP delay recognition by one instruction, and RTI does not (tests).
- [ ] A taken branch without a page cross delays IRQ/NMI by one instruction (test).
- [ ] The vector is chosen after cycle 4, so an NMI can hijack a BRK (test).
- [ ] Interrupt sequences take 7 cycles, and NMI is edge-triggered.
- [ ] RDY low stalls the next read cycle and never a write cycle (test).

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
