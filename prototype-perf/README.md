# Throwaway spike: performance budget (issue 18)

Not the real core. `core/` (`no_std` + alloc → native and wasm32 with raw C-ABI exports) does roughly the real per-cycle work at PAL φ2 (985248 Hz):

- **Host:** VIC stub (raster/cycle, badline → BA stalls CPU reads), 2 CIA stubs (timers A/B, ICR/IRQ), wired-OR IRQ, a 6502 per-cycle state machine (256-entry opcode table, one bus access per cycle, RDY stall) over 64K RAM with a PLA bank table from `$01`. It runs a small "player" program: a busy main loop plus a 50 Hz CIA IRQ that writes 5 registers per voice (3 or 9 voices).
- **SID (×1 or ×3):** catch-up clocked per 128-cycle block, and on every SID access. Digital part every cycle: 24-bit accumulators, sync/ring, noise LFSR, ADSR rate and exponential counters, combined-waveform tables (8×4096). The 6581-style analog part also runs every cycle, in `f64`: R/2R DAC tables, an inverting summer and 2 NMOS op-amp + VCR integrators, a mixer and a volume stage. All of these go through 64K-entry u16/f64 tables (about 6.4 MB per chip), followed by the board 1-pole LP and HP. When there are 3 SIDs, a block with no mid-block SID access runs them in lock-step.
- **Player:** FIR ÷8 (32 or 64 taps, Blackman) to 123156 Hz, then a 16-tap × 256-phase polyphase sinc with linear phase interpolation to 48 kHz. Output is f32.
- **Determinism:** own exp/ln/tanh/sin/sqrt for table construction, and no FMA. Rust never contracts `a*b+c` (it emits no `contract` flag), and `otool -tv` finds 0 `fmadd/fmsub/fmla` in the native aarch64 binary. wasm32 MVP has no FMA instruction (relaxed-simd is not enabled).
- **Profile:** release, `lto = true`, `codegen-units = 1`, `panic = "abort"`, toolchain pinned to 1.100.1 (the local rustup `stable` is broken).

## Run

`./measure.sh` runs the native bench, node-wasm, and headless Chrome (AudioWorklet A, saturation sweep, and main thread with CDP throttling 1/4/6×). Raw output is in `measure-output.txt`. The page is `node server.mjs` on :8064, with `?mode=worklet|main&codes=…&reps=…&secs=…`.

Config codes (`describe()` in `core/examples/bench.rs`):
- bits 0–1: number of SIDs
- bit 2: FIR64
- bits 3–7: disabled components (CPU, VIC/CIA, SID digital, SID analog, resampler)
- 256: one table set shared by all chips
- 512: **FAST** (analog stage only every 4th cycle, output held)

## Results (Apple M4 Max, Chrome 158 headless, Node 24.18)

×real time (higher is better):

| | native | node-wasm | Chrome main | Chrome worklet @real load | worklet saturates at | main 4× throttle | main 6× throttle |
|---|---|---|---|---|---|---|---|
| 1SID fir32 | 25–27 | 20.3 | 20.8 | 8.8 | ~12 reps (19× per-render) | 4.6 | 3.2 |
| 1SID fir64 | 26 | 19.7 | 20.1 | 6.2 | – | 4.8 | 3.2 |
| 3SID fir32 | 12.7 | 8.9 | 9.4 | 5.8 | ~4–6 reps | 2.3 | 1.6 |
| 3SID fir64 | 12.6 | 8.8 | 9.4 | 6.1 | – | 2.3 | 1.5 |
| 3SID shared tables | 14.0 | 10.0 | 10.8 | 4.7 | – | 2.7 | 1.7 |
| 1SID FAST | 64 | 52 | 57 | 15.7 | >32 reps | 13.6 | 9.2 |
| 3SID FAST | 28 | 21.6 | 22.6 | 8.3 | ~12 reps | 5.5 | 3.6 |

**Cost breakdown** (native ns per φ2 cycle, 1SID ≈ 39): SID analog ≈ 28 (~72%). The rest is SID digital ≈ 2.6, CPU ≈ 2–4, VIC+CIA ≈ 2, resampler ≈ 1–2 (FIR64 vs FIR32 < 2%), and loop/waveform select ≈ 3.
- **3SID:** ≈ 80 ns/cycle, of which analog ≈ 57. Without lock-step it was 127 ns (7.8×).
- **wasm:** the proportions are the same, at about 1.25–1.4× the native cost.

## Observations

- **Analog is latency-bound.** Each integrator is a loop-carried chain: f64 → index → table load → f64 → next lookup, about 100 clocks per cycle. It can't be vectorised over time.
  - Running chips in lock-step overlaps their chains, so 3 SIDs cost about 2×, not 3×.
  - Shared tables give about +10%.
  - Integer-domain indices (reSID-style) would be the next win.
- **CDP throttling doesn't reach the worklet.** `Emulation.setCPUThrottlingRate` does not throttle the AudioWorklet thread: wasm construction stays at 128 ms and headroom is unchanged at 4×. It throttles only the main thread (construction 511 ms at 4×, 795 ms at 6×). So the phone proxy is the same render loop on the throttled main thread.
- **The worklet is slow at real load.** At low duty the worklet is about 2× slower than node or the main thread (DVFS / E-core placement, also seen in issue 15). Only at saturation does it reach node speed. Real-load numbers are what a phone will see.
- **No glitch signal in headless Chrome.** `playbackStats.underrunEvents` stayed at 0 even over budget, so over-budget quanta (from the worklet's own timer) are the signal.
- **Construction:** table construction is about 30–40 ms per chip (92–128 ms for 3 table sets) in both native and wasm.
