# Implement every illegal opcode, including the RDY-sensitive ones

Type: slice
Status: open
Label: ready-for-agent
Milestone: M1
Blocked by: [11-m1-cpu-control.md](11-m1-cpu-control.md)

## What

Implement all illegal opcodes from `docs/65xx_ill.txt`. ANE/LXA and SHA/SHX/SHY/TAS take the RDY state from the bus so that VIC DMA can affect them. JAM halts the CPU without panicking the host.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every one of the 256 opcodes has a cycle-trace test.
- [ ] The ANE/LXA magic constant is defined in one place with a citation. M2's T1 testprogs fix its final value (spec §3.1).
- [ ] SHA/SHX/SHY/TAS show the `&(H+1)` drop-off when RDY goes low at the documented cycle (test with a scripted RDY bus).
- [ ] JAM stops instruction fetch and is observable by the caller.

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
