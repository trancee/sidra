# Fix the remaining CIA and interrupt testprogs

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md)

## What

Three rows fail for individual reasons: `CIA/dd0dtest/dd0dtest` (6526), `CIA/ciavarious/cia15` (timeout, both models) and `interrupts/irq-ackn-bug/irq-ack-vicii` (both models). Fix each and finalize the CIA pipeline and `$01` latency values with citations in code.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Each fix has a test at the public `Cia` or `Machine` interface that fails without it.
- [ ] Every in-scope CPU, CIA and interrupts row of `verify t1` passes; the CIA pipeline and `$01` latency values are final and cited in code (review).

## Spec references

- [spec §3.2 Bus, PLA and $01 port (sidra-machine)](../../sid-emulation/spec.md#32-bus-pla-and-01-port-sidra-machine)
- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)

