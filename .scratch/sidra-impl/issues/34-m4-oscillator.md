# Implement the SID oscillators, sync, ring modulation and basic waveforms

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M4
Blocked by: [26-m3-milestone.md](26-m3-milestone.md)

## What

Implement the integer digital voice: the 24-bit accumulator with test and hard sync, the triangle, sawtooth and pulse waveforms (pulse lags by one cycle), and ring modulation. The SID is clocked every φ2 cycle during catch-up.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `osc_rst = test ∨ (sync ∧ source MSB rising)` holds (test).
- [x] Pulse lags the accumulator by 1 cycle, and test forces pulse to `$FFF` (tests).
- [x] The 6581 saw MSB is unlatched, and the 8580's is latched (tests per model).
- [x] Catch-up clocking is output-equivalent to ticking every cycle (property test).

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)

## Notes

- `sidra-sid` exposes `Sid::new(model)`, `write`, `read` (OSC3 at `$1B`), relative `clock(cycles)` and a 12-bit `waveform(voice)`. Tests sit at these seams: `tests/oscillator.rs` and the `tests/catch_up.rs` property test.
- Sync and ring sources are the previous voice, cyclically (V1←V3, V2←V1, V3←V2). A synced voice resets in the same cycle its source's MSB rises. The exact sync-reset phase is still an open question in the research notes.
- Ring modulation XORs the triangle fold with the source MSB. The die's `¬MSB_src` is read as active-low naming. This is unverified until T1.
- Combined waveforms are a plain AND for now. Issue 35 adds neighbour-bit pull-downs, noise and the waveform-0 fade. Until then, "no waveform selected" outputs 0.
- 6581 writeback: with saw selected, a low combined bit 11 clears accumulator bit 23. The 8580 latches the MSB, so nothing is written back.
- Mutation testing on `crates/sidra-sid/src/lib.rs`: 97/97 viable mutants are caught.
