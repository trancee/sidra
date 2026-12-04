# M4: SID digital part

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M4
Blocked by: [34-m4-oscillator.md](34-m4-oscillator.md), [35-m4-noise-combined.md](35-m4-noise-combined.md), [36-m4-envelope.md](36-m4-envelope.md), [37-m4-readback.md](37-m4-readback.md), [38-m4-t1-sid.md](38-m4-t1-sid.md)

## What

Milestone issue for M4. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] T1: the VICE SID exitcode testprogs pass for the 6581, apart from the excluded entries in `verification/suites.toml`.
  - By user decision, the env_test rows in [86-m5-envelope-pipeline.md](86-m5-envelope-pipeline.md) and the combined-waveform rows (`wb_testsuite`, `noise_writeback_test1-old`, `wf12nsr`) are deferred to M5; see [38-m4-t1-sid.md](38-m4-t1-sid.md).
- [ ] Every in-scope exemption has the user's explicit approval.

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
