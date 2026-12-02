# Add the CIA ICR/timer-B races and NMI acknowledge timing

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [19-m2-cia-timers.md](19-m2-cia-timers.md)

## What

Implement the per-model ICR-read/timer-B races and the NMI acknowledge timing following the VICE `CIA/*` and `interrupts/cia-int` evidence.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The races and NMI-ack timing pass the corresponding VICE testprogs for both CIA models (run through the T1 runner once available; until then, cycle-trace tests).

## Spec references

- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
