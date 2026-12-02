# Implement noise and combined waveforms

Type: slice
Status: open
Label: ready-for-agent
Milestone: M4
Blocked by: [34-m4-oscillator.md](34-m4-oscillator.md)

## What

Implement the 23-bit noise LFSR with two-phase shifting and the combined waveforms (AND plus neighbor-bit pull-down, per model), including writeback into the LFSR and the 6581 accumulator MSB. The combined-waveform parameters start as `placeholder` registry entries; M5's fit sets them.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The LFSR taps, output bits, two-phase timing and test behavior match spec §3.9 (tests).
- [ ] Combined waveforms pull LFSR bits low and can lock noise at zero (test).
- [ ] The combined-waveform parameters live in the registry with provenance tags.
- [ ] Noise settle and waveform-0 fade follow the `documented` values cited from the VICE testprog READMEs.

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
- [SID measurement data](../../sid-emulation/issues/11-sid-measurement-data-sources.md)
- [Sourcing measurement-only SID parameters under the clean-room rule](../../sid-emulation/issues/12-sourcing-measurement-only-parameters.md)
