# Add register writes and OSC3, ENV3, POT and open-bus reads

Type: slice
Status: resolved
Label: ready-for-agent
Milestone: M4
Blocked by: [35-m4-noise-combined.md](35-m4-noise-combined.md), [36-m4-envelope.md](36-m4-envelope.md)

## What

Wire the SID into the machine's catch-up hook. Writes and reads catch up first. Implement OSC3/ENV3, POT conversion and the open-bus fade per model.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] OSC3 returns the upper 8 bits of voice 3's waveform output, and ENV3 its envelope counter (tests).
- [x] POT converts once per 512 cycles and reads `$FF` when unconnected.
- [x] Open bus returns the last written value and fades to 0 with the per-model `documented` times.
- [x] The 8580 has no write delay; OSC3 is sampled at φ2-low and output latched at φ2-high.

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [SID measurement data](../../sid-emulation/issues/11-sid-measurement-data-sources.md)

## Notes

- Seams: `sidra_sid::Sid` registers (plus `set_pot`), tests in `crates/sidra-sid/tests/readback.rs`; and `sidra_player::SidBank`, the machine's `sidra_machine::Sid` hook, tests in `crates/sidra-player/tests/bank.rs`.
- OSC3/ENV3: covered by `oscillator.rs`, `combined.rs` and `envelope.rs` through `$1B`/`$1C`.
- Open bus (VICE testprogs `SID/busvalue` and `SID/bitfade` READMEs): writes and valid reads of `$19`–`$1C` refresh it. The whole value drops to 0 once `bus_fade` cycles pass with no refresh. The time is documented as 6581 `$1D00` and 8580R5 `$7A000`; the README's second 8580R5 run gave ~`$108000`. The README describes per-bit fading but gives no per-bit times, so the shape is not modelled.
- POT (die notes): a shared 9-bit counter at φ2. While bit 8 is clear, a pin latches the count where it crosses the threshold; an open pin latches `$FF` at count 255. That gives one conversion per 512 cycles. The power-on counter (0) and latches (`$00`) are placeholders with no measured reference.
- 8580 write delay and OSC3 phase (`SID/writedelay` README): `SidBank` catches up to the start of the access cycle. A write takes effect from that cycle, and a read sees the state before the cycle's own update (the φ2-low sample).
- `SidBank::catch_up` clocks in chunks of `0x10000` cycles. Mutation testing missed none; the 2 timeouts are mutants that make the catch-up loop infinite, so the tests still catch them.
- The `T1` runner and CLI still use `NoSid`. Issue 38 switches `T1` to `SidBank`.
