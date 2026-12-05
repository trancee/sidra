# Add the board stage

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M5
Blocked by: [42-m5-dac-mixer.md](42-m5-dac-mixer.md)

## What

Add the per-chip board stage: 10 kΩ/1 nF low-pass, fitted DC-blocking high-pass (≈16 Hz), emitter follower and the 6581's 1 kΩ pull-down. The board follows the model by default and can be overridden.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Board 250407/250425 is the 6581 default, and 250469 the 8580 default; an override works (tests).
- [x] The low-pass corner is ≈16 kHz and the high-pass ≈16 Hz (frequency-response tests).
- [x] EXT IN is grounded.

## Resolution

- **Shape.** `sidra_sid::Board` is a stage separate from `Sid`. Each φ2 cycle the player calls `board.clock(sid.output())` and mixes the results (issue 48 wires it). `Sid::output()` stays the raw chip voltage.
- **Kinds.** `BoardKind::{B250407, B250425, B250469}`. `BoardKind::for_model` picks 250407 for the 6581 and 250469 for the 8580. Passing any kind to `Board::new` overrides the default.
- **Registry.** `registry::Board::of(kind)` with `entries()`. 250407 and 250425 share `BOARD_6581` until measurements tell them apart.
  - 10 kΩ / 1 nF low-pass: `Documented`.
  - 1 kΩ pull-down, 6581 boards only: `Documented`. It does not shape the signal, because the chip output is modelled as an ideal source.
  - Vbe 0.65 V and the ≈16 Hz high-pass corner: `Placeholder` until the fit.
- **Circuit, per cycle.** Exact one-pole RC low-pass, then the emitter follower (`max(v − Vbe, 0)`), then a one-pole DC-blocking high-pass. The coefficients 1 − e^(−DT/τ) are computed once at construction. DT is PAL-only, like the filter.
- **Tests.**
  - Defaults and override.
  - Gain: ≈0 dB at 1 kHz and −3 ± 0.5 dB at 16 Hz and 16 kHz for every kind.
  - A steady level settles to 0 V.
  - The follower cuts off below Vbe (a sine centred on Vbe loses 6 dB).
  - Registry provenance.
  - EXT IN routed through the filter at full resonance adds no signal.
- **Mutation testing.** Every `board.rs` mutant is caught.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
