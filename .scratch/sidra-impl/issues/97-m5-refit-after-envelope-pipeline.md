# Re-fit the parameters after the envelope pipeline change

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: [86-m5-envelope-pipeline.md](86-m5-envelope-pipeline.md)

## What

Issue 86 changed when envelope steps land. As a result, `cargo xtask fit --check` now reports `dac_dc` at 41.378 snr_db, against the 41.186 recorded in `crates/sidra-sid/src/params/fitted.rs` (tolerance 0.1). Issue 86 kept the old `fitted.rs` because a straight re-fit regresses T2.

A full `cargo xtask fit` on the issue 86 branch gave:

| Measure | Old fit | Re-fit |
| --- | --- | --- |
| dac_dc loss | 41.186 snr_db | 41.378 snr_db |
| filter loss | 0.704 log_psd_db | 0.735 log_psd_db |
| distortion loss | 19.615 snr_db | 23.552 snr_db |
| T2 median snr_db | 7.18 | 7.63 |
| T2 median lsd_db | 4.62 | 4.56 |
| T2 `Last_Ninja #3` snr_db (gate ≥ 9.22) | 9.82 | 9.09 (fails) |

Several values also moved a lot in the re-fit: one value went from 223.8 to 446.6, and the distortion `gain` in one block dropped from 4.68 to 1.52. This suggests the optimiser lands in a different basin rather than refining the old one.

## Acceptance criteria

- [ ] `cargo xtask fit --check` passes.
- [ ] `cargo xtask verify` T2 has no new failures, and no medians get worse.

## Notes

- Check whether seeding the fit from the current `fitted.rs` keeps it in the old basin.
