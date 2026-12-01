# Implementation language: MoonBit vs Rust vs alternatives for native + WASM artifacts

Type: research
Status: claimed
Blocked by:

## Question

Which implementation language best fits a cycle-exact C64 + SID emulator that must ship as a WASM artifact (browser/AudioWorklet and/or WASI) as well as a native CLI? Evaluate MoonBit first (wasm/wasm-gc/JS/native backends, maturity, stdlib, tooling, performance of tight integer loops, SIMD, FFI to audio/WAV, licence and ecosystem stability) against Rust (wasm32-unknown-unknown/wasi, wasm-bindgen, cpal web), and other plausible candidates (e.g. Zig, C/C++ via Emscripten, AssemblyScript, Kotlin/Wasm, Go/TinyGo, Grain). For each: per-cycle emulation throughput in WASM (benchmarks or credible proxies, existing emulators written in it), binary size, real-time audio integration in the browser, native audio output, testing/benchmark tooling, and risk. Recommend a shortlist with trade-offs.
