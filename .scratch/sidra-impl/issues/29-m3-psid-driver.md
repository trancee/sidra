# Write the clean-room PSID driver

Type: slice
Status: open
Label: ready-for-agent
Milestone: M3
Blocked by: [27-m3-sidfile-header.md](27-m3-sidfile-header.md)

## What

Write our own ~1-page 6502 driver and its placement. It sets up the vectors, the IRQ handler, the `$01` rule, the init call and the VBI/CIA triggers, as listed in spec §3.7. Implement psidSpecific speed and clock semantics.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Placement follows `startPage`/`pageLength`, including the `0` (highest free page in `$0400–$CFFF`) and `$FF` (page `$0400` plus a warning) cases (tests).
- [ ] Both `$0314/5` and `$FFFE/F` point to the IRQ handler, and both NMI vectors point to an RTI.
- [ ] `$01` follows the spec §3.7 table before every init and play call (test per range).
- [ ] Init runs with SEI, A = song−1 and X = Y = 0 and no timeout; play IRQs are armed only after it returns; a diagnostic is logged after 1 s; play = 0 leaves the tune's own IRQ setup alone.
- [ ] VBI uses raster line 0, and CIA uses timer A at `$4025` (PAL) or `$4295` (NTSC), with the other timers stopped at `$FFFF` and `$02A6` set from the clock.
- [ ] No VICE driver bytes are used (ADR 0001).

## Spec references

- [spec §3.7 PSID driver](../../sid-emulation/spec.md#37-psid-driver)
- [spec §2.5 Clean-room rule (ADR 0001)](../../sid-emulation/spec.md#25-clean-room-rule-adr-0001)
- [SID file player environment](../../sid-emulation/issues/03-sid-file-player-environment.md)
- [PSID driver timing contract](../../sid-emulation/issues/14-psid-driver-timing-contract.md)
- [ADR 0001](../../../docs/adr/0001-clean-room-sid-implementation.md)
