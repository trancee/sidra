# M8: Multi-SID panning, stems and v5

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M8
Blocked by: [67-m8-multi-sid.md](67-m8-multi-sid.md), [68-m8-panning.md](68-m8-panning.md), [69-m8-stems.md](69-m8-stems.md), [70-m8-gates.md](70-m8-gates.md), [71-m8-perf.md](71-m8-perf.md)

## What

Milestone issue for M8. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] T0 passes for the multi-SID tunes (merged stream) and for the derived v5 file (equal to sidra's own stream for its v4 original).
- [ ] T2 passes on `spread-multisid.csv` (mono mixdowns) with the multi-SID floors.
- [ ] Native performance is ≥ 10× real time with 3 SIDs.

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.11 Multi-SID mixing and output layout (sidra-player)](../../sid-emulation/spec.md#311-multi-sid-mixing-and-output-layout-sidra-player)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [spec §4.5 Performance budget](../../sid-emulation/spec.md#45-performance-budget)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
