# Implement the ADSR envelope generator

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M4
Blocked by: [34-m4-oscillator.md](34-m4-oscillator.md)

## What

Implement the 15-bit rate prescaler with its LUT, the 5-bit exponential divider, sustain and the counter edge cases, including the ADSR delay bug.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] Rate periods 9…31251 and the exponential breakpoints `$FF/$5D/$36/$1A/$0E/$06/$00` match the spec (table tests).
- [x] Not resetting the prescaler on a rate change reproduces the ADSR delay bug (test).
- [x] Sustain compares both nibbles; the first attack or decay cycle uses the wrong rate; the counter freezes at `$00` and a quick gate on/off at `$00` wraps to `$FF` (tests).

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)

## Notes

- Seams: registers, ENV3 (`$1C`) and `Sid::envelope(voice)`; tests in `crates/sidra-sid/tests/envelope.rs`.
- The prescaler and exponential divider are modelled by sequence position (mod 32767 and mod 31). A match resets them to 0, and a rate change does not, which reproduces the delay bug (a switch to rate 0 after 1000 cycles of rate $F ticks only at cycle 32776).
- The exponential divider is latched at breakpoints in either direction. Attack through `$5D` leaves ÷2, so the first release step from `$60` takes 18 cycles.
- Die pipeline: the rate select uses the state from 1 cycle ago and the count direction from 2 cycles ago. The first gate-on cycle therefore runs at the old rate and direction.
- The sustain comparator tests equality against `nibble × $11`. A level lowered during sustain is followed down. A level raised above the counter never matches, so decay continues to `$00` (it does not count back up).
- Not modelled: the one-cycle counter bit inversion when the direction changes (`cnt_clk_inv`). It is not in the acceptance criteria and has no measured reference yet.
- `catch_up.rs` now compares all three envelopes and every read-only register.
