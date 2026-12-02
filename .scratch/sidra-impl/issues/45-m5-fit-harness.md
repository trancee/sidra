# Build the fit oracle harness and the fit stimuli

Type: slice
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [33-m4-milestone.md](33-m4-milestone.md)

## What

Build `scripts/fit-oracle/`: a C++ harness linking libsidplayfp 2.16.1's reSIDfp through its public API only, built into `.tools/`. It records cycle-aligned output plus OSC3/ENV3. Generate the fit stimuli per model and clock.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The harness uses only the public API (write, read, clock, output) and is never linked into sidra (ADR 0001).
- [ ] Stimuli cover DAC and envelope staircases, `$D418` DC steps, combined-waveform OSC3 scans, filter sweeps (FC 0–2047 × resonance 0–15) and distortion sweeps. No tune audio.
- [ ] Captures are cached in `.cache/` by content hash, and a second run reuses them.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §2.5 Clean-room rule (ADR 0001)](../../sid-emulation/spec.md#25-clean-room-rule-adr-0001)
- [Fitting analog SID parameters black-box against reSIDfp](../../sid-emulation/issues/17-fitting-analog-parameters.md)
- [ADR 0001](../../../docs/adr/0001-clean-room-sid-implementation.md)
