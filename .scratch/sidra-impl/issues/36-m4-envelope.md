# Implement the ADSR envelope generator

Type: slice
Status: open
Label: ready-for-agent
Milestone: M4
Blocked by: [34-m4-oscillator.md](34-m4-oscillator.md)

## What

Implement the 15-bit rate prescaler with its LUT, the 5-bit exponential divider, sustain and the counter edge cases, including the ADSR delay bug.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Rate periods 9…31251 and the exponential breakpoints `$FF/$5D/$36/$1A/$0E/$06/$00` match the spec (table tests).
- [ ] Not resetting the prescaler on a rate change reproduces the ADSR delay bug (test).
- [ ] Sustain compares both nibbles; the first attack or decay cycle uses the wrong rate; the counter freezes at `$00` and a quick gate on/off at `$00` wraps to `$FF` (tests).

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)
