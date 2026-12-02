# Implement the CIA timers, ICR and interrupt outputs

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [17-m2-machine-scheduler.md](17-m2-machine-scheduler.md)

## What

Implement the 6526 timers A and B (one-shot, continuous, chaining), the latch and force-load, the ICR with its masks, and the IRQ/NMI outputs. The CIA revision is a runtime enum.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Unit tests cover the timer modes, latch writes (including rewrites during counting, as Wizball does), force-load and chaining.
- [ ] Reading the ICR acknowledges it.
- [ ] The old 6526 raises IRQ one cycle later than the 6526A (test).
- [ ] Pipeline details (period = latch + 1, load latency) are cited in code; M2's T1 testprogs fix their final values.

## Spec references

- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
