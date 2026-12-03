# Implement headless VIC-II timing

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M2
Blocked by: [17-m2-machine-scheduler.md](17-m2-machine-scheduler.md)

## What

Implement the 6569, 6567R8 and 6567R56A as a runtime enum with the fixed crystal clocks. Cover the badlines, BA/AEC, sprite DMA, the raster IRQ, and DMA delay and refresh as described in `docs/vic-ii.txt`. No video output.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Lines × cycles and cycles per frame match the spec §3.4 table for each revision (test).
- [x] Badlines steal 40–43 cycles and pull BA low 3 cycles ahead (cycle-trace tests).
- [x] Sprite DMA steals the documented cycles.
- [x] The raster IRQ fires at cycle 0, or cycle 1 on line 0 (test).
- [x] The default revision is 6569 for PAL and 6567R8 for NTSC, and it can be overridden.

## Spec references

- [spec §3.4 VIC-II timing (headless)](../../sid-emulation/spec.md#34-vic-ii-timing-headless)
- [Host machine timing](../../sid-emulation/issues/02-host-machine-timing.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)

## Resolution

- `crates/sidra-machine/src/vic.rs` models the 6569, 6567R8 and 6567R56A headless: raster counter, `$D011`/`$D012` latch and compare (rechecked in the cycle after a write), `$D019`/`$D01A`, the badline condition rechecked every cycle with DEN sampled in line `$30`, sprite DMA with Y expansion and crunch, and BA. `Revision::from(Standard)` picks the default; `Vic::new(revision)` overrides it. Bauer's article is the timing source; libsidplayfp and VICE (GPL) were behavioural references only. Graphics, light pen and collisions are out of scope.
- `tests/vic.rs` (15 chip-level tests): geometry per revision, BA traces for badlines and sprites against Bauer's diagrams, raster IRQ timing including line 0, register readback.
- `tests/vic_dma.rs` measures stolen cycles at machine level: a badline steals 43 cycles from reads, writes run on for up to 3 cycles after BA falls (40–43 stolen), and sprite DMA steals its BA window.
- `tests/irqdma.rs` runs the 16 VICE `interrupts/irqdma` programs (`#[ignore]`, release, ~20 s) on 6526 and 6526A; all pass. Diffing `recordN.prg` against the hardware dumps exposed a CPU bug: interrupts were not sampled during RDY stalls. `sidra-cpu` now renews the newest sample in a stalled cycle, with the CLI, SEI, PLP and taken-branch exceptions pinned by six tests in `crates/sidra-cpu/tests/interrupts.rs`; tests 1, 5, 6 and 7 match the hardware recordings bit-exactly.
- Mutation sweep of the stall rules: 6/6 killed.
