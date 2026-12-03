# Model SHA/SHS/SHX/SHY and ANE under DMA

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md)

## What

SHA, SHS, SHX and SHY store `V & (H+1)`, but when a VIC-II DMA stall begins between their third and fourth cycle the `& (H+1)` drops and they store `V` (`CPU/shxy/readme.txt`). ANE also depends on RDY. 22 rows fail today: `CPU/sha/*5`, `CPU/shs/shsabsy5`, `CPU/shxy/shx-test`, `shxy4/5`, `shyx4/5` and `CPU/ane/*`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The stores and ANE behave as documented with and without a DMA stall. By user decision this is tested at the `Cpu::step` seam with a scripted RDY line (`crates/sidra-cpu/tests/rdy.rs`); the `verify t1` testprogs cover real badlines and sprite DMA.
- [x] Every `CPU/sha`, `CPU/shs`, `CPU/shxy` and `CPU/ane` row of `verify t1` passes.

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)


## Resolution

- **SHA/SHS/SHX/SHY:** the RDY drop-off was already modelled, but a page crossing used the dropped value as the address high byte. Following VICE testprogs `CPU/shxy/readme.txt` and VICE x64sc `SET_ABS_SH_I`, the high byte is now always `V & (H+1)`, whether or not the stored value drops the AND. This fixes all 16 SH rows.
- **ANE:** the two hardware recordings disagree. Lorenz's `trap1`–`trap17` need bits 0 and 4 of the constant clear (`$EE`). VICE `CPU/ane` checks for `$EF` and warns that it fails on some real C64s. By user decision the constant is configurable:
  - The default `Cpu::ANE_MAGIC` follows VICE x64sc: `$EF`, ANDed with `$EE` when RDY stalls the operand fetch.
  - `Cpu::with_ane_magic` builds another chip; the Lorenz runner uses `$EE`.
  - LXA stays `$EE` (VICE `LXA_MAGIC`; the `CPU/lax` rows need it).
- **`verify t1`:** VICE passes rise from 509 to 531, every Lorenz test still passes, and the remaining failures are issue 84's (`irq-ack-vicii`, `dd0dtest`).
