# Model SHA/SHS/SHX/SHY and ANE under DMA

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [24-m2-vice-testprogs.md](24-m2-vice-testprogs.md)

## What

SHA, SHS, SHX and SHY store `V & (H+1)`, but when a VIC-II DMA stall begins between their third and fourth cycle the `& (H+1)` drops and they store `V` (`CPU/shxy/readme.txt`). ANE also depends on RDY. 22 rows fail today: `CPU/sha/*5`, `CPU/shs/shsabsy5`, `CPU/shxy/shx-test`, `shxy4/5`, `shyx4/5` and `CPU/ane/*`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The stores and ANE behave as documented with and without a DMA stall, tested by stepping a `Machine` across a badline or sprite DMA.
- [ ] Every `CPU/sha`, `CPU/shs`, `CPU/shxy` and `CPU/ane` row of `verify t1` passes.

## Spec references

- [spec §3.1 6510 CPU (sidra-cpu)](../../sid-emulation/spec.md#31-6510-cpu-sidra-cpu)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)

