# Performance budget: real-time headroom for per-cycle SID + host emulation

Type: prototype
Status: claimed
Blocked by:

## Question

With per-cycle digital and analog SID evaluation (die-structured 6581 filter via tables, `f64`), a per-cycle CPU/VIC/CIA, and a two-stage resampler, what real-time headroom do we get natively and in browser WASM for 1SID and 3SID, and what minimum headroom does the spec require (e.g. ≥N× real time on a reference laptop; ≥2× inside an AudioWorklet on a mid-range phone)? Build a throwaway Rust spike of the hot paths (dummy CPU step + 3 voices + 6581-style table-driven SVF + ÷8 FIR), measure native and wasm32 (V8), and decide the budget and whether any fidelity/fast-mode trade-off is needed.

Also decide: does the measured wasm headroom on the slowest target device justify building the Worker + SharedArrayBuffer fallback from [Browser player shape](15-browser-player-shape.md)? The dummy-core spike on branch `prototype/browser-player` can be reused.
