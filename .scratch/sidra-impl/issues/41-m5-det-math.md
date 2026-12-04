# Add deterministic math and the parameter registry

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M5
Blocked by: [33-m4-milestone.md](33-m4-milestone.md)

## What

Add our own exp/tanh-style approximations (no platform `libm`, no FMA contraction) and the const parameter registry with provenance tags in `sidra-sid`.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The approximations give bit-identical results on native and `wasm32-unknown-unknown` (hash test run on both).
- [x] A lint or test fails if `f64::exp`, `tanh`, `mul_add` or other libm calls appear in the core crates.
- [x] Every registry value has a tag from `die / measured / documented / fitted / placeholder` plus a source, enforced by a test.
- [x] Provisional values are listed by a query, so they stay visible.

## Resolution

User decisions: four functions, accuracy ≤ 1e-14 relative to std, a node-run wasm probe, both guards, and an xtask query.

- **`sidra_sid::math`**: `exp`, `ln`, `tanh` and `sqrt` in plain IEEE operations.
  - `exp` uses Cody–Waite reduction with an exact two-part ln 2 and a Taylor series to r^13, scaled in two exact halves.
  - `ln` computes 2·atanh((m−1)/(m+1)) on m ∈ [√½, √2).
  - `tanh` computes expm1(2x)/(expm1(2x)+2), with its own Taylor `expm1` for |y| < 1.
  - `sqrt` runs Newton from an exponent-halved start.
  - Host tests (`crates/sidra-sid/tests/math.rs`) check them against std at ≤ 1e-14 over dense grids and the IEEE edges. Subnormal inputs to `ln`/`sqrt` are documented as unsupported.
- **Cross-target**: `xtask/det-probe` (`sidra-det-probe`, rlib + cdylib) hashes every function over a fixed grid with FNV-1a. `xtask::determinism::wasm_hash` builds it for wasm32 and runs `det_hash()` under node's built-in WebAssembly. `xtask/tests/determinism.rs` asserts that it equals the native `hash()`.
- **Guard**: `cargo xtask check-determinism` (part of `check`) rejects `libm`/`micromath`/`num-traits` in a core crate's manifest, and `.exp(`/`f64::tanh(`/`.mul_add(`-style calls (22 methods) in core sources outside `sidra-sid/src/math.rs`. Free-function and intrinsic paths are not caught.
- **Registry**: `Params::entries()` lists every value as (name, provenance, source). A test checks every source is non-empty for both models, and the provenance type makes the tag mandatory. `cargo xtask params --provisional` lists the 9 current placeholders (`xtask::params::provisional`).
- **Mutants**: all caught, except 7 equivalent ones, each at a boundary where both branches give the same result (exp ±709.8/745.2, the `ln` mantissa `|` on disjoint bits and `m ≥ √2`, and the `tanh` saturation at 19.0 and `x ≥ 0`).

## Spec references

- [spec §2.4 Determinism (ADR 0002)](../../sid-emulation/spec.md#24-determinism-adr-0002)
- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [ADR 0002](../../../docs/adr/0002-bit-identical-output-across-targets.md)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
- [Sourcing measurement-only SID parameters under the clean-room rule](../../sid-emulation/issues/12-sourcing-measurement-only-parameters.md)
- [Spec consistency follow-ups](../../sid-emulation/issues/26-spec-consistency-follow-ups.md)
