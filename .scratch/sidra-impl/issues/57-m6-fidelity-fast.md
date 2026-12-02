# Implement Fidelity::Fast

Type: slice
Status: open
Label: ready-for-agent
Milestone: M6
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Evaluate the analog stage every 4th cycle when `Fidelity::Fast` is selected explicitly. Add `--fidelity` and the `f` key.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Fast is never selected automatically.
- [ ] Fast output is bit-identical on native and wasm32 (hash test).
- [ ] Full remains the default and the only setting T0–T2 verify.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §2.4 Determinism (ADR 0002)](../../sid-emulation/spec.md#24-determinism-adr-0002)
- [Performance budget](../../sid-emulation/issues/18-performance-budget-and-headroom.md)
