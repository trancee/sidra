# Build the per-cycle 6510 core with legal load, store and ALU opcodes

Type: slice
Status: open
Label: ready-for-agent
Milestone: M1
Blocked by: [01-m0-milestone.md](01-m0-milestone.md)

## What

Implement the CPU as a per-cycle state machine with exactly one bus access per step, behind a bus trait. Cover the addressing modes and the legal load, store, transfer, logic, arithmetic (binary), compare and increment/decrement opcodes, including dummy reads. Follow the per-cycle tables in `docs/64doc.txt`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Each implemented opcode has a cycle-trace test (address, R/W and data per cycle) taken from `docs/64doc.txt`.
- [ ] Page-crossing penalties and dummy reads appear in the traces.
- [ ] Any byte stream executes without a host panic (property test, S2).
- [ ] 100 % line and region coverage for `sidra-cpu` (U3).

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
