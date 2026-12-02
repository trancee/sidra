# Add the board stage

Type: slice
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [42-m5-dac-mixer.md](42-m5-dac-mixer.md)

## What

Add the per-chip board stage: 10 kΩ/1 nF low-pass, fitted DC-blocking high-pass (≈16 Hz), emitter follower and the 6581's 1 kΩ pull-down. The board follows the model by default and can be overridden.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Board 250407/250425 is the 6581 default, and 250469 the 8580 default; an override works (tests).
- [ ] The low-pass corner is ≈16 kHz and the high-pass ≈16 Hz (frequency-response tests).
- [ ] EXT IN is grounded.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
