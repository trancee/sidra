# Build the 6581 DAC tables, mixer and volume

Type: slice
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [41-m5-det-math.md](41-m5-det-math.md)

## What

Build the per-model waveform and envelope DAC tables from the die R/2R ratios (6581 ≈ R/2.02R, non-monotonic, +5 V leakage), once per chip at construction. Add the mixer and the `$D418` volume, evaluated every cycle at `Fidelity::Full`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] DAC tables are built from registry values with `die` tags and are non-monotonic where the ratio says so (tests).
- [ ] Tables are built at construction, never on the per-cycle path.
- [ ] Analog state is `f64` and output `f32`.
- [ ] The DAC zero level matches the cited `zerolevel` value.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
- [SID measurement data](../../sid-emulation/issues/11-sid-measurement-data-sources.md)
- [Sourcing measurement-only SID parameters under the clean-room rule](../../sid-emulation/issues/12-sourcing-measurement-only-parameters.md)
