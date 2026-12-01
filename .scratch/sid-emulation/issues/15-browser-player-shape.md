# Browser player shape: how sidra-web runs the core inside an AudioWorklet

Type: prototype
Status: claimed
Blocked by:

## Question

How does `sidra-web` run `sidra-player` in the browser in real time: the core wasm module instantiated directly inside the AudioWorkletProcessor (rendering 128-frame quanta, with headroom on slow devices?) vs a Worker producing into a SharedArrayBuffer ring (needing COOP/COEP cross-origin isolation), how the wasm module and **System ROMs** are delivered to the worklet, how **SID files** are loaded (file picker, drag-and-drop, URL), the JS/TS API surface exposed by wasm-bindgen, and the minimum page needed to verify it? A throwaway spike measuring real-time headroom of a cycle-stepped dummy core in a worklet should inform the choice.
