# Add register writes and OSC3, ENV3, POT and open-bus reads

Type: slice
Status: open
Label: ready-for-agent
Milestone: M4
Blocked by: [35-m4-noise-combined.md](35-m4-noise-combined.md), [36-m4-envelope.md](36-m4-envelope.md)

## What

Wire the SID into the machine's catch-up hook. Writes and reads catch up first. Implement OSC3/ENV3, POT conversion and the open-bus fade per model.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] OSC3 returns the upper 8 bits of voice 3's waveform output, and ENV3 its envelope counter (tests).
- [ ] POT converts once per 512 cycles and reads `$FF` when unconnected.
- [ ] Open bus returns the last written value and fades to 0 with the per-model `documented` times.
- [ ] The 8580 has no write delay; OSC3 is sampled at φ2-low and output latched at φ2-high.

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §2.3 Clocking, signals and time base](../../sid-emulation/spec.md#23-clocking-signals-and-time-base)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)
- [Emulation scheduling architecture](../../sid-emulation/issues/06-emulation-scheduling-architecture.md)
- [SID measurement data](../../sid-emulation/issues/11-sid-measurement-data-sources.md)
