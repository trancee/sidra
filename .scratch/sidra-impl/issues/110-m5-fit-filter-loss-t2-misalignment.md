# M5: fit filter loss vs T2 misalignment

Type: slice
Status: claimed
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
