# Implement IRQ, NMI, BRK and RDY timing

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M1
Blocked by: [11-m1-cpu-control.md](11-m1-cpu-control.md)

## What

Implement interrupt polling and sequencing as listed in spec §3.1, plus RDY stalls (RDY is ignored on write cycles).

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] IRQ is polled at the end of the penultimate cycle (trace test).
- [x] CLI/SEI/PLP delay recognition by one instruction, and RTI does not (tests).
- [x] A taken branch without a page cross delays IRQ/NMI by one instruction (test).
- [x] The vector is chosen after cycle 4, so an NMI can hijack a BRK (test).
- [x] Interrupt sequences take 7 cycles, and NMI is edge-triggered.
- [x] RDY low stalls the next read cycle and never a write cycle (test).

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)

## Resolution

- `Bus` gains `irq()` and `nmi()`, level methods that default to false and are sampled after each cycle's access. `rdy()` is sampled before the access.
- Polling: each cycle records "interrupt wanted" (NMI latched, or IRQ with I clear). An instruction ends in an interrupt sequence if this was set in its penultimate cycle.
  - The CLI/SEI/PLP delay and RTI's lack of one follow from when each changes I.
  - A taken branch skips the poll in its operand-fetch cycle, so a taken branch without a page cross uses the opcode-fetch sample.
  - Interrupt sequences (BRK included) don't poll, so one handler instruction always runs.
- Sequences: a hardware interrupt reuses BRK's 7 cycles, without the PC increment and with B clear. The vector is chosen when P is pushed (cycle 5), so an NMI latched by cycle 4 hijacks BRK or IRQ. The NMI latch is edge-triggered and cleared when its vector is taken.
- RDY: with RDY low, the CPU snapshots itself and runs the cycle through a probe bus. A read cycle is then undone and repeats at the same address next cycle. A write cycle goes ahead.
  - ANE/LXA and SHx now see "the previous cycle stalled" instead of a sampled RDY.
  - The NMI edge detector keeps running during a stall, while IRQ polling is frozen. IRQ recognition during DMA is checked against the `irqdma` dumps in M2.
- Tests:
  - `tests/interrupts.rs` (new) uses a scripted IRQ/NMI/RDY bus (S1) and checks the pushed status, S and I (S2).
  - The robustness proptest now also drives random IRQ, NMI and RDY lines and still sees one access per cycle.
- A hand mutation sweep killed 14 of 15 mutants. The survivor was a redundant flag clear, which was removed.
