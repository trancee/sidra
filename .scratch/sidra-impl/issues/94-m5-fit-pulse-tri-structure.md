# Close the 6581 pulse+triangle combined-waveform gap

Type: slice
Status: closed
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

- [x] pulse+tri reaches the `combined` target in `verification/fit-targets.toml`.
- [x] The structure is justified from the die or schematic (ADR 0001), and any model change is covered by a test at an agreed seam.

## Progress

**Prototype.** The prototype is on branch `proto/94-pulse-tri` (commit `9508380`, `prototype/94-pulse-tri/`). It uses the oracle's OSC3 table for pulse+tri (`pulse_tri.txt`). The 40 dB target allows less than one wrong MSB sample, so the rule has to be exact.

**Verdict.** An exact rule exists, with no per-bit weight matrix:

- A 1-bit survives iff the summed pull of its 0-bits is below a threshold. Each 0-bit's pull depends only on its signed distance (one profile above, one below), and the threshold is linear in the bit index.
- This fits a uniform bit-line layout: each selector sees the same neighbour coupling, plus a position-dependent comparator margin.
- No compact profile is exact, whether geometric, geometric plus offset, power law, linear, quadratic or double geometric. A constant threshold is not exact either. So the profile is measured, not parameterised.

**Model.** `Pulldown` is now `{above: [f64; 11], below: [f64; 11], threshold, slope}` for all four combinations. It contains the earlier asymmetric geometric form, so saw+tri and the AND-only combinations stay exact.

**Fit.** The `combined` stage solves a linear program with `microlp` 0.9 (an xtask-only dependency):

- Each pull weight is nonnegative, with a tiny cost.
- The threshold and slope are free.
- Each (AND, visible bit) pair adds a margin constraint with a slack variable, weighted by sample count × 4^(bit−4).

A perceptron fit was tried first and abandoned: the margin is too small for it to converge.

**Result.** `cargo xtask fit` reports `combined`: ∞ dB, fitted in 818 ms. All four combinations now match the oracle's OSC3 exactly, and pulse+tri is `Fitted` instead of a placeholder. Every other stage's values are unchanged.

Seams tested:

- `Pulldown::apply` with a threshold slope.
- `Pulldown::apply` with a non-monotone (free) profile.
- `fit_stage(Combined)` recovering a non-geometric profile plus a slope.
