# Implementation language for native + WASM artifacts

Ticket: `.scratch/sid-emulation/issues/10-implementation-language-for-wasm.md`. Researched 2026-12-01.

## Question

Which language best fits a cycle-exact C64 + SID emulator that must ship both as a WASM artifact (browser AudioWorklet and/or WASI) and as a native CLI? Candidates: MoonBit, Rust, Zig, C/C++ via Emscripten, AssemblyScript, Kotlin/Wasm, Go/TinyGo, Grain.

## Answer

Shortlist, in order:

1. **Rust**: the safe default. It is in the fastest group both natively and in WASM, and the `wasm32-unknown-unknown` kernel is 1 KB. The audio stack (cpal, hound, rtrb) is already decided in ticket 04. It has the most existing emulator code to learn from, but GPL ports are off-limits under the clean-room rule.
2. **MoonBit**: now a credible contender. The 1.0 RC (2026-11-26) froze the compiler. Natively it reaches ~0.9× Rust; its wasm-gc build in V8 reaches ~0.87× Rust-wasm. The risks: the compiler is under a non-OSI licence (generated artifacts are unrestricted), there are no audio libraries (native audio needs C FFI), the ecosystem is young, and its linear-memory wasm ran 4.8× slower under wasmtime (unexplained).
3. **Zig**: matches Rust's speed with tiny wasm. It is still pre-1.0, and syntax/std changes broke our port twice within minutes. Audio would go through C libraries (miniaudio, SDL).

C via Emscripten is proven (floooh/chips, WebSID) and has first-class Wasm AudioWorklets, but it gives up memory safety. Without a native story it is a fallback only. AssemblyScript is fast in WASM but has no native backend. Go (5× slower wasm, 2.5 MB), Kotlin/Wasm (Beta, GC-centric, no measured advantage) and Grain (0.7, LGPL, no ecosystem) are not recommended.

## Comparison

| Language | Backends (WASM / native) | Version / maturity | Tight-loop throughput (this bench, see below) | Kernel binary size | Browser real-time audio | Native audio / WAV | Tooling (test/bench) | Existing emulators | Licence (toolchain) | Main risks |
|---|---|---|---|---|---|---|---|---|---|---|
| **MoonBit** | wasm (linear), wasm-gc, JS; native via C backend; LLVM backend ([blog](https://www.moonbitlang.com/blog/moonbit-1-0-rc)) | moonc 1.0.0-rc1 (2026-11-26); "compiler stable, bug fixes only"; full 1.0 incl. stable core targeted 2027-02-18 ([blog](https://www.moonbitlang.com/blog/moonbit-1-0-rc)) | native 0.91× Rust; wasm-gc/V8 0.87× Rust-wasm; linear wasm/V8 0.79×; linear wasm/wasmtime **0.21×** (anomaly); JS backend 0.27× | wasm 4.7 KB, wasm-gc 1.1 KB, native 283 KB | Export `run`/`render` from a wasm module and instantiate it in the AudioWorkletGlobalScope (no JS glue needed); wasm-gc needs WasmGC (Chrome 119, Firefox 120, Safari 18.2: [features](https://webassembly.org/features/)) | No audio packages; native = C FFI to miniaudio/CoreAudio; WAV is trivial byte writing | `moon test` (snapshot/inline tests), `moon bench`, `moon fmt`, LSP, coverage, experimental `moon prove` ([docs](https://docs.moonbitlang.com/en/latest/toolchain/moon/tutorial.html)) | NES: [MoonbitNES](https://github.com/moonbit-community/MoonbitNES) (MIT), [nescope](https://github.com/cstoooo/nescope) (Apache-2.0); no C64/SID found | core, moon: Apache-2.0; **compiler: MoonBit Public License (relaxed SSPL)**; artifacts free to license ([README](https://github.com/moonbitlang/moonbit-compiler)) | Young ecosystem; non-OSI compiler; no audio libs; backend-dependent perf cliffs; few contributors know it |
| **Rust** | `wasm32-unknown-unknown`, `wasm32-wasip1/p2`, emscripten; native LLVM | rustc 1.100.1 (stable, 6-week train); wasm-bindgen 0.2.130 | **baseline** (native 3.8 G cyc/s; wasm 3.0 G cyc/s V8 and wasmtime) | wasm 1.0 KB (no_std kernel), native 396 KB | cpal `wasm-bindgen` (Web Audio) backend; cpal `audioworklet` backend needs nightly + atomics + COOP/COEP ([cpal README](https://github.com/RustAudio/cpal)); or a raw wasm export driven by a hand-written AudioWorkletProcessor | cpal 0.18.2 (CoreAudio/WASAPI/ALSA/PipeWire/JACK), hound (WAV), rtrb (ticket 04) | cargo test, criterion/divan, proptest, miri, clippy | [rust64](https://github.com/kondrak/rust64) (MIT C64), [zinc64](https://github.com/binaryfields/zinc64) (GPL-3.0), [resid-rs](https://github.com/binaryfields/resid-rs) (GPL-3.0 reSID port, **don't read**: clean-room) | MIT/Apache-2.0 | Slower iteration (compile times); `unsafe`-free shared state across the audio thread needs care |
| **Zig** | `wasm32-freestanding`, `wasm32-wasi`; native LLVM/self-hosted | 0.17.1, **pre-1.0**, breaking changes each release | native 1.02× Rust; wasm/V8 0.99×; wasmtime 0.86× | wasm 7.7 KB, native 379 KB | Raw wasm export into the AudioWorklet (same as C) | C interop to miniaudio/SDL/CoreAudio (zero-cost `@cImport`); WAV by hand | `zig test`, built-in build system; no std bench harness | [zig64](https://github.com/M64GitHub/zig64) (MIT C64 core with SID register tracing); [floooh/chipz](https://github.com/floooh/chipz) (MIT, 8-bit experiments) | MIT | Language/std churn (hit twice during this bench: `**` array init lint, `std.time` API); small ecosystem |
| **C/C++ (Emscripten)** | Emscripten (wasm + JS glue), clang `--target=wasm32`; native any compiler | emsdk 7.0.1; C17/C++23 | C via clang wasm32: V8 0.77×, wasmtime 0.81× Rust-wasm (same switch-dispatch, different codegen) | wasm 1.0 KB (no libc) | **Emscripten Wasm Audio Worklets API**: C/C++ processors, GC-free runtime ([docs](https://emscripten.org/docs/api_reference/wasm_audio_worklets.html)) | miniaudio, SDL, PortAudio; dr_wav | ctest/Catch2/GoogleTest, Google Benchmark, sanitizers | [floooh/chips](https://github.com/floooh/chips) (zlib; c64.h + m6581.h, runs in browser via Emscripten), VICE, libsidplayfp/reSIDfp (GPL, reference oracles only), [WebSID](https://github.com/wothke/websid) | MIT / NCSA (Emscripten) | Memory safety; build complexity; the closest prior art is GPL |
| **AssemblyScript** | wasm only (Binaryen); no native backend | 0.28.21; long-running 0.x | V8 1.11× Rust-wasm (fastest wasm here); wasmtime 0.95× | wasm 1.1 KB (`--runtime stub`) | Very natural: TS-like code, wasm loaded inside the worklet | **None**: "native" only by running the wasm in wasmtime/wasm2c | as-pect / custom; no first-party bench | none found for C64/SID | Apache-2.0 | No native target; limited std; must disable `abort` import for WASI hosts; slow language evolution |
| **Kotlin/Wasm** | `wasmJs` (requires WasmGC), `wasmWasi` (experimental); native via Kotlin/Native | Kotlin 2.4.21; Kotlin/Wasm is **Beta** ([docs](https://kotlinlang.org/docs/wasm-overview.html)) | not measured (Gradle/toolchain cost over the time box); JetBrains claims faster than JS, approaching JVM | not measured; runtime + stdlib typically tens to hundreds of KB | Possible, but a GC'd runtime and JS interop glue in the AudioWorklet scope are unproven | Kotlin/Native C interop or JVM `javax.sound` | kotlin.test, kotlinx-benchmark, Gradle | none found | Apache-2.0 | Beta; GC pauses in audio thread; heavyweight build; three different runtimes (JVM, Native, Wasm) |
| **Go / TinyGo** | Go: `js/wasm`, `wasip1`; TinyGo: wasip1/2, wasm-unknown | Go 1.25.1; TinyGo 0.44.0 | Go native 0.86×; **Go wasip1: 0.18× (V8 WASI), 0.33× (wasmtime)**; TinyGo: wasmtime 0.83×, node WASI 0.47× | **Go wasm 2.5 MB**; TinyGo 297 KB; Go native 2.4 MB | Go runtime + `wasm_exec.js` in the worklet scope is awkward (goroutine scheduler, glue); usually run in a Worker + SharedArrayBuffer ring | [ebitengine/oto](https://github.com/ebitengine/oto) (native + browser) | go test/bench (excellent), pprof | toys only ([go-c64](https://github.com/allender/go-c64), [retro-cs](https://github.com/blackchip-org/retro-cs)) | BSD-3 | Big/slow wasm with the gc toolchain; TinyGo needs separate testing (subset of std/reflect) |
| **Grain** | wasm only | 0.7.3 (2026-11-16), pre-1.0 | not measured | n/a | wasm export only | none | `grain test` minimal | none | **LGPL-3.0** compiler/runtime ([repo](https://github.com/grain-lang/grain)) | Niche, GC'd, no native, tiny ecosystem |

Ratios are relative to Rust in the same environment (native vs native, wasm/V8 vs Rust wasm/V8, wasmtime vs Rust wasmtime). Sizes are for the benchmark kernel only, so they show toolchain/runtime overhead, not the final emulator size.

## Micro-benchmark

### Workload

A switch-dispatched 6502-subset interpreter (LDX/LDA zp/ADC #/STA zp/EOR zp/INC zp/DEX/BNE/JMP) runs a 20-byte program on a 64 KB byte array with per-opcode cycle counting, for N = 2,000,000,000 emulated cycles. The result is checksummed (`1996647117`) so the optimiser can't delete it. Every language gets the same algorithm (byte array, `match`/`switch` dispatch, wrapping 16-bit PC). This tests what the CPU core of a cycle-exact emulator mostly does: byte loads/stores, small-integer arithmetic, an unpredictable-ish branch. It does **not** test SID filter floating point, SIMD, or GC pressure.

For scale: a PAL C64 runs at 985,248 Hz. Even the slowest entry (558 M toy cycles/s) has huge headroom. Real per-cycle work (VIC-II/CIA/SID stepping) will cost 50–200× this kernel, so ratios matter more than absolute numbers.

### Environment

Apple M4 Max, macOS 26.7.3. Node v24.18.0 (V8 13.6.233.17). wasmtime 51.0.0 (Cranelift). rustc 1.100.1. moon 0.1.20261126 / moonc v1.0.0-rc1+3c0520448. Homebrew clang 23.1.6 with rust-lld for wasm32 linking. Go 1.25.1. TinyGo 0.44.0 (LLVM 22.1.4, wasm-opt from moon's bundled binaryen v125). Zig 0.17.1. AssemblyScript 0.28.21. All toolchains were installed locally under `.tools/`; nothing system-wide.

### Results

Median of 5 runs. "self" rows time the hot call in-process after a 1M-cycle warm-up. Wall-clock rows (wasmtime `--invoke`, MoonBit native/JS, Zig native) include process start-up and compile time, (small relative to the 0.5–3 s runs).

| Case | median s | M emulated cyc/s | min–max s | checksum |
|---|---|---|---|---|
| Rust native (LLVM, aarch64) | 0.525 | 3810 | 0.518-0.565 | ok |
| Rust wasm32-unknown-unknown / V8 | 0.671 | 2981 | 0.652-0.680 | ok |
| Rust wasm / wasmtime | 0.664 | 3012 | 0.657-0.691 | ok |
| C (clang -O3) wasm32 / V8 | 0.871 | 2296 | 0.863-0.884 | ok |
| C (clang -O3) wasm32 / wasmtime | 0.820 | 2438 | 0.816-0.824 | ok |
| MoonBit native (C backend) | 0.580 | 3451 | 0.569-0.875 | ok |
| MoonBit wasm (linear) / V8 | 0.848 | 2358 | 0.826-0.883 | ok |
| MoonBit wasm (linear) / wasmtime | 3.206 | 624 | 3.183-3.223 | ok |
| MoonBit wasm-gc / V8 | 0.767 | 2608 | 0.723-0.786 | ok |
| MoonBit JS backend / node | 2.522 | 793 | 2.498-2.530 | ok |
| Go native | 0.609 | 3284 | 0.595-0.634 | ok |
| Go wasip1 / node WASI | 3.586 | 558 | 3.558-3.628 | ok |
| Go wasip1 / wasmtime | 2.010 | 995 | 1.990-2.039 | ok |
| TinyGo wasip1 / wasmtime | 0.804 | 2488 | 0.802-0.808 | ok |
| TinyGo wasip1 / node WASI | 1.415 | 1413 | 1.346-1.495 | ok |
| Zig native (ReleaseFast) | 0.515 | 3884 | 0.500-0.852 | ok |
| Zig wasm32-freestanding / V8 | 0.667 | 2999 | 0.651-0.676 | ok |
| Zig wasm / wasmtime | 0.770 | 2597 | 0.765-0.787 | ok |
| AssemblyScript -O3 / V8 | 0.604 | 3311 | 0.562-1.140 | ok |
| AssemblyScript / wasmtime | 0.698 | 2867 | 0.678-0.742 | ok |
| Hand-written JS / V8 | 0.892 | 2242 | 0.877-0.931 | ok |

An earlier run (same binaries, before Zig/AS/TinyGo were added) agreed within ~8% on every row.

### Observations

- In V8, Rust, Zig and AssemblyScript wasm run at about 0.8× native. All four "systems" languages (Rust, Zig, C, MoonBit native) land within 1.3× of each other natively. Switch-dispatch codegen (jump-table vs branch tree) explains more of the spread than the language does.
- In V8, MoonBit's wasm-gc build beats its linear-memory build (0.77 s vs 0.85 s). Under **wasmtime**, the linear-memory build runs 4.8× slower than V8 runs the same file. The module has small helper functions on the hot path; V8 probably inlines them and Cranelift doesn't. That's a hypothesis, not verified. A WASI CLI in MoonBit would therefore need profiling, or the native backend.
- The **Go** gc toolchain's wasm is 3–6× slower than Go native, and the binary is 2.5 MB. TinyGo fixes most of this under wasmtime but not under node's WASI.
- Plain JS runs at ~0.75× Rust-wasm in V8. A browser-only build would therefore not need wasm at all for this kernel. WASM pays off in predictability (no deopts, no GC) inside an AudioWorklet.

### Reproduce

```sh
# from the worktree root; toolchains under .tools/ (rustup with wasm32-unknown-unknown, moon,
# go on PATH, tinygo/, zig-aarch64-macos-0.17.1/, as/node_modules, wasmtime-v51.0.0-aarch64-macos/)
sh research/language-wasm-bench/build.sh
cd research/language-wasm-bench && python3 runall.py          # all cases
python3 runall.py MoonBit                                      # filter by case-name substring
```

Key build flags (all in `build.sh`):

- Rust: `cargo build --release` with `lto=true, codegen-units=1, panic=abort`, plus `--target wasm32-unknown-unknown --lib` (`no_std` on wasm).
- C: `clang --target=wasm32 -O3 -nostdlib -c` then `rust-lld -flavor wasm --no-entry --export=run`.
- MoonBit: `moon build --release --target {native,wasm,wasm-gc,js}`.
- Go: `go build` / `GOOS=wasip1 GOARCH=wasm go build`.
- TinyGo: `tinygo build -target=wasip1 -opt=2 -no-debug`.
- Zig: `-O ReleaseFast`, `-target wasm32-freestanding -fno-entry -rdynamic`.
- AssemblyScript: `asc -O3 --noAssert --runtime stub --use abort=`.

## Browser audio integration (all candidates)

- **Preferred pattern**: compile the emulator to a standalone wasm module with exported `render(ptr, frames)`. Instantiate it inside the `AudioWorkletProcessor` (pass the compiled `WebAssembly.Module` over `port`). Each 128-frame quantum emulates ~2,800 PAL cycles at 44.1 kHz and resamples into the output buffer. This works with no JS glue for Rust (raw exports), C/Zig (freestanding), AssemblyScript (stub runtime) and MoonBit (wasm/wasm-gc exports).
- **Alternative**: run the emulator in a Worker and feed a `SharedArrayBuffer` ring buffer read by a trivial worklet. This needs COOP/COEP headers, and is the route for runtimes that dislike the worklet scope (Go, Kotlin) or for cpal's `audioworklet` backend.
- Emscripten is the only toolchain with a first-party C API for creating worklet nodes ([Wasm Audio Worklets](https://emscripten.org/docs/api_reference/wasm_audio_worklets.html)).
- On a WASI CLI there is no standard audio API. A WASI artifact can only render WAV/raw PCM to stdout/file, and real-time playback needs the native build.

## Recommendation and trade-offs

- **Keep Rust** as the planned language. It has no measured weakness here, and it keeps every decision from ticket 04 (cpal/hound/rtrb, resampling). It also provides `wasm32-unknown-unknown` for the browser and `wasm32-wasip1` for WASI.
- If the team wants to evaluate **MoonBit**, give it a time-boxed spike that ports a real hot path (SID voice + filter step, CIA timers) and measures native, wasm-gc/V8 and wasm/wasmtime. Also check the compiler licence with whoever owns licensing. MoonBit has better ergonomics and very fast compiles, but it carries ecosystem and licensing risk and has the wasmtime cliff seen here.
- Treat **Zig** as an equal-performance alternative only if C-library audio interop matters more than stability. Wait for 1.0.
- Drop AssemblyScript, Kotlin/Wasm, Go/TinyGo and Grain for this project. C/C++ via Emscripten is the fallback if a future requirement demands the Emscripten worklet API or reuse of C prior art under compatible licences.

## Sources

- MoonBit 1.0 RC announcement: https://www.moonbitlang.com/blog/moonbit-1-0-rc
- MoonBit compiler licence: https://github.com/moonbitlang/moonbit-compiler (README, LICENSE.TXT)
- MoonBit core / moon licences: https://github.com/moonbitlang/core, https://github.com/moonbitlang/moon
- MoonBit build tool docs: https://docs.moonbitlang.com/en/latest/toolchain/moon/tutorial.html
- cpal backends and features: https://github.com/RustAudio/cpal (README; v0.18.2)
- Emscripten Wasm Audio Worklets: https://emscripten.org/docs/api_reference/wasm_audio_worklets.html
- WebAssembly feature support (WasmGC): https://webassembly.org/features/
- Kotlin/Wasm overview (Beta status): https://kotlinlang.org/docs/wasm-overview.html
- Zig releases: https://ziglang.org/download/index.json
- TinyGo releases: https://github.com/tinygo-org/tinygo/releases (v0.44.0)
- AssemblyScript: https://github.com/AssemblyScript/assemblyscript
- Grain: https://github.com/grain-lang/grain/releases (v0.7.3)
- Prior art: https://github.com/floooh/chips, https://github.com/floooh/chipz, https://github.com/M64GitHub/zig64, https://github.com/kondrak/rust64, https://github.com/binaryfields/zinc64, https://github.com/binaryfields/resid-rs, https://github.com/moonbit-community/MoonbitNES, https://github.com/cstoooo/nescope, https://github.com/wothke/websid, https://github.com/ebitengine/oto
