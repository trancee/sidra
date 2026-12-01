# Implementation language: MoonBit vs Rust vs alternatives for native + WASM artifacts

Type: research
Status: resolved
Blocked by:

## Question

Which implementation language best fits a cycle-exact C64 + SID emulator that must ship as a WASM artifact (browser/AudioWorklet and/or WASI) as well as a native CLI? Evaluate MoonBit first (wasm/wasm-gc/JS/native backends, maturity, stdlib, tooling, performance of tight integer loops, SIMD, FFI to audio/WAV, licence and ecosystem stability) against Rust (wasm32-unknown-unknown/wasi, wasm-bindgen, cpal web), and other plausible candidates (e.g. Zig, C/C++ via Emscripten, AssemblyScript, Kotlin/Wasm, Go/TinyGo, Grain). For each: per-cycle emulation throughput in WASM (benchmarks or credible proxies, existing emulators written in it), binary size, real-time audio integration in the browser, native audio output, testing/benchmark tooling, and risk. Recommend a shortlist with trade-offs.

## Answer

Shortlist: **Rust** (keep as the planned language), then **MoonBit**, then **Zig**. C/C++ via Emscripten is the fallback. AssemblyScript, Kotlin/Wasm, Go/TinyGo and Grain are dropped.

Micro-benchmark: a switch-dispatched 6502-subset interpreter, 2·10⁹ emulated cycles, Apple M4 Max, node 24 / V8 13.6, wasmtime 51. Throughput relative to Rust in the same environment:
- Native: Zig 1.02×, MoonBit (C backend) 0.91×, Go 0.86× (Rust native: 3.8 G cyc/s).
- WASM in V8: AssemblyScript 1.11×, Zig 0.99×, MoonBit wasm-gc 0.87×, MoonBit linear 0.79×, C 0.77×, hand-written JS 0.75×, Go wasip1 0.19× (Rust wasm: 3.0 G cyc/s).
- WASM in wasmtime: TinyGo 0.83×, MoonBit linear-memory **0.21×** (unexplained Cranelift cliff), Go 0.33×.
- Kernel sizes: Rust/C/AS/MoonBit-gc ≈ 1 KB, MoonBit linear 4.7 KB, Zig 7.7 KB, TinyGo 297 KB, Go 2.5 MB.

Comparison:
- **Rust** (1.100) has no measured weakness. It keeps ticket 04's cpal/hound/rtrb stack: cpal has a Web Audio backend, and its AudioWorklet backend needs nightly + atomics. Targets: `wasm32-unknown-unknown` for the browser, `wasm32-wasip1` for WASI. Prior art is plentiful (rust64 MIT; zinc64 and resid-rs are GPL, so off-limits under the clean-room rule).
- **MoonBit** reached 1.0 RC on 2026-11-26 (compiler frozen; full 1.0 targeted 2027-02-18). It has wasm, wasm-gc, JS and native backends with fast compiles, but no audio libraries (native audio needs C FFI). Its compiler uses the MoonBit Public License (relaxed SSPL); generated artifacts are unrestricted. Only NES emulators exist as prior art. Worth a time-boxed spike on a real hot path (SID voice/filter step) before switching.
- **Zig** (0.17.1) matches Rust's speed, but it is pre-1.0 and changes broke our port twice. Audio would go through C libraries (miniaudio/SDL). Prior art: zig64 (MIT C64 core).
- **Emscripten** is the only toolchain with a first-party Wasm AudioWorklet API; prior art: floooh/chips (zlib) and WebSID. The cost is memory safety.

Any language can do browser audio the same way: compile a standalone wasm module exporting `render(frames)` and instantiate it inside the AudioWorkletProcessor. The other route is a Worker writing to a SharedArrayBuffer ring buffer, which needs COOP/COEP headers. WASI has no audio API, so a WASI build only does offline WAV; real-time playback needs the native build.

Full findings: branch `research/language-wasm`, file `research/language-wasm.md`

### Decision (user, 2026-12-01)

Rust is final. WASM is first-class: the same core ships as a native CLI and as a browser player (AudioWorklet); no WASI CLI target.
