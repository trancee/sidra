# Build the two-stage resampler

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M5
Blocked by: [33-m4-milestone.md](33-m4-milestone.md)

## What

Hand-roll both stages in `sidra-player`: a fixed FIR decimator from φ2 by 8 (about 70–90 taps), then a polyphase sinc stage to the output rate.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Passband ripple and stopband rejection meet the documented design (tests).
- [x] The output length for N cycles at a given rate is exact and deterministic.
- [x] Output is bit-identical on native and wasm32 (hash test).
- [x] No `rubato` or other resampler crate.

## Spec references

- [spec §3.13 Player, resampler and native audio](../../sid-emulation/spec.md#313-player-resampler-and-native-audio)
- [spec §2.4 Determinism (ADR 0002)](../../sid-emulation/spec.md#24-determinism-adr-0002)
- [Rust audio stack and resampling from the SID clock](../../sid-emulation/issues/04-rust-audio-and-resampling.md)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)

## Resolution

`sidra_player::Resampler::new(clock, rate)` with `push(&[f32], &mut Vec<f32>)`.

- **Stage 1:** a Kaiser-windowed sinc that keeps every eighth cycle (~75 taps at PAL).
- **Stage 2:** a polyphase Kaiser sinc with 256 linearly interpolated phases (~95 taps per phase at 48 kHz, ~185 at 44.1 kHz).
- **Design:** 96 dB rejection, flat to 20 kHz within ±0.1 dB; stage 2's stopband starts at rate − 20 kHz.
- **Timing:** an exact integer accumulator places output sample k at (k + 1)/rate minus a fixed group delay, so after N cycles exactly ⌊N·rate/clock⌋ samples exist.
- **Determinism:** coefficients use the new deterministic `sidra_sid::math::sin`. The det-probe hash covers `sin` and a resampler run on native and wasm32.
- **No resampler crates:** `check-determinism` now rejects `rubato`, `samplerate`, `soxr` and `dasp` in core crates.
- **Measured:** in-band interpolation noise is about −120 dB.
