# Implement headless VIC-II timing

Type: slice
Status: open
Label: ready-for-agent
Milestone: M2
Blocked by: [17-m2-machine-scheduler.md](17-m2-machine-scheduler.md)

## What

Implement the 6569, 6567R8 and 6567R56A as a runtime enum with the fixed crystal clocks. Cover the badlines, BA/AEC, sprite DMA, the raster IRQ, and DMA delay and refresh as described in `docs/vic-ii.txt`. No video output.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Lines × cycles and cycles per frame match the spec §3.4 table for each revision (test).
- [ ] Badlines steal 40–43 cycles and pull BA low 3 cycles ahead (cycle-trace tests).
- [ ] Sprite DMA steals the documented cycles.
- [ ] The raster IRQ fires at cycle 0, or cycle 1 on line 0 (test).
- [ ] The default revision is 6569 for PAL and 6567R8 for NTSC, and it can be overridden.

## Spec references

- [spec §3.4 VIC-II timing (headless)](../../sid-emulation/spec.md#34-vic-ii-timing-headless)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
