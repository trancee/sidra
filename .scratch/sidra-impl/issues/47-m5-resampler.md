# Build the two-stage resampler

Type: slice
Status: open
Label: ready-for-agent
Milestone: M5
Blocked by: [33-m4-milestone.md](33-m4-milestone.md)

## What

Hand-roll both stages in `sidra-player`: a fixed FIR decimator from φ2 by 8 (about 70–90 taps), then a polyphase sinc stage to the output rate.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Passband ripple and stopband rejection meet the documented design (tests).
- [ ] The output length for N cycles at a given rate is exact and deterministic.
- [ ] Output is bit-identical on native and wasm32 (hash test).
- [ ] No `rubato` or other resampler crate.

## Spec references

- [spec §3.13 Player, resampler and native audio](../../sid-emulation/spec.md#313-player-resampler-and-native-audio)
- [spec §2.4 Determinism (ADR 0002)](../../sid-emulation/spec.md#24-determinism-adr-0002)
- [Rust audio stack and resampling from the SID clock](../../sid-emulation/issues/04-rust-audio-and-resampling.md)
- [Crate layout, public API and CLI surface](../../sid-emulation/issues/09-crate-layout-and-public-api.md)
