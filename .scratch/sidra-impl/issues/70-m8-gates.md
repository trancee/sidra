# Gate multi-SID in T0 and T2

Type: slice
Status: open
Label: ready-for-agent
Milestone: M8
Blocked by: [68-m8-panning.md](68-m8-panning.md), [69-m8-stems.md](69-m8-stems.md), [61-m7-rsid.md](61-m7-rsid.md)

## What

Extend T0 to multi-SID merged streams and the derived v5 rule, and T2 to the multi-SID mono mixdowns.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] T0 compares the merged stream, since VICE's dump has no chip id.
- [ ] The derived v5 file's merged stream equals sidra's own stream for its v4 original.
- [ ] T2 passes on `spread-multisid.csv` with the multi-SID floors.

## Spec references

- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [spec §4.6 Corpus](../../sid-emulation/spec.md#46-corpus)
- [Multi-SID mixing and output channel layout](../../sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
