# Add deterministic math and the parameter registry

Type: slice
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [33-m4-milestone.md](33-m4-milestone.md)

## What

Add our own exp/tanh-style approximations (no platform `libm`, no FMA contraction) and the const parameter registry with provenance tags in `sidra-sid`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The approximations give bit-identical results on native and `wasm32-unknown-unknown` (hash test run on both).
- [ ] A lint or test fails if `f64::exp`, `tanh`, `mul_add` or other libm calls appear in the core crates.
- [ ] Every registry value has a tag from `die / measured / documented / fitted / placeholder` plus a source, enforced by a test.
- [ ] Provisional values are listed by a query, so they stay visible.

## Spec references

- [spec §2.4 Determinism (ADR 0002)](../../sid-emulation/spec.md#24-determinism-adr-0002)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [ADR 0002](../../../docs/adr/0002-bit-identical-output-across-targets.md)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
- [Sourcing measurement-only SID parameters under the clean-room rule](../../sid-emulation/issues/12-sourcing-measurement-only-parameters.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
