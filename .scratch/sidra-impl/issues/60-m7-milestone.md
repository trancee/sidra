# M7: RSID, 8580 and Chip presets

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M7
Blocked by: [61-m7-rsid.md](61-m7-rsid.md), [62-m7-8580-digital.md](62-m7-8580-digital.md), [63-m7-8580-analog.md](63-m7-8580-analog.md), [64-m7-presets.md](64-m7-presets.md), [65-m7-gates.md](65-m7-gates.md)

## What

Milestone issue for M7. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] T0 and T2 pass for the RSID tunes, including the RSID subtunes of the 6581 baseline.
- [ ] T0 and T2 pass for the 8580 (`spread-8580.csv` with the 8580 floors).
- [ ] T1: the VICE SID testprogs pass for the 8580.

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.8 RSID start-up](../../sid-emulation/spec.md#38-rsid-start-up)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
