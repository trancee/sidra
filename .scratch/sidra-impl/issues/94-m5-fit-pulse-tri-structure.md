# Close the 6581 pulse+triangle combined-waveform gap

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [88-m5-fit-combined-structure.md](88-m5-fit-combined-structure.md)

## What

Issue 88 made the pull-down asymmetric. That fits saw+tri exactly, but pulse+tri (0x51) still misses: 15.96 dB alone with the shipped asymmetric fit (pooled stage 16.17 dB), so it stays a placeholder. The issue-88 prototype (branch `proto/88-combined`, `prototype/88-combined/`) established three things:

- The oracle's OSC3 is a deterministic function of the 12-bit AND.
- The data covers all 2048 triangle values.
- Each OSC3 bit is exactly linearly separable over the AND's zero pattern: a per-bit LP over a full 12-weight matrix is exact.

Compact families plateau well short of the 40 dB target:

| Model | OSC3 SNR on pulse+tri |
|---|---|
| Symmetric pull-down | 14.8 dB |
| Asymmetric / power-law, optionally with a per-bit threshold slope | about 18 dB |
| Resistive chain plus a shared pulse node (one comparator fanned out to all 12 selectors) | 22.5 dB |

The residual misses are mostly at the MSB, where the output is otherwise zero. Find a die-justified structure that reaches the target. If none exists, decide whether a full per-bit weight matrix (a linearised bit-line network) is acceptable.

## Acceptance criteria

- [ ] pulse+tri reaches the `combined` target in `verification/fit-targets.toml`.
- [ ] The structure is justified from the die or schematic (ADR 0001), and any model change is covered by a test at an agreed seam.
