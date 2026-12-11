# Fit the envelope pipeline around gate off and attack during release

Type: slice
Status: open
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
