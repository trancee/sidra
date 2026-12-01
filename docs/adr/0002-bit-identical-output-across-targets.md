# Bit-identical output across native and WASM

The emulator's output for a given **SID file**, **Subtune**, settings and seed must be bit-identical on every target (native and browser WASM), so that verification golden hashes hold everywhere and a bug seen in the browser reproduces natively. This rules out wall-clock or host-dependent state, unseeded randomness, fused multiply-add contraction, and platform `libm` transcendental functions in the core; the SID analog model must use plain IEEE operations and our own approximations or tables for exp/tanh-style curves.

## Considered Options

- **Per-target tolerance**: allow small float drift and compare with tolerances everywhere. Rejected: hides real regressions and makes T0/T2 goldens target-specific.
- **Fixed-point everywhere**: guarantees determinism but makes the 6581 filter model much harder to express and tune.
