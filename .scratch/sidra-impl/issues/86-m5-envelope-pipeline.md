# Fit the envelope pipeline to the remaining env_test rows

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [45-m5-fit-harness.md](45-m5-fit-harness.md)

## What

Five 6581 `SID/env_test` rows still fail in `verify t1`: `env_test_ra_0100`, `env_test_ar_1`, `env_test_ar_2`, `env_test_ar_3` and `env_test_adra_1`. Issue 38 fitted a 2-cycle attack-step delay (`attack_step_delay`), which passes `ra_0000` and `adra_2`. No coherent model of the rate, direction and step pipeline was found for the rest. The `ra_0100` README describes a single cycle at the decay rate at gate on (release → decay → attack); modelling that as a 1-cycle-late direction made things worse. Record ENV3 black-box with the fit harness and derive the pipeline from it.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The five rows pass in `cargo xtask verify` T1 on both CIAs, and no other row regresses.
- [ ] Each pipeline value is tagged `fitted` or `documented` and cites its source.

## Notes

- Grid mechanics (`common.s`): `sync_to_rc` reads ENV3 nine times 4 cycles apart, then gate off and a 7-cycle poll until ENV3 = 0. The grid is column `tv` 15..0 by reads 4–15 cycles after gate on. The reference sits at screen `$0466` and the measured values at `$0452`, 40-column stride.
- The triage prototypes are on the branch `prototype/m4-t1-sid-triage`.

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)
