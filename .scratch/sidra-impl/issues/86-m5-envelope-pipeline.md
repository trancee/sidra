# Fit the envelope pipeline to the remaining env_test rows

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: [45-m5-fit-harness.md](45-m5-fit-harness.md)

## What

Five 6581 `SID/env_test` rows still fail in `verify t1`: `env_test_ra_0100`, `env_test_ar_1`, `env_test_ar_2`, `env_test_ar_3` and `env_test_adra_1`. Issue 38 fitted a 2-cycle attack-step delay (`attack_step_delay`), which passes `ra_0000` and `adra_2`. No coherent model of the rate, direction and step pipeline was found for the rest. The `ra_0100` README describes a single cycle at the decay rate at gate on (release → decay → attack); modelling that as a 1-cycle-late direction made things worse. Record ENV3 black-box with the fit harness and derive the pipeline from it.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [x] `env_test_ra_0100` passes in `cargo xtask verify` T1 on both CIAs, and no other row regresses. The other four rows moved to [96](96-m5-envelope-gate-off-pipeline.md) (scope split, user decision).
- [x] Each pipeline value is tagged `fitted` or `documented` and cites its source.

## Notes

- Grid mechanics (`common.s`): `sync_to_rc` reads ENV3 nine times 4 cycles apart, then gate off and a 7-cycle poll until ENV3 = 0. The grid is column `tv` 15..0 by reads 4–15 cycles after gate on. The reference sits at screen `$0466` and the measured values at `$0452`, 40-column stride.
- The triage prototypes are on the branch `prototype/m4-t1-sid-triage`.

## Spec references

- [spec §3.9 SID digital part (sidra-sid)](../../sid-emulation/spec.md#39-sid-digital-part-sidra-sid)
- [spec §4.1 Tiers](../../sid-emulation/spec.md#41-tiers)

## Outcome

A black-box grid search over parametrized pipelines (prototype on `proto/86-envelope`) settled the gate-on side:

- For 2 cycles after gate on, the rate before the edge still selects the prescaler period and the step kind (`gate_on_rate_hold` = 2, `fitted`). Gate off keeps its 1-cycle hold (`gate_off_rate_hold` = 1, `fitted`, from issue 38).
- The next cycle compares against the decay period but steps as attack: the README's "single cycle at decay rate". An attack match due then is missed for a whole prescaler wrap.
- Decay and release steps, and the thaw of a frozen `$00`, see the direction 1 cycle late (previously 2).

`ra_0100` and the bonus `ra_ff00` now pass, as do `ra_0000` and `adra_2`. `adra_1` and `ar_1`–`ar_3` are unchanged; no setting fixed them, so they moved to issue 96 with the search findings.

The change moves the `dac_dc` fit loss by 0.19 dB, so `fit --check` no longer matches `fitted.rs`. A re-fit regressed T2 `Last_Ninja #3`, so `fitted.rs` is unchanged here and the re-fit is issue 97.
