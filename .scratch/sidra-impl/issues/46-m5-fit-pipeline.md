# Implement cargo xtask fit for the 6581

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M5
Blocked by: [40-m5-fit-targets.md](40-m5-fit-targets.md), [45-m5-fit-harness.md](45-m5-fit-harness.md), [43-m5-filter-6581.md](43-m5-filter-6581.md), [44-m5-board.md](44-m5-board.md)

## What

Implement the staged fit with argmin (Nelder–Mead/LM, fixed seeds) and the real `sidra-sid` in the loop. It writes `sidra-sid/src/params/fitted.rs` and implements `fit --check`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Stages run in order (DAC/DC, combined waveforms, filter, distortion), each freezing its parameters and using its loss.
- [x] `fitted.rs` holds exact f64 literals tagged `fitted` with source `fit:<group>`, and its header records oracle versions, harness and stimulus hashes, and the loss per group.
- [x] A stage that misses its target from [40-m5-fit-targets.md](40-m5-fit-targets.md) is written as `placeholder` and reported.
- [x] `fit --check` re-runs the fit and passes within tolerance; `fit` is cancellable (Q11).
- [x] `fitted.rs` is never hand-edited (E6).

## Notes

- The 6581 combined-waveform stage should also make `SID/wb_testsuite` (62 programs), `SID/noisewriteback/noise_writeback_test1-old` and `SID/wf12nsr` pass in `verify t1` (deferred from [38-m4-t1-sid.md](38-m4-t1-sid.md)).

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §2.6 Project rules (Constitution and AGENTS.md)](../../sid-emulation/spec.md#26-project-rules-constitution-and-agentsmd)
- [Fitting analog SID parameters black-box against reSIDfp](../../sid-emulation/issues/17-fitting-analog-parameters.md)
- [Spec review gaps](../../sid-emulation/issues/25-spec-review-gaps.md)

## Resolution

`cargo xtask fit` (release re-exec, ctrl-C cancellable) captures the 6581 stimuli at PAL and NTSC and runs four stages in order. It writes `crates/sidra-sid/src/params/fitted.rs`; `fit --check` re-runs the fit and compares the losses within 0.1. E6 is enforced by a body hash in `check-structure`.

- The oracle's ~1.2 Hz external high-pass is fitted as a comparison-only nuisance parameter. It is recorded in the header and the board keeps its documented corner.
- The registry consumes a fitted value only once its stage meets its target (`Param::fitted_or`). Missed stages keep the pre-fit values, so playback is unchanged.
- First real fit: dac_dc 14.3 dB, combined 15.3 dB, filter 3.04 log-PSD, distortion 8.8 dB. All four miss, because the model structure differs from reSIDfp. Follow-ups: [87](87-m5-fit-dac-dc-structure.md), [88](88-m5-fit-combined-structure.md), [89](89-m5-fit-filter-structure.md), [90](90-m5-fit-distortion-structure.md).
- The `verify t1` rows named in the notes move to [88](88-m5-fit-combined-structure.md).
