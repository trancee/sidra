# Bound the fitted 6581 cutoff span

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Issue 100 adopted the 6581 filter fit at runtime. The fitted cutoff curve is steeper than the pre-fit one: fc 512 ≈ 2.6 kHz, fc 768 ≈ 5.3 kHz, and fc ≥ 1024 is effectively open (over 60 kHz). The captures can't observe anything above ~20 kHz, so the fit leaves the top of the span unconstrained. Resonance at RES 15 also adds only 4–6 dB of band-pass peak below fc 1024.

## Acceptance criteria

- [ ] The fitted 6581 cutoff stays within a physically plausible span across fc 0–2047 (bounded FC_VOLTS / θ or an added constraint).
- [ ] No new T2 failures; `cargo xtask fit --check` passes.
