# Set the numeric fit-stage targets from the T2 spread

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M5
Blocked by: [33-m4-milestone.md](33-m4-milestone.md)

## What

First M5 issue. Derive a numeric target for each fit stage (DAC/DC transfer, combined waveforms, filter, 6581 distortion) from the T2 spread, and record them where `xtask fit` reads them.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Each stage has a numeric target with its derivation from `spread-*.csv` written down.
- [x] The targets are committed in a file that `xtask fit` and `fit --check` read.
- [x] The values are reviewed in the issue's resolution note.

## Resolution

Targets live in `verification/fit-targets.toml`, loaded and validated by `xtask::fit::targets` and checked per stage with `Targets::met`. Tests are in `xtask/tests/fit.rs`. Reviewed values (user decisions: the self-regression budget, one set for both models):

| Stage | Metric | Target | Derivation |
|---|---|---|---|
| `dac_dc` | `snr_db` (sample L2 residual) | ≥ 40 dB | self-regression SNR floor (spec §4.3), 26.7 dB above the 6581 spread median of 13.3 dB |
| `combined` | `snr_db` (OSC3 scan residual) | ≥ 40 dB | same floor; bit errors stay the optimizer loss. An equivalent bit-error gate would need ≤ 0.0025 %, so the first proposal of 0.5 % (≈ 17 dB) was dropped |
| `filter` | `log_psd_db` | ≤ 0.6 dB | self-regression LSD ceiling, a third of the 6581 spread p10 of 1.8 dB |
| `distortion` | `snr_db` (sample L2 residual) | ≥ 40 dB | same floor as `dac_dc`; 6581 only |

Spread (non-degenerate, n = 164) for 6581: SNR p10 4.7, median 13.3 dB; LSD p10 1.8, median 2.2 dB. The 8580 shares the targets because `spread-8580.csv` has one tune and is no tighter (SNR p10 0.8 dB, LSD p10 1.6 dB).

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §4.3 T2 metrics and per-model gates](../../sid-emulation/spec.md#43-t2-metrics-and-per-model-gates)
- [Fitting analog SID parameters black-box against reSIDfp](../../sid-emulation/issues/17-fitting-analog-parameters.md)
- [Recalibrating T2 tolerances on the files/ corpus](../../sid-emulation/issues/24-recalibrating-t2-on-files-corpus.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)
