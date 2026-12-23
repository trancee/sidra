# M5: fit filter loss vs T2 misalignment

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Four times, a fit change that lowered the filter's loss (log-PSD against the oracle) made T2 worse:

| issue | change | fit-side filter | T2 median snr / lsd (main 13.07 / 2.82) |
|---|---|---|---|
| 103 | dac_dc voice DC stall | better | 13.44 / 2.99, new failure Warhawk #2 |
| 106 | filter stimulus levels | better | 13.22 / 3.11, nine new failures |
| 108 | low-FC, high-resonance stimulus | better | 13.52 / 3.02, Last_Ninja_3 #2 over the floor |
| 109 | Filter ↔ DacDc alternation | shipped 1.537 → 0.992 | 12.86 / 3.12, Last_Ninja_3 #2 over the floor, Warhawk #2 |

So the fit's filter metric doesn't predict T2. Find out why before tuning the filter fit further. Candidates:
- the filter stimulus doesn't cover what the tunes use;
- the log-PSD metric removes a common level and so ignores something T2 sees, such as levels or envelope activity;
- the fit compensates for a model mismatch, and main's worse fit happens to cancel it.

## Acceptance

To settle in grilling. Draft: a measured explanation, with prototype evidence, of why a lower filter loss gives a worse T2 on these builds, plus a proposed fit or model change whose fit-side improvement also improves T2 (Q6 bar: no tier regression, median lsd not worse).

## Context

- Issue 109 (resolved): honest shipped losses (PR #81); alternation results on `proto/109-alternation`.
- Issue 108 (parked, blocked by this): results 1–7 on `proto/106-with-103`.
- Issues 103, 105 and 106: T2 attributions.

## Grilling round 1

- **Q1 (yes):** attribute first, with no new fits. Compare per-subtune T2 metrics for main against the four losing builds (103, 106, 108 result 5, 109 alternation), each from its committed `fitted.rs`; re-render missing T2 logs.
- **Q2 (yes):** partition the subtunes by filter use, from the T0 register-write streams ($D417 routing, $D418 mode).
- **Q3 (yes):** score each build's shipped parameters on the filter references with alternative metrics (level-sensitive log-PSD, level-matched SNR, envelope activity), and look for one whose ranking matches T2.
- **Q4 (yes):** prototype on `proto/110-attribution` off main; artifacts in `prototype/110-attribution/`.

## Result 1: attribution (Q1 + Q2)

Prototype: branch `proto/110-attribution`, `prototype/110-attribution/` (`deltas.py`, `filter_use.py`, outputs). There are 119 judged subtunes, each scored against the reference the T2 log judged it by.

**Q1, by build.** The medians (snr dB / lsd dB):

| build | snr | lsd |
|---|---|---|
| main | 13.07 | 2.82 |
| 103 | 13.44 | 3.03 |
| 106+103 | 13.48 | 3.00 |
| 108 result 5 | 13.52 | 3.02 |
| 109 alternation | 12.86 | 3.12 |

- lsd is worse in all four builds for 26 subtunes and better in all four for 14. So the regression has a shared cause, not one build's quirk.
- On Hawkeye, snr rises while lsd worsens. That is a spectral-shape error, not a level error.

**Q2, by filter use.** For each subtune I took the time-weighted routing (D417 bits 0–2), resonance, cutoff and mode over 60 s of `sidra dump`, then compared them with the mean lsd delta of the four builds.

| subset | subtunes | median Δlsd | worse by > 0.05 |
|---|---|---|---|
| filtered (> 20 % of voice-time routed) | 40 | +0.60 | 37 |
| unfiltered | 79 | −0.06 | 5 |

- Correlation of Δlsd with the lowpass share is +0.63; with resonance +0.59, routing +0.58, cutoff +0.54, bandpass −0.11 and highpass 0.00.
- Every regressor is lowpass at resonance 15 with a low cutoff. Their normalised FC means are 0.01–0.36, as in Last_Ninja_3, Hawkeye, Wizball, Cybernoid and Sanxion.
- The filtered improvers are highpass (Last_Ninja #5, −1.21) or lowpass+bandpass (Last_Ninja_3 #5, −0.36).

**Reading.** Every fit since 103 trades a better fit loss for a worse low-cutoff, high-resonance lowpass. The fit's filter stimulus doesn't constrain that regime, which is the gap 108 targets. The unfiltered material gets slightly better, so the voice and DC side of those fits is sound.

## Grilling round 2

- Q1: audit the FC, resonance and mode points the fit's filter references cover, against the corpus regime. **Yes.**
- Q2: a ranking probe replaces the old Q3. It scores each build's shipped Params with the psd scorer on lowpass, resonance-15, low-FC reSIDfp references. If the ranking matches T2, this becomes a stimulus fix (108); if not, the old Q3 comes back. **Yes.**
- Q3: both on `proto/110-attribution`, no new fits. **Yes.**

## Result 2: coverage audit and ranking probe (round 2)

Prototype on `proto/110-attribution`: `fc_hist.py`, `resonance_peaks.py`, `probe.py`, and `xtask/tests/proto_110_probe.rs` (the ignored tests `probe` and `fit_filter_split`, run per build by swapping in that build's `fitted.rs`).

The builds are main, 103 (1793a2f), 106+103 (543086e), 108 result 4 (cfa6e67), 108vt (70292ad) and 109alt (16dce26). Between them only `fitted.rs` differs in `crates/`.

**Corpus regime.**
- 38 of the 39 filtered subtunes run their lowpass at resonance ≥ 12 for ≥ 90 % of the routed time; the exception is Green_Beret #1.
- Their FC covers the whole range. Last_Ninja and Wizball sit mostly below 512; Hawkeye and Cybernoid sit mostly at 768–2047. So the regime is high-resonance lowpass, not low FC alone (this corrects result 1's reading).

**Coverage.**
- The filter references are voice-1 noise in every mode × resonance 0–15 × FC 0–2047 (step 128, 10 ms each), plus routing segments.
- Resonance 12–15 is 25 % of the segments, and LP r12–15 only 8 %.
- Separately, the log-PSD compares 481 Hz bins from 481 Hz up. reSIDfp's res-15 LP peak sits at 316–436 Hz for FC < 128 (`resonance_peaks.py`), so below FC 128 the metric can't see the peak.

**Ranking.** The fit's own filter references, split with the existing `log_psd_db` (`fit_filter_split`):

| build | all | LP r0–5 | LP r12–15 | BP r12–15 | T2 filtered-subset lsd |
|---|---|---|---|---|---|
| main | 1.554 | 2.006 | **1.363** | 1.042 | **2.99** |
| 109alt | 1.013 | 1.100 | 1.739 | 1.153 | 3.80 |
| 106+103 | 1.711 | 2.462 | 1.784 | 1.028 | 3.39 |
| 103 | 1.256 | 1.270 | 2.234 | 1.545 | 3.56 |
| 108 r4 | 1.501 | 1.510 | 2.532 | 1.744 | – |
| 108vt | 2.628 | 2.805 | 3.932 | 2.637 | 4.33 |

- The wider probe (LP, res 15/12/8 × 18 FCs, 100 ms each) gives the same picture. Main is best with the existing scorer (1.56 against 1.82–3.93) and with a 60 Hz-resolution log-PSD, in every band.
- Ranked by LP r12–15, main comes first, as T2 has it. 103, 106+103 and 108vt also keep their T2 order. Only 109alt is misranked: its levels-side SNR loss (median snr 12.86) is the likely extra cost.

**Reading.**
- The metric is not the fault: restricted to the corpus regime, the existing loss ranks main best, as T2 does.
- The fault is weighting. Every refit since 103 lowers the overall loss by gaining at low resonance (LP r0–5: 2.01 → 1.10–1.51) and pays for it at high resonance, which the corpus uses almost exclusively.
- So 110 becomes a stimulus/weighting fix (Q2 of round 2's first branch). The old Q3 alternative-metric probe is not needed.
- Open sub-question: the 481 Hz floor below FC 128 (Last_Ninja #2 and #9, Wizball #6 and Last_Ninja_3 #7 run there).

## Grilling round 3

- Q1, remedy: **A.** Weight the filter loss so resonance 12–15 counts as much as resonance 0–11 combined. This is a stated prior, not fitted to T2 tunes, so T2 stays a held-out check. Add a `fit --check` regression guard: LP r12–15 must not get worse than the shipped value.
- Q2: score filter segments with FC < 256 using 8192-cycle Welch segments (about 120 Hz bins), and lengthen those settings to 40 ms. **Yes**, in the same change.
- Q3: resolve 110 and re-scope 108 to Q1 + Q2, unblocked. Acceptance stays at 108/Q6. **Yes.**

## Answer

The fit's filter loss and T2 disagree because of weighting, not the metric. Restricted to lowpass at resonance 12–15, the existing log-PSD ranks main best, as T2's filtered subset does (result 2). Every refit since 103 traded that regime, which 38 of 39 filtered corpus subtunes use, for low-resonance accuracy that dominates the unweighted mean (75 % of the segments). Below FC 128 the 481 Hz bin floor hides the resonance peak.

The remedy (round 3) moves to issue 108: a resonance-band weighting with an LP r12–15 regression guard, plus finer bins and 40 ms settings for FC < 256. Prototype: `proto/110-attribution`.
