# Finish the 8580 digital differences and its T1 SID tests

Type: slice
Status: open
Label: ready-for-agent
Milestone: M7
Blocked by: [39-m5-milestone.md](39-m5-milestone.md)

## What

Check and complete the 8580-specific digital behavior (latched saw MSB, combined-waveform model, open-bus fade, no write delay) and run the SID testprogs for the 8580.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] Every 8580 SID exitcode test passes in T1, apart from the `suites.toml` exclusions.
- [ ] Per-model differences are covered by unit tests.

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [SID chip internals](../../sid-emulation/issues/01-sid-chip-internals.md)
- [SID measurement data](../../sid-emulation/issues/11-sid-measurement-data-sources.md)
