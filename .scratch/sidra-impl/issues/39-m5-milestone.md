# M5: 6581 analog part, fit pipeline and offline render

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [40-m5-fit-targets.md](40-m5-fit-targets.md), [41-m5-det-math.md](41-m5-det-math.md), [42-m5-dac-mixer.md](42-m5-dac-mixer.md), [43-m5-filter-6581.md](43-m5-filter-6581.md), [44-m5-board.md](44-m5-board.md), [45-m5-fit-harness.md](45-m5-fit-harness.md), [46-m5-fit-pipeline.md](46-m5-fit-pipeline.md), [47-m5-resampler.md](47-m5-resampler.md), [48-m5-player-render.md](48-m5-player-render.md), [49-m5-t2-harness.md](49-m5-t2-harness.md)

## What

Milestone issue for M5. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] T2: every non-degenerate PSID subtune of the 6581 baseline (`spread-6581.csv`) passes the per-subtune relative gates and the 6581 corpus floors and medians of spec §4.3. `verification/t2-known.toml` lists no `[[known]]` failures (issue 49 seeded it with 102 subtunes and both medians; issue 91 added Forbidden Forest's 17). `[[excluded]]` tunes the reference cannot judge (issue 91: Decathlon) may remain.
- [ ] `cargo xtask fit --check` passes.
- [ ] Required output: the fit-stage targets are set ([40-m5-fit-targets.md](40-m5-fit-targets.md)).

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §3.13 Player, resampler and native audio](../../sid-emulation/spec.md#313-player-resampler-and-native-audio)
- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
