# Implement the CIA timers, ICR and interrupt outputs

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [17-m2-machine-scheduler.md](17-m2-machine-scheduler.md)

## What

Implement the 6526 timers A and B (one-shot, continuous, chaining), the latch and force-load, the ICR with its masks, and the IRQ/NMI outputs. The CIA revision is a runtime enum.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Unit tests cover the timer modes, latch writes (including rewrites during counting, as Wizball does), force-load and chaining.
- [x] Reading the ICR acknowledges it.
- [x] The old 6526 raises IRQ one cycle later than the 6526A (test).
- [x] Pipeline details (period = latch + 1, load latency) are cited in code; M2's T1 testprogs fix their final values.

## Spec references

- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)

## Resolution

`sidra_machine::cia::{Cia, CiaModel, Output}` implements `Chip`. Timers A and B use a per-cycle state-word pipeline, following the behaviour of VICE `ciatimer.h` and libsidplayfp `Timer::clock` (cited in the module docs; no code is taken). The pipeline covers:

- the two-stage count start;
- period = latch + 1;
- the two-cycle force-load and the one-cycle latch-high load while stopped;
- the one-shot pipeline;
- B counting A's underflows.

The ICR mask, flags, read-acknowledge and the IRQ/NMI output are modelled. The 6526 pulls the line one cycle after the 6526A.

Ports, TOD and serial are out of scope: ports read $FF and the other registers store. ICR-read/timer-B races and NMI-ack timing are left to issue 20.

Tests are in `crates/sidra-machine/tests/cia.rs`: seams S1–S6 plus the unmodelled registers. Line and region coverage is 100 %. The mutation sweep killed 35/35; `mask & 0x1F` is the one equivalent mutant left. The M2 T1 testprogs will pin the latencies.
