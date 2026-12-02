# Gate RSID and 8580 in T0 and T2

Type: slice
Status: open
Label: ready-for-agent
Milestone: M7
Blocked by: [61-m7-rsid.md](61-m7-rsid.md), [63-m7-8580-analog.md](63-m7-8580-analog.md)

## What

Extend T0 to the RSIDs and T2 to the RSID subtunes of `spread-6581.csv` and to `spread-8580.csv` with the 8580 floors.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] T0 passes for every RSID, apart from recorded exemptions.
- [ ] T2 passes for the RSID subtunes of the 6581 baseline and for RoboCop 3 on the 8580.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
