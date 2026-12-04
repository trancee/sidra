# M3: PSID driver and sidra dump

Type: milestone
Status: resolved
Label: ready-for-agent
Milestone: M3
Blocked by: [27-m3-sidfile-header.md](27-m3-sidfile-header.md), [28-m3-sidfile-v5.md](28-m3-sidfile-v5.md), [29-m3-psid-driver.md](29-m3-psid-driver.md), [30-m3-tune-loading.md](30-m3-tune-loading.md), [31-m3-dump.md](31-m3-dump.md), [32-m3-t0-harness.md](32-m3-t0-harness.md)

## What

Milestone issue for M3. It closes when its gate passes.

## Acceptance criteria

Closed by its gate (spec §5). Gate:

- [x] T0: the SID-write stream of every sampled subtune (at most 20 per tune) of every single-SID PSID in the corpus matches `vsid -sounddev dump` for 60 s, apart from the entries in `verification/t0-exemptions.toml`.

## Resolution

The gate passed on `main` at `be3cb87` (2026-12-04). Slices 27–32 and 85 are all resolved.

- **T0:** `cargo xtask verify t0` exits 0. 133 sampled subtunes of the single-SID PSIDs match `vsid -sounddev dump` for 60 s, up to one constant offset per subtune.
- **Exemptions:** the other 21 (Green_Beret #1, Last_Ninja #1/2/3/5/6/8/11, Last_Ninja_2 #1/4/10, RoboCop_3 #2/14, Wizball #2–9) are `[[exemption]]`s from their first divergent write, citing spec §3.1 (writes and interrupts under BA). There, `vsid`'s CPU core differs from hardware, and `x64sc` and the `irqdma` dumps agree with sidra. The user chose to exempt them after the triage in issue 85. No `[[known]]` entries remain.
- **Wiring:** `cargo xtask check` and `cargo xtask quality` pass.

## Spec references

- [spec §5 Milestones](../../sid-emulation/spec.md#5-milestones)
- [spec §3.6 SID file parsing (sidra-sidfile), including v5](../../sid-emulation/spec.md#36-sid-file-parsing-sidra-sidfile-including-v5)
- [spec §3.7 PSID driver](../../sid-emulation/spec.md#37-psid-driver)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
- [Spec-to-tickets slicing](../../sid-emulation/issues/23-spec-to-tickets-slicing.md)
