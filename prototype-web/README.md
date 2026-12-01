# Throwaway spike: browser player shape (issue 15)

Dummy cycle-stepped core (`core/`, `no_std` + alloc → wasm32 with raw C-ABI exports) driven two ways:

- **A** `?variant=A`: wasm instantiated inside the AudioWorkletProcessor (bytes via `port.postMessage`), 128-frame quanta.
- **B** `?variant=B`: Worker renders into a SharedArrayBuffer ring (Atomics indices), worklet only copies. Needs COOP/COEP.

Run: `./serve.sh` (build + static server with COOP/COEP on :8064). Measure: `./measure.sh` (native, node-wasm, headless Chrome A/B).

## Results (M4 Max, Chrome 158 headless, Node 24)

Cost knob = × per-cycle work (cost 1 = 1 CPU step + 1 SID step per φ2 cycle at 985248 Hz). Budget 2.667 ms / quantum.

| target | ~ms per quantum per cost unit | headroom @ cost 1 | breaks at |
|---|---|---|---|
| native | 0.025 | ~100× | – |
| node wasm | 0.040 | ~56× | – |
| Chrome A (worklet) | 0.037–0.041 | ~65× extrapolated (measured 17–23× at cost 1: low-load DVFS/E-core) | glitches from cost ≈ 64 (playbackStats underruns) |
| Chrome B (worker) | 0.037 | same | ring underruns from cost ≈ 72 |

## Observations
- AudioWorkletGlobalScope (Chrome 158) has no `performance`, `TextDecoder` or `fetch`: A's timings use `Date.now()` (1 ms resolution, mean is OK statistically, p99/max are not); wasm-bindgen glue would need polyfills → raw exports or `--target no-modules` + a TextDecoder shim.
- Async `WebAssembly.instantiate` in the worklet works; output silence until ready.
- A's over-budget quanta show up in `AudioContext.playbackStats.underrunEvents`; B's underruns are only visible app-side (worklet keeps emitting silence).
- B needs cross-origin isolation: every subresource needs CORP/CORS, cross-origin `.sid` URL fetches need CORS + CORP, embedding in third-party pages is hard.
