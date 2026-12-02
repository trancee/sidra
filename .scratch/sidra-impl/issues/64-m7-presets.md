# Fit and expose the Chip presets

Type: slice
Status: open
Label: ready-for-agent
Milestone: M7
Blocked by: [63-m7-8580-analog.md](63-m7-8580-analog.md)

## What

Fit the filter presets (`dark|default|bright` against `fcurve`/`frange` ≈ 0.2/0.5/0.8) and the combined presets (`weak|average|strong` against `-cww/-cwa/-cws`) for both models. Expose them in the API and CLI, with live switching at a buffer boundary.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Preset parameters are tagged `fitted` with their oracle setting.
- [ ] A non-default preset with a `placeholder` stage is hidden from the CLI (test).
- [ ] A live switch rebuilds the tables off the audio path and swaps them in at a buffer boundary, with no allocation on the audio path (test).
- [ ] Each non-default preset passes `fit --check` and a smoke render: no NaN, output within bounds, native and wasm32 hashes equal.
- [ ] `--filter` and `--combined` accept the presets per chip.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §4.4 Checks outside the gated default](../../sid-emulation/spec.md#44-checks-outside-the-gated-default)
- [spec §3.14 CLI (sidra-cli)](../../sid-emulation/spec.md#314-cli-sidra-cli)
- [Chip variation presets](../../sid-emulation/issues/22-chip-variation-presets.md)
