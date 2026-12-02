# Add the T2 harness and gate the 6581 PSID baseline

Type: slice
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [48-m5-player-render.md](48-m5-player-render.md), [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md)

## What

Render with sidra, compare against the cached pinned reSIDfp render using the metric pipeline of `scripts/t2-calibrate/`, and apply the per-model gates. Skip degenerate subtunes.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] T2 uses the drift warp, never a hash comparison.
- [ ] Per-subtune relative gates and the 6581 corpus floors and medians are applied; degenerate subtunes are excluded from every gate.
- [ ] T2 runs in `cargo xtask verify` and is cancellable.
- [ ] All non-degenerate PSID subtunes of `spread-6581.csv` pass.

## Spec references

- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §4.6 Corpus](../../sid-emulation/spec.md#46-corpus)
- [Calibrating T2 audio tolerances against the reference oracles](../../sid-emulation/issues/13-calibrating-t2-audio-tolerances.md)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
