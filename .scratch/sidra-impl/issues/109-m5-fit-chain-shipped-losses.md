# M5: fit chain reports and ships what it scored

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Issue 108's results 6 and 7 found two defects in `cargo xtask fit` (`xtask/src/fit/stage.rs`, `fit_chain` and `CHAIN`; `render`).

1. **Per-stage losses are scored on intermediate candidates.**
   - `CHAIN` runs `DacDc, Combined, Filter, DacDc, Distortion`.
   - The filter stage reports its loss and then the second `DacDc` and `Distortion` change the mixer, the volume amp, the voice levels and DC, EXT IN, and the filter amp's centre, which is tied to the mixer's reference curve.
   - The 6581 filter is level-dependent, so the shipped filter is no longer the fitted one. On issue 108's result 5, the fit's own scorer gives the shipped parameters 2.592 log_psd_db; the header reports 0.914. Main and every 103/106 variant show a gap of 0.6–1.7.
2. **A missed stage's values ship under a met stage's label.**
   - `Distortion` missed (17.05 snr_db, target 40), yet its mixer, volume-amp, EXT IN and voice-level changes reach runtime.
   - `render` records them from the final candidate as `fit:dac_dc` (Fitted), so `fitted_or` keeps them. Only the mode resistor falls back.
   - This contradicts `fitted_or`'s contract: "a missed stage's best guess never displaces a documented or placeholder value".

Evidence: the probes `proto108_tone` and `proto108_shipped_filter_loss` on `proto/106-with-103` (commits cee34fc and e5f5842), and issue 108's results 6–7.

## Acceptance

To settle in grilling. Draft:
- The `fitted.rs` header's loss for each stage is that stage's loss on the shipped parameters (`Params::of` after the fit), and `--check` compares the same thing.
- No value changed by a missed stage reaches `Params::of`.
- Red-then-green tests at the agreed seam (likely `fit_chain` plus the render/registry contract).
- Refit and T2 on main: report the shipped losses, with no tier regressing against main. Issues 108, 106 and 103 are then re-evaluated on the corrected chain.
