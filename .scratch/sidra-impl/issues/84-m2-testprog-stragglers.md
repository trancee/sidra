# Fix the remaining CIA and interrupt testprogs

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md)

## What

Three rows fail for individual reasons: `CIA/dd0dtest/dd0dtest` (6526), `CIA/ciavarious/cia15` (timeout, both models) and `interrupts/irq-ackn-bug/irq-ack-vicii` (both models). Fix each and finalize the CIA pipeline and `$01` latency values with citations in code.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Each fix has a test at the public `Cia` or `Machine` interface that fails without it.
- [x] Every in-scope CPU, CIA and interrupts row of `verify t1` passes; the CIA pipeline and `$01` latency values are final and cited in code (review).

## Resolution

- **`cia15`:** already passing when this issue was taken up (fixed by the earlier CIA work).
- **`dd0dtest` (6526):** on the old CIA, an interrupt flag set in the cycle after an ICR read was lost. Following VICE `core/ciacore.c`, the ICR update now keeps bit 7 from the pending state, and the interrupt event sets bit 7 only if no acknowledge is in flight. Test: `back_to_back_reads_keep_a_later_flag` (`tests/cia.rs`).
- **`irq-ack-vicii`:** the test acknowledges a VIC-II sprite-sprite collision IRQ, so by user decision the VIC now models sprite-sprite collisions (`$D01E` and IRQ bit 2). Sprite-background collisions and graphics stay out of scope.
  - A new `Video` trait lets the machine pass the VIC a `VideoBank` (RAM plus the character ROM in banks 0 and 2, with the bank taken from CIA2 port A) each cycle; `Chip` gains `port_a`.
  - Per-pixel sprite sequencers follow the order of VICE x64sc `vicii-draw-cycle.c`: drawing one cycle behind the fetches, the X match, halts during a sprite's own fetches, X expansion, multicolour pairs and idle data before a sprite's first fetch. A `$D01E` read clears it after the next cycle's pixels; the IRQ fires only when `$D01E` was empty.
  - Tests at the `Vic` interface (through `Video` with stub memory) in `tests/vic.rs`, plus the `verify t1` rows. Mutation testing found a real bug, the 6567R8 X of cycles 62–64, and drove further tests; the six surviving mutants swap `|` for `^` on disjoint bits.
  - The test is PAL-timed; `verify t1` runs it on PAL.
- **`verify t1`:** VICE passes rise from 531 to 534; every in-scope VICE row now passes.

## Spec references

- [spec §3.2 Bus, PLA and $01 port (sidra-machine)](../../sid-emulation/spec.md#32-bus-pla-and-01-port-sidra-machine)
- [spec §3.3 CIA 6526/6526A](../../sid-emulation/spec.md#33-cia-65266526a)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)

