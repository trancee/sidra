# Implement the SID oscillators, sync, ring modulation and basic waveforms

Type: slice
Status: open
Label: ready-for-agent
Milestone: M4
Blocked by: [26-m3-milestone.md](26-m3-milestone.md)

## What

Implement the integer digital voice: the 24-bit accumulator with test and hard sync, the triangle, sawtooth and pulse waveforms (pulse lags by one cycle), and ring modulation. The SID is clocked every φ2 cycle during catch-up.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] `osc_rst = test ∨ (sync ∧ source MSB rising)` holds (test).
- [ ] Pulse lags the accumulator by 1 cycle, and test forces pulse to `$FFF` (tests).
- [ ] The 6581 saw MSB is unlatched, and the 8580's is latched (tests per model).
- [ ] Catch-up clocking is output-equivalent to ticking every cycle (property test).

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)
- [SID model architecture](../../sid-emulation/issues/07-sid-model-architecture.md)
