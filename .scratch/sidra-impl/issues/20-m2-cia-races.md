# Add the CIA ICR/timer-B races and NMI acknowledge timing

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [19-m2-cia-timers.md](19-m2-cia-timers.md)

## What

Implement the per-model ICR-read/timer-B races and the NMI acknowledge timing following the VICE `CIA/*` and `interrupts/cia-int` evidence.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The races and NMI-ack timing pass the corresponding VICE testprogs for both CIA models (run through the T1 runner once available; until then, cycle-trace tests).

## Spec references

- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)

## Resolution

- `crates/sidra-machine/src/cia.rs` rebuilds libsidplayfp's `InterruptSource` (GPL, behaviour only): `Interrupt`, `UpdateIdr`, `SetIrq` and `ClearIrq` events in half-cycle slots with FIFO order, `ack0`/`write0`, the 6526's one-cycle trigger delay, its immediate source clear and timer-B flag loss, and the 6526A's late `SetIrq` after a read. Ports now read `PR | !DDR`.
- `tests/cia_int.rs` reconstructs VICE `interrupts/cia-int` (`do_test` driver executing from the CIA registers, both CIAs, CPU, quiet VIC): all 480 hardware points (5 forms × 24 timer values × ICR/time, IRQ/NMI × 6526/6526A) match.
- `tests/cia.rs` gains `icr_write_races` and `icr_read_races`; `icr`, `latch_writes`, `unmodelled_registers` and the `flagged` helper follow the delayed clear and port readback.
- Mutation sweep of the interrupt logic: 30/31 killed; the survivor (`SetIrq` rescheduled without `ack0`) is equivalent.
- The T1 runner (issue 24) will rerun cia-int as a real program alongside dd0dtest, irqdelay and the other `CIA/*` testprogs.
