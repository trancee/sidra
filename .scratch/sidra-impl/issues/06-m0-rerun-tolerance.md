# Reproduce the T2 spread baselines and record the rerun tolerance

Type: slice
Status: open
Label: ready-for-agent
Milestone: M0
Blocked by: [04-m0-oracles-toml.md](04-m0-oracles-toml.md), [05-m0-vice-testprogs.md](05-m0-vice-testprogs.md)

## What

Using `scripts/t2-calibrate/`, rerun the installed oracles 3 times and recompute `spread-6581.csv`, `spread-8580.csv` and `spread-multisid.csv`. Derive the tolerance as twice the largest rerun-to-rerun delta per metric, commit it as a recorded M0 output, and check that the committed rows are within it.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] One command reruns the oracles 3 times and recomputes all three spread files.
- [ ] The tolerance (2 × the largest rerun-to-rerun delta) is written to a committed file, together with the machine and oracle versions.
- [ ] The check passes on the committed `spread-*.csv` and fails when a committed row is perturbed beyond the tolerance (test).
- [ ] The check is cancellable (Q11).

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [Calibrating T2 audio tolerances against the reference oracles](../../sid-emulation/issues/13-calibrating-t2-audio-tolerances.md)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
- ../../../scripts/t2-calibrate/README.md
