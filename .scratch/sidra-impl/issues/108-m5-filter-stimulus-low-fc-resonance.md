# M5: filter stimulus at low cutoff and high resonance

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: none

## What

The filter stage's stimulus samples FC11 at 0, 256, 512 …, 1792 and 2047. Last_Ninja_3 #2 drives v1 through LP at resonance 15 with FC11 around 350–440, a region nothing constrains.

Issue 106's combo fit (106's stimulus plus 103's procedure) lowered VCR vt from 0.76 to 0.55 and raised n from 0.66 to 0.75. The LP peak there moved a third of an octave up (1796 Hz against reSIDfp's 1425), and Last_Ninja_3 #2 started failing (issue 106, result 3).

Add denser low-FC points at high resonance (for example FC11 64…448 in steps of 64, at resonance 15 and 10, LP and BP), so the fit sees the low end of the cutoff curve where tunes use it.

## Acceptance

- A red-then-green test at the seam of the chosen remedy (decided after the round 1 diagnosis).
- Refit and T2 on top of `proto/106-with-103`: Last_Ninja_3 #2's LP peak is back within the reference's 1/6-octave band, and no tier regresses against main. If it passes, 103 and 106 ship together.

## Context

- Issue 106 (results 2–3), issue 103 (parked), issue 105.
- Blocked by 107, so that its T2 judges alignment-robustly.

## Findings before grilling

- The premise is partly wrong. On main and on `proto/106-with-103`, the full-scale noise sweep already samples FC11 every 128 (0, 128, 256, **384**, 512, …) at all 16 resonances in LP, BP and HP. Only the sustain 8/4 passes (issue 106) step by 256, at resonance 0/5/10/15.
- The filter loss (`fit/loss.rs` `log_psd_db`) is an RMS log-PSD difference over **linear** bins up to ≈20 kHz. With linear bins, a third-octave shift of a ~1.4 kHz LP peak changes only a few dozen of roughly 1 000 bins per setting. A sparse grid therefore can't be the only explanation for the fit ignoring the shift; how the loss weighs the bins may matter more.

## Grilling round 1

- Q1 yes: diagnose first, before choosing a remedy. A throwaway script on the proto branch compares the combo fit's response with the oracle's at FC 384, resonance 15, LP: the peak frequency and the per-setting loss.
- Q2 yes: the acceptance is remedy-neutral. The outcome criteria stay: Last_Ninja_3 #2's LP peak within the reference's 1/6-octave band, and no tier regresses against main. The remedy is chosen after Q1.
- Q3 yes: the work builds on top of `proto/106-with-103`.

## Result 1: diagnosis

Prototype on `proto/106-with-103` (`xtask/tests/proto108.rs`, outputs in `prototype/108-low-fc/`). The probe runs the 6581 PAL filter capture through each build's fitted params and compares, per setting, the oracle's resonance peak (Hann + zero-pad, ±60 Hz smoothing) with sidra's, plus `log_psd_db` for that setting alone:

| LP, res 15, FC 384 | oracle peak | sidra peak | shift | setting loss |
|---|---|---|---|---|
| main's fit | 1579 Hz | 1548 Hz | −0.03 oct | 1.784 dB |
| combo fit (106+103) | 1579 Hz | 1864 Hz | +0.24 oct | **1.596 dB** |

- The combo's shift reproduces Last_Ninja_3 #2 (1796 Hz against reSIDfp's 1425).
- The loss scores the **wrong** peak lower. `log_psd_db` uses 2048-cycle Welch segments, so its 42 linear bins are each about 481 Hz wide. A third-octave move at 1.5 kHz therefore shifts energy within one or two bins, and the broadband shape outweighs it.
- Denser FC points would add more settings the loss can't resolve. The remedy belongs in the loss.
- The peak estimate from 10 ms of noise is rough, but both builds see identical LFSR noise, so the comparison holds. Main has its own misses (LP res 15, FC 640/768, −0.6 oct) that the loss also tolerates.

## Grilling round 2

- Q4 (a): the filter loss uses 8192-cycle Welch segments (about 120 Hz bins, 168 bins up to 20 kHz), with each bin weighted by 1/f so every octave counts equally.
- Q5 yes: the filter target stays at 0.6 dB. Only the derivation text in `fit-targets.toml` changes.
- Q6 yes: the seam is a `log_psd_db` test in `xtask/tests/fit_loss.rs`. A third-octave shift of a 1.5 kHz resonance must cost more than a 3 dB shelf above 10 kHz.
- Q7 yes: `log_psd_db` changes in place, since the filter stage is its only consumer.
- Q8 yes: develop and refit on `proto/106-with-103`. If it passes, one feature branch from main ships 103, 106, 108 and the refit together.

## Result 2: the proposed loss on the probe

The probe (`proto/106-with-103`, `prototype/108-low-fc/*-proposed-*.txt`) evaluates the 1/f-weighted loss per setting on both fits. The settings below are those where exactly one fit's peak is more than 0.15 octave off. ✓ means the loss scores the correct-peak fit lower.

| setting | wrong fit | current (2048, linear) | 1/f, 8192 | 1/f, 4096 (3 averaged) |
|---|---|---|---|---|
| LP 15 FC 384 | combo +0.24 oct | ✗ 1.60 < 1.78 | ✓ 4.69 > 4.43 | ✗ 1.88 < 2.32 |
| LP 15 FC 640 | main −0.63 | ✓ | ✓ | ✓ |
| LP 15 FC 768 | main −0.61 | ✓ | ✓ | ✗ (0.997 < 1.043) |
| LP 10 FC 384 | combo +1.26 | ✗ 1.61 < 1.83 | ✓ 4.17 > 3.60 | ✓ |
| BP 10 FC 640 | combo +0.80 | ✓ | ✗ 2.27 < 2.63 | ✓ |

- The agreed 8192 variant ranks the Last_Ninja_3 case correctly and scores 4/5, against 3/5 for the current loss.
- But each 10 ms setting yields only one 8192-cycle segment. Its periodogram is unaveraged, so per-bin differences spike by ±20 dB, and the per-setting values rise to about 2–6 dB (against about 1–2 today).
- The test drafted in round 2 (a third-octave shift of a synthetic 1.5 kHz resonance against a 3 dB shelf above 10 kHz) already passes on the current loss (1.62 against 0.82): shifting a synthetic LP also moves its whole slope. It doesn't isolate the defect and was dropped.
- The peak estimates come from 10 ms of noise and are rough. Five settings are a small sample.

## Decision after result 2

Route B: keep 8192-cycle segments with 1/f weights, and lengthen the filter sweep's settings at FC ≤ 768 from 10 to 40 ms, so each averages about 8 segments. The probe runs again before any refit. The round 2 test is replaced: its seam is decided once the re-probe holds.

## Result 3: 40 ms low-FC settings

On `proto/106-with-103` (`prototype/108-low-fc/ratio-*.txt`), the filter sweep's settings at FC ≤ 768 now last 40 ms (`stimuli.rs`). Recapturing took seconds. Both fits ran on the 10 ms and the 40 ms stimulus.

**The peak estimates are not trustworthy.** Neither the raw-spectrum maximum nor the resonance gain (the PSD at resonance N over resonance 0) gives a stable peak from noise. The oracle's own LP res 15, FC 384 "peak" reads 1579 or 812 Hz (raw) and 1909 or 4871 Hz (gain), depending on the setting's length. Result 1's "the loss prefers the wrong peak" therefore rests on an unreliable estimator. Last_Ninja_3 #2's T2 shift (issue 106, result 3) is the only trustworthy evidence of a shift.

**The robust finding is that the 10 ms per-setting losses are variance-dominated.** The current loss, LP at FC 384, combo against main:

| setting | 10 ms | 40 ms |
|---|---|---|
| res 15 | 1.596 < 1.784 (combo ahead) | 1.451 > 1.221 (main ahead) |
| res 10 | 1.608 < 1.829 (combo ahead) | 1.493 > 1.197 (main ahead) |

At 40 ms, main's fit scores lower on most low-FC LP and BP settings under both the current loss and the 1/f, 8192-cycle loss. The 1/f values settle to about 1–3 dB.

## Decision after result 3

Refit on `proto/106-with-103` with the 40 ms low-FC settings and the current loss: the smallest change, and the 0.6 dB target keeps its meaning. T2 and Last_Ninja_3 #2 judge the result. The 1/f-weighted 8192-cycle loss is tried only if T2 still fails.

## Result 4: refit with 40 ms low-FC settings, current loss

This is the fit plus `verify t2` on `proto/106-with-103`. The fit, the T2 log and the metrics are in `prototype/108-low-fc/`.

- **Fit:**
  - dac_dc 41.02, then 41.24.
  - filter 0.837 (missed; the combo had 0.876, but on the 10 ms stimulus).
  - distortion 18.94 (missed).
  - The VCR's vt moves only from 0.548 to 0.577; main has 0.76. Its theta rises from 0.057 to 0.097.
- **T2 against main and the combo:**

  | build | median snr | median lsd |
  |---|---|---|
  | this refit | 13.70 | 2.95 |
  | main | 13.07 | 2.82 |
  | combo | 13.50 | 3.00 |

- **Last_Ninja_3 #2 gets worse.** Its lsd is 6.22 (combo 4.45, main 4.06), now over both the spread and the 5.40 floor.
- **New failures:**
  - Last_Ninja_3 #2;
  - Green_Beret #5 (vsid), lsd 2.34 against 2.33.
- **Compared with the combo:**
  - Warhawk #2 passes again.
  - Last_Ninja_2 #11, Ocean_Loader_1/2 and Supremacy #3 fail again; the combo had passed them.

Verdict: the acceptance is not met. Longer low-FC settings with the current loss don't pull the VCR back towards main's threshold, and the low-FC region gets worse.

## Decision after result 4

Diagnose the drop in the VCR threshold. Refit on `proto/106-with-103` (40 ms settings, current loss) with vt held at main's fitted value, then compare the filter loss against result 4's 0.837 and T2 against results 2 and 4:
- A loss as low as 0.837 or lower, with a better T2, means vt is degenerate with kp, n and theta, and the loss is flat along that ridge.
- A clearly higher loss means the data really prefer the low threshold, and the fault lies in the model or the stimulus.

## Result 5: refit with vt pinned at main's value

Commit 70292ad on `proto/106-with-103`. Logs and metrics are in `prototype/108-low-fc/` (`fit108vt.log`, `t2_108vt.log`, `m_108vt.csv`).

- Fit:
  - filter 0.914 log_psd_db (result 4: 0.837, target 0.6, missed);
  - dac_dc 41.36 (met);
  - distortion 17.05 (result 4: 18.94).
- With vt pinned at 0.764, the fit moved kp from 8.11e-5 to 7.56e-5, n from 0.740 to 0.708 and theta from 0.097 to 0.057; the voice gain rose from 2.86 to 3.66.
- T2 (EXIT 1):
  - median snr 13.52;
  - median lsd 3.02, over the 2.75 gate (main 2.82, result 4 2.95);
  - Last_Ninja_3 #2 is much worse: snr 1.45, lsd 9.43, env_act_max 6.88, under or over every floor (main lsd 4.06, combo 4.45, result 4 6.22);
  - Green_Beret #5 is back to ok (lsd 2.26);
  - Warhawk #2 fails by 0.01 (env_act_p95_max 2.68 against 2.67);
  - Ocean_Loader_1 #1, Ocean_Loader_2 #1 and Supremacy #3 pass again.

Verdict: **not degenerate**. The loss rises clearly when vt is pinned, and T2 gets worse, not better. The filter data really do prefer the low threshold, so pinning vt is not the fix. Last_Ninja_3 #2 gets worse whichever way vt goes (free, low vt: 6.22; pinned at main's value: 9.43), while main with its own fit holds 4.06. That points to the 103/106 model changes interacting with this tune's low-FC, high-resonance region, not to the fit.

Correction to result 5's verdict: 103 and 106 change the fit procedure and stimulus, not the SID model. The bisect asked for after result 5 already exists in the records. 103 alone (Last_Ninja_3 #2 lsd 5.59, ticket 103), 106 alone (fails on lsd, ticket 106 result 1) and every combo variant fail this subtune; only main's fit passes it.

## Result 6: tone probe and the shipped-parameters loss

Probe `proto108_tone` in `xtask/tests/proto108.rs` (commit on `proto/106-with-103`, outputs in `prototype/108-low-fc/tone_*.txt`). Method: a 110 Hz sawtooth through LP at res 0/10/15, FC 320–768 and sustain F/8. The filter response is measured per harmonic (filtered over unfiltered, dB), oracle against `Params::of` (the shipped parameters). The probe also re-scores the current filter stimulus with the shipped parameters, using the comparison high-pass from the fit.

| fit | `loss filter` in header | shipped, noise sweep (full / sweep only) | tone rms dB | Last_Ninja_3 #2 lsd |
|---|---|---|---|---|
| main | 0.902 (old stimulus) | 1.567 / 1.131 | 4.17 | 4.06 |
| combo (543086e) | 0.876 | 1.685 / 1.332 | 3.66 | 4.45 |
| result 4 (cfa6e67) | 0.837 | 1.518 / 1.352 | 4.58 | 6.22 |
| result 5 (vt pinned) | 0.914 | 2.606 / 2.321 | 5.60 | 9.43 |

Findings:
- **The header's filter loss is not the loss of the parameters that ship.** Every fit's shipped parameters score 0.6–1.7 worse on its own filter stimulus. `CHAIN` is `DacDc, Combined, Filter, DacDc, Distortion`. The second `DacDc` pass and `Distortion` move the voice levels, the mixer amp and (through the runtime tie) the filter amp's centre after the filter stage reports. The 6581 filter is level-dependent, so the VCR fitted against the earlier levels no longer matches. Result 5 has the largest shift (`dac_dc` 41.02 → 41.36) and the largest gap.
- On the tone, every build puts the LP res-15 resonance below the oracle's. The oracle has a +7 dB plateau to about 3.6 kHz at FC 384; main peaks at about 1.8 kHz, result 5 at about 1 kHz. The tone ranking (combo best) does not predict Last_Ninja_3 #2 (main best), so a single isolated tone is not a proxy for the tune either.
- The oracle settings agree: `scripts/fit-oracle/fit-oracle.cpp` and `render.sh` both use curve and range 0.5 with averaged combined waveforms. That rules out a configuration mismatch.

Hypothesis: the fit's per-stage losses are reported on intermediate candidates, and later stages undo the filter fit. Improving the filter objective (results 1–5) can't help until the chain's final parameters are what gets scored and shipped.

## Result 7: confirmation with the fit's own scorer

Prototype `score_filter` in `xtask/src/fit/stage.rs` and test `proto108_shipped_filter_loss` (commit e5f5842 on `proto/106-with-103`). The test builds a `Candidate` from `Params::of` (the shipped result-5 parameters) with the header's comparison high-pass, then scores it with the filter stage's own `psd` over the PAL and NTSC filter references, with no fitting.

- Shipped: **2.592** log_psd_db; the header reports 0.914. This matches the probe's 2.606, so the gap is not a probe artefact.
- No stage after `Filter` writes the filter stage's parameters (VCR, FC DAC and volts, voice and resonance resistors, leaks, filter amp gain and swing). The gap therefore comes from what the second `DacDc` and `Distortion` change: the mixer, the volume amp, the voice levels, the voice DC and EXT IN, plus the filter amp's centre, which is tied to the mixer's reference curve.
- Second finding: `Distortion` missed its target (17.05), but its changes to the mixer, the volume amp, EXT IN and the voice levels still ship. `render` records them from the final candidate under the `fit:dac_dc` label (Fitted), so only the mode resistor falls back to its pre-fit value. A missed stage's values reach runtime under a met stage's label, which contradicts `fitted_or`'s contract ("a missed stage's best guess never displaces a documented or placeholder value").

Verdict: **confirmed.** The header's per-stage losses are not the shipped parameters' losses, and the later stages degrade the filter fit, in result 5 from 0.914 to 2.59. Results 1–5 optimised a filter objective whose winner never shipped intact.

## Parked after result 7

Parked, blocked by issue 109. The filter objective and stimulus can't be judged while the shipped parameters differ from the scored ones. Once 109 lands, refit main and re-run this ticket's acceptance (Last_Ninja_3 #2, no tier regressing), then 106 and 103.

Correction to result 7: the second finding is wrong. `render` takes the mixer, the volume amp, EXT IN and the voice levels from the last of `DacDc` and `Distortion` that met its target. `Distortion` missed, so they come from the second `DacDc` pass, and no missed value ships. The whole gap comes from the second `DacDc` pass re-fitting the levels (and with them the tied filter amp centre) after the filter stage. Issue 109 is corrected to match.

## Re-scope after issue 110

Issue 110 ("M5: fit filter loss vs T2 misalignment") found the cause: the filter loss is unweighted, so low-resonance segments dominate it, while the corpus filters almost only at resonance ≥ 12. The scope is now:

1. Weight the filter loss so resonance 12–15 counts as much as resonance 0–11 combined (a stated prior). Add a `fit --check` guard: LP r12–15 loss must not get worse than the shipped value (main: 1.363 log_psd_db on the filter references, `fit_filter_split` on `proto/110-attribution`).
2. For filter segments with FC < 256, use 8192-cycle Welch segments (about 120 Hz bins) and 40 ms settings.

Acceptance is unchanged (Q6): T2 at least as good as main, with no new failures.

## Grilling round 5 (after the re-scope)

- Q9: work on a feature branch off main, not `proto/106-with-103`. **Yes.**
- Q10: `log_psd_db` takes a weight per block. Resonance 12–15 blocks are weighted so their band's total equals the r0–11 band's. One weighted dB offset is removed across all blocks. **Yes.**
- Q11: blocks of settings with FC < 256 use 8192-cycle Welch segments, the others 2048; those settings last 40 ms. **Yes.**
- Q12: `filter_high_res_max` in `verification/fit-targets.toml` is main's shipped LP r12–15 loss under the new scorer, measured once with provenance. `fit` refuses to write, and `fit --check` / `--score --check` fail, above it. Local gates only. **Yes.**
- Q13: TDD seams, all yes:
  - S1: `log_psd_db` weights (`fit_loss.rs`).
  - S2: fine bins catch a 300 → 420 Hz resonance shift that coarse bins miss (`fit_loss.rs`).
  - S3: FC < 256 filter settings last 40 ms.
  - S4: the guard fails above `filter_high_res_max` (`fit.rs` tests).

## Result 8: weighted refit (branch `feat/108-filter-resonance-weighting`)

S1–S4 are implemented test-first. The guard `filter_high_res_max = 1.740` is main's shipped LP r12–15 loss under the new scorer (1.73999).

`cargo xtask fit`:

| Stage | At its stage | Shipped |
| --- | --- | --- |
| dac_dc | 41.302 | 41.302 |
| filter | 0.962 | 1.642 (main, new scorer: 1.482) |
| distortion | 20.831 | 6.949 |
| LP r12–15 | n/a | 1.971 (guard 1.740) |

The guard rejected the fit and restored main's `fitted.rs`. The weighting improves the filter stage, but the stage → shipped gap (main: 0.902 → 1.537) wipes out the gain.

Grilling round 6: Q1 = diagnose the gap first, before shipping or a stronger weight (prototype `proto/108-gap`: score the candidate after each chain stage, raw and centred). Q2 = keep 108 claimed.

## Result 9: where the gap comes from (`proto/108-gap`, `prototype/108-gap/gap.log`)

The candidate after each chain stage, scored the way it ships:

| After | dac_dc | filter | LP r12–15 |
| --- | --- | --- | --- |
| filter stage | 27.84 | 0.962 | 1.403 |
| second dac_dc | 41.30 | 1.642 | 1.971 |
| distortion (missed, not shipped) | 24.32 | 11.13 | 15.31 |

Centring the filter amp changes nothing. The weighted filter fit beats the guard (1.403 < 1.740). The second dac_dc pass undoes that gain: it refits the mixer amp, the volume amp, EXT IN and the voice zero level, which the filter output also goes through. Conversely, the filter stage drops dac_dc from 40.7 to 27.8.

Grilling round 7: Q1 = prototype first, alternating filter and dac_dc for three more rounds and logging both losses each round. Q2 = run prototypes in release (same floating-point results, faster).

## Result 10: alternation (`prototype/108-gap/alternate.log`)

Alternating filter and dac_dc after the chain's first pair, scored the way it ships:

| Step | dac_dc | filter | LP r12–15 |
| --- | --- | --- | --- |
| filter, dac_dc (current chain) | 41.30 | 1.642 | 1.971 |
| + filter, dac_dc | 41.34 | 0.994 | 1.334 |
| + filter, dac_dc | 41.46 | 1.019 | 1.220 |
| + filter, dac_dc | 41.49 | 0.969 | 1.201 |

Grilling round 8:
- Q1 = two fixed rounds in `CHAIN`, which adds about 1 h to the fit.
- Q2 = the guard stays at main's 1.740.
- Q3 = S5: the chain runs dac_dc, combined, filter, dac_dc, filter, dac_dc, distortion. It is tested through `run_chain` with an injected stage runner.

## Result 11: refit with two alternation rounds (branch `feat/108-filter-resonance-weighting`)

Shipped losses:
- dac_dc 41.343
- filter 0.994 (main 1.482 under the new scorer)
- distortion 7.564 (missed, not shipped)
- LP r12–15 1.334 (guard 1.740, holds)

`fit --score --check` passes.

T2 against main:
- Median snr 14.23 dB (13.07).
- Median lsd 2.77 dB (2.82), still a known failure against ≤ 2.75.
- Nine known failures now pass: Hawkeye #1, Ikari_Union #1, Last_Ninja_3 #1/#3/#4, Ocean_Loader_1 #1, Ocean_Loader_2 #1, Sanxion #1, Supremacy #3.
- One new failure: Warhawk #2 (`vice_env_act_p95_max_db` 2.70 against 2.67; main 2.64). It is unfiltered. All voices worsen uniformly through the refitted mixer amp (gain 2.14 → 2.02), and every refit since 103 misses it.

Grilling round 9:
- Q1 = list Warhawk #2 as a known failure under the new issue 111 ("M5: mixer amp envelope shape (Warhawk #2)"), approved explicitly by the user.
- Q2 = remove the nine now-passing entries in the same PR.

## Round 10: band-pass test margin

After the refit, `sidra-sid/tests/filter.rs::the_band_pass_output_peaks_between_lows_and_highs` failed. The 6581 band-pass at FC 512, res 0, puts the mid band (2–6 kHz) only 9.69 dB over the lows (150–400 Hz), against the test's margin of 10 dB.

The same stimulus through reSIDfp (fit-oracle harness) gives 9.85 dB; main gave about 10.2. On the octave shape (200–400 Hz against 1.6–3.2 kHz), 108 matches reSIDfp better: 10.72 against reSIDfp's 10.68, where main had 11.41.

Q1 = lower the lows' margin to 8 dB and cite the reSIDfp measurement. The highs keep 10 dB. Approved by the user.

Gates on the branch:
- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo xtask check`
- `cargo xtask quality`
- `cargo xtask fit --score --check`
- `cargo xtask verify t2` (passes; median snr 14.23, median lsd 2.77, still known)

## Answer

Resolved by PR #82 (squash `ea198cd`). The filter loss now weights high-resonance blocks on fine bins, with 40 ms low-FC settles. A required `[guard] filter_high_res_max = 1.740` (main's pre-108 low-pass r12–15 loss) is enforced by `fit`, `fit --score --check` and `fit --check`. The chain alternates filter and dac_dc twice. Shipped 6581 fit: filter 0.994, dac_dc 41.343, distortion 7.564, LP r12–15 1.334. T2 median snr 13.07 → 14.23, median lsd 2.82 → 2.77 (still known against 2.75). Nine known failures cleared. Warhawk #2's envelope p95 regression is tracked by issue 111. The 6581 band-pass lows' margin was lowered to 8 dB (reSIDfp measures 9.85 dB). Prototype: branch `proto/108-gap`.
