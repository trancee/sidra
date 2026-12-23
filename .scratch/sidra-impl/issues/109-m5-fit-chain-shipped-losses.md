# M5: fit chain reports and ships what it scored

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Issue 108's results 6 and 7 found a defect in `cargo xtask fit` (`xtask/src/fit/stage.rs`, `fit_chain` and `CHAIN`; `render`).

1. **Per-stage losses are scored on intermediate candidates.**
   - `CHAIN` runs `DacDc, Combined, Filter, DacDc, Distortion`.
   - The filter stage reports its loss and then the second `DacDc` and `Distortion` change the mixer, the volume amp, the voice levels and DC, EXT IN, and the filter amp's centre, which is tied to the mixer's reference curve.
   - The 6581 filter is level-dependent, so the shipped filter is no longer the fitted one. On issue 108's result 5, the fit's own scorer gives the shipped parameters 2.592 log_psd_db; the header reports 0.914. Main and every 103/106 variant show a gap of 0.6–1.7.
2. **The levels re-fit undoes the filter fit.**
   - `CHAIN` re-runs `DacDc` after `Filter` so that the levels and the voice DC hold at the range the filter stage fitted. `render` then ships that pass's mixer, volume amp, EXT IN and voice levels, because `Distortion` missed.
   - Nothing re-fits the filter against those levels, and nothing re-scores it.

Evidence: the probes `proto108_tone` and `proto108_shipped_filter_loss` on `proto/106-with-103` (commits cee34fc and e5f5842), and issue 108's results 6–7.

## Acceptance

To settle in grilling. Draft:
- The `fitted.rs` header's loss for each stage is that stage's loss on the shipped parameters (`Params::of` after the fit), and `--check` compares the same thing.
- The shipped filter loss is not degraded by later stages (for example, the chain alternates `Filter` and `DacDc` until the shipped losses settle, or fits them jointly).
- Red-then-green tests at the agreed seam (likely `fit_chain` plus the render/registry contract).
- Refit and T2 on main: report the shipped losses, with no tier regressing against main. Issues 108, 106 and 103 are then re-evaluated on the corrected chain.

## Grilling round 1

- **Q1 (yes):** at the end of the chain, re-score every stage on the shipped parameters. The header, the met/missed verdicts, the Fitted/Placeholder labels and `--check` all use those shipped losses, so a stage can flip to missed.
- **Q2 (diagnose):** before choosing a remedy, run one diagnostic fit on main. It logs the filter loss after every chain stage and tries variants of the second `DacDc` on the post-`Filter` candidate:
  - (a) as is;
  - (b) voice DC and output gain only, with the amps held;
  - (c) skipped.
- **Q3 (yes):** base the work on main; 108, 106 and 103 are re-evaluated afterwards.
- **Q4 (yes):** the seam for Q1 is a public `shipped_losses(candidate, references) -> [f64; 4]`, used by `run` and `--check`. It is tested red-then-green with small synthetic references.

## Result 1: chain diagnostic (Q2)

`diagnose_chain` on `proto/109-chain-diag` (commit 1358173, log in `prototype/109-chain-diag/diag109.log`) runs main's chain up to `Filter`, then three variants of the second `DacDc`. It reproduces main exactly: filter 0.902, then dac_dc 41.283 and voice DC 0x5EC.

| candidate | dac_dc snr_db (target 40) | filter log_psd_db (target 0.6) |
|---|---|---|
| after the first `DacDc` | 40.685 | 22.124 |
| after `Filter` = (c), second `DacDc` skipped | 28.031 | **0.902** |
| (b) voice DC, high-pass and gain only | 30.237 (voice DC wanders to 0x15F) | 0.992 |
| (a) second `DacDc` as is (main ships this) | **41.283** | 1.537 |

Findings:
- **The stages conflict through the voice range.** `Filter` raises the voice range from 1.50 to 3.53 V, which drops dac_dc from 40.7 to 28.0. The second `DacDc` recovers it mainly by cutting the mixer gain from 17.6 to 2.14 (its centre moves from 6.84 to 6.55, and the volume amp's from 6.36 to 7.08), and that costs the filter fit 0.90 → 1.54.
- Neither the voice DC alone (b) nor skipping (c) meets dac_dc, so no sequential order satisfies both stages. The filter's best voice range and the direct path's best levels are only compatible if they are fitted together.
- The range and the mixer gain are nearly degenerate on the unfiltered path (output ∝ range × gain while the amp is linear). Only the filter's level-dependent VCR pins the range, so `DacDc` can't own the range on its own.

## Grilling round 2

- **Q5 (alternate):** alternate `Filter` and `DacDc`, the filter seeded from its last optimum each time, until both shipped losses change by less than 0.01, capped at 3 rounds.
- **Q6 (yes):** acceptance for the remedy: the header reports shipped losses (Q1), then refit and T2 on main. No tier regresses and the median lsd does not get worse. Missed targets stay honestly missed, and nothing is weakened.
- **Q7 (yes):** ship Q1 first as its own PR with `fitted.rs` regenerated (the header then shows main's filter at about 1.54), then the remedy as a second PR.

## Grilling round 3

- **Q8 (A):** two passes on the real runtime. `cargo xtask fit` fits and writes `fitted.rs`, then spawns `cargo xtask fit --score`, compiled against the new file. It builds the candidate from `Params::of` and the board, re-scores every stage with the fit's scorers, and rewrites the header's losses and labels; if a label flips, it re-scores once more. No registry gating is duplicated in xtask.
- **Q9 (yes):** a stage is met only if both its chain loss and its shipped loss meet the target, so verdicts only move from met to missed. The header shows both, for example "loss filter: 1.537 log_psd_db shipped (0.902 at its stage), missed".
- **Q10 (yes):** `--check` keeps the full re-fit, comparing shipped losses. A new `fit --score --check` re-scores the committed `Params::of` against the header within 1e-6 in seconds; CI runs it.

## Grilling round 4 (Q10 follow-up)

- Q10 revised: **local gates only (B)**. CI has neither the fit-oracle harness nor its captures, which are keyed by the harness binary's sha, and captures are oracle audio, so they are never committed. A Linux-built harness could also make a 1e-6 comparison with a macOS-made header flaky. `fit` writes the shipped losses by construction; `fit --score --check` and `fit --check` are documented local gates (AGENTS.md), run whenever `fitted.rs` changes.
- Full `fit --check`: it re-fits in memory and compares each stage's loss at its stage within 0.1, then runs `fit --score --check`. A refit's shipped parameters can't be scored in memory without a second Fitted→Params mapping, the bug class this issue is about.
- Seams confirmed (TDD): S1 `stage::shipped_losses` (synthetic references, `fit_stage.rs`); S2 `render`/`recorded` with both losses (`fit_render.rs`). The spawn orchestration is verified by the real refit.

## Result 2: main's parameters scored as shipped (Q1 implementation)

`cargo xtask fit --score` (~11 s) on main's committed `fitted.rs`:

| stage | header (at its stage) | shipped |
|---|---|---|
| dac_dc | 41.283 snr_db, met | 41.283 (bit-identical) |
| combined | inf, met | inf |
| filter | 0.902 log_psd_db, missed | **1.537**, missed |
| distortion | 20.913 snr_db, missed | **7.100**, missed |

Second gap: distortion missed, so `render` ships the voice levels from dac_dc, and distortion's 20.9 dB was scored on levels that don't ship. Both gaps are honest in the header after the refit; the remedy is the second PR (Q5).

Q1 implementation: branch `feat/109-shipped-losses`. The refit reproduced every stage loss of main exactly and regenerated `fitted.rs` with only header and `source` label changes (every parameter value bit-identical, so T2 is unchanged by construction). The levels stage held, so it was scored once. `fit --score --check` passes; fmt, clippy, `xtask check`, `xtask quality` and `cargo test --workspace` pass. Next: the Q5 alternation remedy as the second PR.

## Result 3: Q5 alternation (branch `proto/109-alternation`)

Chain: DacDc, Combined, then up to 3 rounds of Filter → DacDc (rounds 2+ seed the filter from its last optimum; stop when both losses move < 0.01), then Distortion.

**Synthetic (S1 test):** doesn't settle in 3 rounds. The filter after DacDc goes 0.257 → 0.245 → 0.165, dac_dc 43.2 → 49.8 → 64.1, and the range drifts 1.36 → 1.27, away from the truth 1.8. Coordinate descent along the range/mixer-gain valley. The shipped filter is 0.149 (0.261 before) against a reported 0.111, so S1 stays red.

**Real refit** (`prototype/109-alternation/fit.log`):

| | main (PR #81) | 3-round chain |
|---|---|---|
| filter at its stage | 0.902 | 0.902 → 0.967 → 0.997 |
| filter shipped | 1.537 | **0.992** |
| dac_dc shipped | 41.283 | 41.446 (settled: 41.441 → 41.446) |
| distortion shipped / at its stage | 7.100 / 20.913 | 3.859 / 20.164 |

On real data the report and the shipped parameters now agree (0.997 against 0.992).

**T2** (`prototype/109-alternation/t2.log`), against main's 13.07 / 2.82:
- median snr **12.86**, median lsd **3.12** (both worse);
- new failures: Last_Ninja_3 #2 `env_act_max_db` 5.36 (over the 5.00 floor), Warhawk #2 `env_act_p95_max_db` 2.85;
- Supremacy #3 and Warhawk #1 now pass.

**Verdict:** it fails Q6 and can't ship. A better shipped filter loss gives a worse T2, the same pattern as issues 103, 106 and 108: the fit's filter loss doesn't predict T2.

## Answer

Resolved with Q1 shipped and the remedy refuted:
- **Shipped (PR #81):** `fitted.rs` records each stage's loss as shipped and at its stage; a stage counts as met only if both meet the target. `fit --score` and `fit --score --check` are local gates. Main's header now honestly shows filter 1.537 shipped (0.902 at its stage) and distortion 7.100 shipped (20.913 at its stage).
- **Refuted (result 3):** alternating Filter and DacDc brings the shipped filter loss to 0.992 but worsens T2 (median snr 12.86, lsd 3.12, two new failures), so it fails Q6.
- **Follow-up:** issue 110 (M5: fit filter loss vs T2 misalignment). Issue 108 is now blocked by it.
