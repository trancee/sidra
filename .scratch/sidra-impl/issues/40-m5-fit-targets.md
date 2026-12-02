# Set the numeric fit-stage targets from the T2 spread

Type: slice
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [33-m4-milestone.md](33-m4-milestone.md)

## What

First M5 issue. Derive a numeric target for each fit stage (DAC/DC transfer, combined waveforms, filter, 6581 distortion) from the T2 spread, and record them where `xtask fit` reads them.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Each stage has a numeric target with its derivation from `spread-*.csv` written down.
- [ ] The targets are committed in a file that `xtask fit` and `fit --check` read.
- [ ] The values are reviewed in the issue's resolution note.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [Fitting analog SID parameters black-box against reSIDfp](../../sid-emulation/issues/17-fitting-analog-parameters.md)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
