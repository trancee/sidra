# M3: PSID driver and sidra dump

Type: milestone
Status: open
Label: ready-for-agent
Milestone: M3
Blocked by: [27-m3-sidfile-header.md](27-m3-sidfile-header.md), [28-m3-sidfile-v5.md](28-m3-sidfile-v5.md), [29-m3-psid-driver.md](29-m3-psid-driver.md), [30-m3-tune-loading.md](30-m3-tune-loading.md), [31-m3-dump.md](31-m3-dump.md), [32-m3-t0-harness.md](32-m3-t0-harness.md)

## What

Milestone issue for M3. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [ ] T0: the SID-write stream of every sampled subtune (at most 20 per tune) of every single-SID PSID in the corpus matches `vsid -sounddev dump` for 60 s, apart from the entries in `verification/t0-exemptions.toml`.

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.6 SID file parsing (sidra-sidfile), including v5](../../sid-emulation/spec.md#36-sid-file-parsing-sidra-sidfile-including-v5)
- [spec §3.7 PSID driver](../../sid-emulation/spec.md#37-psid-driver)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
