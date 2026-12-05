# Build the fit oracle harness and the fit stimuli

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M5
Blocked by: [33-m4-milestone.md](33-m4-milestone.md)

## What

Build `scripts/fit-oracle/`: a C++ harness linking libsidplayfp 2.16.1's reSIDfp through its public API only, built into `.tools/`. It records cycle-aligned output plus OSC3/ENV3. Generate the fit stimuli per model and clock.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] The harness uses only the public API (write, read, clock, output) and is never linked into sidra (ADR 0001).
- [x] Stimuli cover DAC and envelope staircases, `$D418` DC steps, combined-waveform OSC3 scans, filter sweeps (FC 0–2047 × resonance 0–15) and distortion sweeps. No tune audio.
- [x] Captures are cached in `.cache/` by content hash, and a second run reuses them.

## Spec references

- [spec §3.10 SID analog part, fitted parameters, Chip presets and Fidelity](../../sid-emulation/spec.md#310-sid-analog-part-fitted-parameters-chip-presets-and-fidelity)
- [spec §2.5 Clean-room rule (ADR 0001)](../../sid-emulation/spec.md#25-clean-room-rule-adr-0001)
- [Fitting analog SID parameters black-box against reSIDfp](../../sid-emulation/issues/17-fitting-analog-parameters.md)
- [ADR 0001](../../../docs/adr/0001-clean-room-sid-implementation.md)

## Resolution

- `scripts/fit-oracle/fit-oracle.cpp` and `build.sh` build `.tools/fit-oracle/fit-oracle` against the pinned libsidplayfp 2.16.1 `libresidfp.a`. It uses only `SID.h` and `siddefs-fp.h` public declarations (ADR 0001 amendment). Settings match T2: 6581 curve and range 0.5, 8580 curve 0.5, combined waveforms AVERAGE, filter on, and DECIMATE at sampling rate = clock, giving one sample per cycle. Protocol: stdin `w rr vv` and `c n`; output per cycle is an i16 LE sample, then OSC3, then ENV3.
- **Determinism finding:** with its worker threads running concurrently, the oracle's output differed run to run by a few LSB. The harness interposes `pthread_create` and runs each thread body inline, which makes captures reproducible. This was verified at full size: 20 captures (156 MB), wiped and recaptured, hashed identical.
- `xtask::fit::{stimuli, capture, capture_all}` and `cargo xtask fit-capture`: five groups (dac, dc, combined, filter, distortion) × both models × PAL/NTSC. The cache is `.cache/fit-oracle/<sha256>.bin`, keyed on the harness binary, model, clock and stimulus text. A cold run takes about 9 s; a cached run takes about 3 s.
- `check-structure` guards the harness includes and rejects any oracle reference under `crates/`.
- Tests: `xtask/tests/capture.rs` (stimulus coverage, cache reuse and invalidation, rejection of short output, and real-oracle determinism, skipped when the harness isn't built) and `xtask/tests/structure.rs`.
