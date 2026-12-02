# Measure and set the Fast-mode T2 bound

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [57-m6-fidelity-fast.md](57-m6-fidelity-fast.md)

## What

Required M6 output. Measure Fast against reSIDfp with the T2 metrics and set its looser bound. Add the Fast sanity check of spec §4.4.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The bound is derived from measurements and committed with the data it came from.
- [ ] The Fast sanity check runs against the bound and checks the native and wasm32 hashes are equal.

## Spec references

- [spec §4.4 Checks outside the gated default](../../sid-emulation/spec.md#44-checks-outside-the-gated-default)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [Performance budget](../../sid-emulation/issues/18-performance-budget-and-headroom.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
