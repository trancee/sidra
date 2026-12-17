# Flatten the 6581 cutoff at the top of its range

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: none

## What

After issue 100, sidra's 6581 cutoff curve tracks reSIDfp's up to fc 1792 (band-pass peak with noise on voice 3, `$D417=$F4`, measured below 20 kHz). Two gaps remain at high fc:

| fc | reSIDfp peak (gain) | sidra peak (gain) |
| --- | --- | --- |
| 768 | 5.3 kHz (4.6 dB) | 5.3 kHz (3.8 dB) |
| 1024 | 7.7 kHz (3.9 dB) | 7.9 kHz (2.4 dB) |
| 1280 | 11.5 kHz (4.6 dB) | 11.5 kHz (2.3 dB) |
| 1536 | 14.9 kHz (7.1 dB) | 14.9 kHz (3.2 dB) |
| 1792 | 15.6 kHz (7.4 dB) | 15.6 kHz (2.8 dB) |
| 2047 | 15.6 kHz (6.4 dB) | 19.5 kHz (1.3 dB) |

- Resonance gain is 3–5 dB below reSIDfp's from fc 1024 up.
- The cutoff doesn't flatten at the top: fc 2047 peaks at 19.5 kHz against 15.6 kHz.

RES 15 rise over RES 0 at the peak: reSIDfp 11.8/13.7/13.3 dB at fc 1536/1792/2047, sidra 10.0/10.7/9.0 dB. sidra's RES 0 passband is also 1–2 dB lower above fc 1024.

## Decision

- Prototype first, on a throwaway branch, to find the structural cause of the missing top-end flattening (candidates: fc DAC buffer saturation, a VCR gate-voltage ceiling), then fit.
- Test seam: `tests/filter.rs` (see Decision 2).

## Decision 2

The prototype (branch `proto/101-fc-ceiling`, `prototype/101-fc-ceiling/`) found that a hard ceiling on the VCR gate drive at 6.0–6.05 V matches reSIDfp's BP peak at every fc and leaves codes ≤ 1792 unchanged. θ lowers the whole curve and can't do it. The ceiling and θ leave the RES 15 rise unchanged, so that gap moves to issue 102.

- Add a structural `fc_ceiling` (V): the gate drive is `min(vfc, fc_ceiling)`. It is fitted in the filter stage, seeded at 6.0 V, and is `placeholder` until fitted.
- Run a full refit, then T2 and `fit --check`, with adoption as in issue 100.
- Test seam: `tests/filter.rs`. The BP peak at fc 2047 is no more than 10% above fc 1792's.

## Decision 3

A joint fit of the ceiling traded it off against θ and fc_volts: the ceiling came out at 6.588 V, the BP peak at fc 2047 stayed at 19.2 kHz, and T2's median LSD rose from 2.80 to 3.01, with a new failure (Last Ninja 3 #2). So the ceiling is fixed at the prototype's 6.0 V: a pre-fit `placeholder` the fit doesn't touch. The fit_stage leaks test lifts it out of range (12 V), because it hides the top of the curve where mobility degradation shows.

## Outcome

Refit with the fixed ceiling (`cargo xtask fit`):

| Stage | Loss | Before (main) |
| --- | --- | --- |
| dac_dc | 41.323 snr_db (met) | 41.254 |
| filter | 0.818 log_psd_db (missed, target 0.6) | 0.814 |
| distortion | 18.912 snr_db (missed) | 26.069 |

The adopted filter stage moved fc_volts from 6.59 to 6.27 V. The dac_dc stage shifted the mixer amp (gain 1.27 → 1.96) and EXT_IN (6.71 → 5.65).

BP peak (`$F4`, noise on voice 3) against reSIDfp:

| fc | 256 | 512 | 768 | 1024 | 1280 | 1536 | 1792 | 2047 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| reSIDfp | 962 Hz | 2.6 kHz | 5.3 kHz | 7.7 kHz | 11.5 kHz | 14.9 kHz | 15.6 kHz | 15.6 kHz |
| sidra | 962 Hz | 2.65 kHz | 5.77 kHz | 8.66 kHz | 11.5 kHz | 14.9 kHz | 15.6 kHz | 15.6 kHz |
| main | 962 Hz | 2.65 kHz | 5.29 kHz | 7.94 kHz | 11.5 kHz | 14.9 kHz | 15.6 kHz | 19.5 kHz |

fc 2047 now matches. fc 768 (+8.9%) and fc 1024 (+12.5%) drifted with the refit's lower fc_volts; the user accepted this and the drift moves to issue 102.

T2 (`cargo xtask verify t2`): median SNR 13.13 → 13.23 dB, median LSD 2.80 → 2.83 (still known, gate 2.75). Ocean Loader 1 #1, Supremacy #3 and Warhawk #2 now pass and leave `t2-known.toml`. No new failures.

## Acceptance criteria

- [ ] Within 20 kHz, the 6581 BP peak is within ±10% of reSIDfp's for fc 0–2047. Accepted short at fc 1024 (+12.5%); see the Outcome.
- [x] The `tests/filter.rs` flattening test passes.
- [x] No new T2 failures, and adoption doesn't regress T2. `cargo xtask fit --check` passes.
