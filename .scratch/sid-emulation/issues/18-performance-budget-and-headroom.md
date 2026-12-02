# Performance budget: real-time headroom for per-cycle SID + host emulation

Type: prototype
Status: resolved
Blocked by:

## Question

With per-cycle digital and analog SID evaluation (die-structured 6581 filter via tables, `f64`), a per-cycle CPU/VIC/CIA, and a two-stage resampler, what real-time headroom do we get natively and in browser WASM for 1SID and 3SID, and what minimum headroom does the spec require (e.g. ≥N× real time on a reference laptop; ≥2× inside an AudioWorklet on a mid-range phone)? Build a throwaway Rust spike of the hot paths (dummy CPU step + 3 voices + 6581-style table-driven SVF + ÷8 FIR), measure native and wasm32 (V8), and decide the budget and whether any fidelity/fast-mode trade-off is needed.

Also decide: does the measured wasm headroom on the slowest target device justify building the Worker + SharedArrayBuffer fallback from [Browser player shape](15-browser-player-shape.md)? The dummy-core spike on branch `prototype/browser-player` can be reused.

## Answer

The spike is on branch `prototype/perf-budget` (`prototype-perf/measure.sh`; results in its `README.md` and `measure-output.txt`). It measured × real time on an Apple M4 Max:

| Setup | Native | node-wasm | Chrome | AudioWorklet | 6× throttle (phone proxy) |
|---|---|---|---|---|---|
| 1 SID | 26 | 20 | 21 | 6–9 | 3.2 |
| 3 SIDs | 13 | 9 | 9.4 | 6 | 1.5 |

- **Fast mode** (analog stage every 4th cycle): 3 SIDs reach 3.6× on the phone proxy.
- **Cost breakdown:** the SID analog stage is about 72% of the per-cycle cost; the FIR tap count is negligible. wasm costs about 1.3× native.
- **FMA:** none found.
- **Measurement caveat:** CDP throttling doesn't reach the worklet thread, so the throttled main thread was used as the proxy.

Decided with the user:
1. **Budget:** native ≥20× for 1 SID and ≥10× for 3 SIDs on the reference laptop. In the browser AudioWorklet, ≥2× on average with p99 below the 128-frame quantum on the slowest target. The slowest target is defined as a 6× CPU-throttle proxy of the reference laptop.
2. **Worker+SAB fallback:** dropped for good. It doesn't add CPU headroom.
3. **Fidelity setting:** `Fidelity::{Full, Fast}` is selected explicitly; Fast evaluates the analog stage every 4th cycle. Full is the default and the only setting T0–T2 verify. Fast is bit-identical across targets (ADR 0002 applies per setting) and has one sanity check against a looser T2 bound.
4. **Browser:** it suggests Fast, with a one-click toggle, when it measures underruns, and never switches on its own.
5. **Required optimizations:** lock-step multi-SID clocking, analog tables shared per model and preset, and table building off the audio path. An integer-index filter is noted as a later optimization.
