# Implement noise and combined waveforms

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M4
Blocked by: [34-m4-oscillator.md](34-m4-oscillator.md)

## What

Implement the 23-bit noise LFSR with two-phase shifting and the combined waveforms (AND plus neighbor-bit pull-down, per model), including writeback into the LFSR and the 6581 accumulator MSB. The combined-waveform parameters start as `placeholder` registry entries; M5's fit sets them.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The LFSR taps, output bits, two-phase timing and test behavior match spec §3.9 (tests).
- [x] Combined waveforms pull LFSR bits low and can lock noise at zero (test).
- [x] The combined-waveform parameters live in the registry with provenance tags.
- [x] Noise settle and waveform-0 fade follow the `documented` values cited from the VICE testprog READMEs.

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
- [SID measurement data](../../sid-emulation/issues/11-sid-measurement-data-sources.md)
- [Sourcing measurement-only SID parameters under the clean-room rule](../../sid-emulation/issues/12-sourcing-measurement-only-parameters.md)

## Notes

- Seams: register writes, OSC3 and `waveform`, plus `Sid::with_params(model, &Params)`, which injects registry parameters for tests now and chip presets and fitting later. Tests are in `tests/noise.rs` and `tests/combined.rs`.
- **LFSR:**
  - powers on all ones;
  - shift phase 1 (latch) runs one cycle after accumulator bit 19 rises, and phase 2 (active) the cycle after;
  - test holds phase 1 with feedback `¬bit17`, and its release runs phase 2;
  - after `noise_settle` cycles of test, the latch reads all ones.
- **Writeback:** at each phase 1 with noise selected, every tapped cell whose selector output bit is 0 is pulled low before the shift. A low pulse+noise therefore locks the noise at 0.
- **Pull-down:** a 1-bit of the AND drops when the summed weight of the surrounding 0-bits reaches `threshold`. A 0-bit `d` places away weighs `strength · falloff^(d−1)`.
  - It applies per combination: saw+tri, pulse+tri, pulse+saw, pulse+saw+tri. Noise combinations use the tri/saw/pulse subset; noise+pulse is unsampled anywhere.
  - The tables are built at construction.
  - The registry ships `placeholder` strength 0, a plain AND, until M5 fits it.
- **Waveform 0:** the output holds the last selector value for `waveform0_fade` cycles, then reads 0.
- **Registry:** `sidra_sid::registry`, holding `Provenance`, `Param<T>`, `Params`, `MOS6581` and `MOS8580`.
  - 8580 `noise_settle`: `$950000`, documented (`bitfade/delaynoise` README). The 6581 reuses that value as a placeholder.
  - `waveform0_fade`: 2,955,744 cycles (~3 s PAL), documented (`osc3-wave0` README, model not stated).
- On the 6581, pull-down of combined bit 11 also feeds the saw-MSB writeback. This interaction is modelled.
