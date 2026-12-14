# Fit the envelope pipeline around gate off and attack during release

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: [86-m5-envelope-pipeline.md](86-m5-envelope-pipeline.md)

## What

Four 6581 `SID/env_test` rows still fail in `verify t1` after issue 86: `env_test_ar_1`, `env_test_ar_2`, `env_test_ar_3` and `env_test_adra_1`. Issue 86 fitted the gate-on side (`gate_on_rate_hold` and the single decay-period cycle), but a grid search over ~6,600 pipeline settings found no delay, hold or direction tap that fixes these rows: a mechanism is missing, not a value.

## Acceptance criteria

Build test-first with the `tdd` skill (red, then green). Each criterion below is covered by a test, unless it names another check.

- [ ] The four rows pass in `cargo xtask verify` T1 on both CIAs, and no other row regresses.
- [ ] Each new pipeline value is tagged `fitted` or `documented` and cites its source.

## Notes

- Prototype and search results: branch `proto/86-envelope` (`xtask/examples/envdump.rs`, `env86/stage*.txt`). Run the grid with `KN=<knobs> BRIEF=1`.
- Wrong cells after issue 86: `adra_1` 13, `ar_1` 72, `ar_2` 74, `ar_3` 36.
- `ar_1` is the reference shifted by exactly one column (1 cycle). `ar_3` is shifted by 3 cycles along the diagonal, so its 34→33 release step happens 3 cycles later in absolute time; the gate-off moment doesn't matter there (ADSR 0000). Both tests run a long ADSR-0000 attack (`wait_for_rise`) first, so the drift builds up during the attack, the switch to decay at `$FF`, or the divider breakpoints.
- Making attack steps sample the direction from 3 cycles back (when they land) cuts `ar_1` to 24 and `ar_2` to 44, with no gate-on regressions; that finding was deferred here.
- A 1-cycle release-step delay fixes `ar_3` alone, but it moves the `sync_to_rc` zero poll and breaks every gate-on row. Separate decay and release delays changed nothing.
- `adra_1` (attack during release, exponential period > 1): the reference steps up one column earlier and shows an extra `35`/`36` column. Letting the held cycles after gate on already step as attack (bypassing the divider) made it worse.

## Progress

- Partial fix shipped (user decision `ship_partial`): an attack step keeps the direction taken at its prescaler match, so a gate off between the match and the landing still steps up. Test: `a_gate_off_after_the_attack_match_still_steps_up` (`crates/sidra-sid/tests/envelope.rs`). Wrong cells drop from 218 to 117: `ar_1` 24, `ar_2` 44, `ar_3` 36, `adra_1` 13; every `ra_*` row and `adra_2` stays exact.
- Prototype: branch `proto/96-envelope` (`xtask/examples/envdump.rs`, `env96/stage1.txt`). A joint search over attack delay {0..4} × gate-on hold {0..4} × gate-off kind hold {1..4} × gate-off rate hold {0..3} (400 combinations) finds nothing below 117; the current values are optimal.
- Remaining `ar_1` error: the reference dips (a release step) only for gate off at g = m−1, where m is the attack match. Our `sync_to_rc` itself gates off at prescaler 7 (= m−1, counter `$08`, divider period 30), so any mechanism that adds that dip moves the sync phase and every gate-on grid. Fixing it needs a new mechanism co-fitted with the gate-on values; candidates are the divider not resetting at gate off, and the release-step timing after the attack→decay switch at `$FF` (`ar_3`).

## Progress (2026-12)

- Resolved: all eight 6581 `SID/env_test` rows exact (117 → 0 wrong cells). Prototype and grids: branch `proto/96-gate-off` (`xtask/examples/env96b/NOTES.md`).
- Missing mechanism: the exponential divider adds a pipeline cycle. Decay/release steps through the divider (period > 1) land `divider_step_delay` = 3 cycles after the match and take the direction of the cycle after it; steps that bypass it (attack, or period 1) land `attack_step_delay` = 2 cycles after with the direction latched at the match. A match while frozen at zero queues nothing. `gate_off_rate_hold` 1 → 2.
- Tests (`crates/sidra-sid/tests/envelope.rs`): `a_release_step_through_the_divider_lands_one_cycle_later_than_a_bypassed_one`, `a_gate_on_landing_on_a_release_match_through_the_divider_steps_up`, `a_gate_on_landing_on_a_match_frozen_at_zero_never_wraps_to_ff`; five older timing tests updated to the new landing cycles.
