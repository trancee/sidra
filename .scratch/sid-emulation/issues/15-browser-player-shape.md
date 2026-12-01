# Browser player shape: how sidra-web runs the core inside an AudioWorklet

Type: prototype
Status: resolved
Blocked by:

## Question

How does `sidra-web` run `sidra-player` in the browser in real time: the core wasm module instantiated directly inside the AudioWorkletProcessor (rendering 128-frame quanta, with headroom on slow devices?) vs a Worker producing into a SharedArrayBuffer ring (needing COOP/COEP cross-origin isolation), how the wasm module and **System ROMs** are delivered to the worklet, how **SID files** are loaded (file picker, drag-and-drop, URL), the JS/TS API surface exposed by wasm-bindgen, and the minimum page needed to verify it? A throwaway spike measuring real-time headroom of a cycle-stepped dummy core in a worklet should inform the choice.

## Answer

The spike is on branch `prototype/browser-player` (`prototype-web/serve.sh`, `measure.sh`). It used a dummy core doing roughly the real core's per-cycle work, with a "cost" setting that multiplies the work per cycle:
- **Headroom:** about 100× real time native, about 56× in node-wasm, and about 65× in headless Chrome (extrapolated from cost per unit).
- **Saturation:** A started glitching at cost ≈64 and B ran dry at ≈72.
- **B's drawback:** it needs COOP/COEP headers.
- **Worklet limits:** Chrome's worklet has no `TextDecoder`, `fetch` or `performance`.

Decided with the user:
1. **Shape:** A only. `sidra-player` wasm is instantiated directly in the AudioWorkletProcessor (bytes sent over the port, instantiated asynchronously) and renders 128-frame quanta. B (Worker plus SharedArrayBuffer ring) is a documented fallback, built only if the performance budget prototype shows slow devices can't keep up.
2. **Bindings:** the worklet uses plain C-ABI wasm exports (render into a buffer in wasm memory), with no wasm-bindgen glue. The `sidra-web` main-thread wrapper, built with wasm-bindgen and TypeScript, owns the public API and talks to the worklet over its message port.
3. **Scriptable API, GUI optional:** the page exposes `window.sidra` with `load(url | bytes, subtune)`, `play()`, `pause()`, `stop()`, `setSubtune(n)` and `state()`. It can be driven from the DevTools console or by automation (Playwright) with no GUI. The GUI is just one client of this API.
4. **Loading:** file picker, drag-and-drop, and `?sid=<url>` (CORS required). System ROMs are picked once and cached in IndexedDB, as decided in issue 09.
5. **Minimum page:** one static page with tune info, subtune selector, transport controls, and a headroom/underrun readout (cost shown only in debug builds). `cargo xtask verify` runs a headless Chrome smoke test through `window.sidra`.
6. **Browsers:** current Chrome, Firefox and Safari are supported. CI automates Chrome only; Firefox and Safari are checked by hand before release.

Note: this machine's rustup `stable` toolchain is broken, so the spike used a separate 1.100.1 toolchain.
