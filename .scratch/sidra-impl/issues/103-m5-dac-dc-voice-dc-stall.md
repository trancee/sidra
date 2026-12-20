# Close the dac_dc stage's voice DC code stall

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: 105 (M5: T2 worsens as the dac_dc voice DC fit converges)

## What

Split from issue 93. The dac_dc stage alternates between the levels search (9-D) and the voice DC code, and the code stalls short of the truth. In `dac_dc_recovers_the_voice_dc_…` it converges 0x317 → 0x30E → 0x30C → 0x30B and holds at 65.5 dB, while the truth (0x300) holds at 103 dB. Neither more Nelder–Mead iterations nor more rounds move it, so the test's tolerance is ±0x10.

A joint search could close it: either refit the levels for each code, or fold the code into the levels' search.

## Acceptance criteria

- [ ] The recovery test finds the truth's voice DC code within a tolerance tighter than ±0x10, agreed before implementation.
- [ ] `cargo xtask fit --check` passes, with no new T2 failures.

## Decision (round 1)

- On main the code stalls at 0x30A; the truth is 0x300. A voice outputs `zero + range·(wave − wdac[voice_dc])·env`, so the code's DC shift scales with the envelope. The levels (zero level, amp centres) partly absorb that shift, and the alternation crawls along the ridge.
- Approach: after the scan, hill-climb the code by ±1 with a levels refit per trial while the SNR improves, capped at 32 steps.
- Tolerance: exact (0x300). Fall back to ±2 only if the prototype shows a flat ridge.
- Seam: tighten the existing `dac_dc_recovers_the_voice_dc_…` test at `fit_stage`; the gates `fit --check` and T2 (no new failures) stay.
- A prototype on a throwaway branch measures the code reached and the cost first.

## Decision (round 2)

- Prototype (branch `proto/103-hill-climb`): the stall is in the levels search. Nelder–Mead clamps the mixer amp's swing at its rail, and the flat clamp stalls it there. A levels refit at 0x300 from the fitted state reaches only 65.2 dB, against 84.5 with the truth's levels.

  | variant | code | SNR |
  | --- | --- | --- |
  | main | 0x30A | 66.1 dB |
  | swing as a logistic fraction of the rail | 0x302 | 86.1 dB |
  | + ±1 hill-climb with a levels refit | 0x300 | 98.15 dB (truth 98.69) |

- Adopt both: the logistic swing in `levels` (dac_dc and distortion), then the hill-climb.
- Two TDD slices: ±2 (red at 0x30A), then exact (red at 0x302).
- Validate with a full fit and T2. Ask before adopting if either worsens.

## Full-fit result (round 3 input)

- Slices 1 (logistic swing) and 2 (hill-climb) landed test-first; the recovery test now finds 0x300 exactly.
- Full fit, against main:
  - dac_dc 41.34 vs 41.28;
  - filter 0.809 vs 0.902 (missed, adopted per issue 100);
  - distortion 18.10 vs 20.91 (missed, falls back).
- Fitted values: voice DC 0x5F5 (was 0x5EC); mixer amp centre 5.57, gain 2.92, swing 5.57 (was 6.55 / 2.14 / 5.45); filter amp centre 6.10.
- T2: median snr 13.44 vs 13.07 (better), median lsd 2.99 vs 2.82 (worse, still a known failure). New failure: Warhawk #2 `env_act_p95_max_db` 2.71 > 2.67 (main 14.66 snr, ok). The tier fails.
- The previous bullet missed a second new failure: Last_Ninja_3 #2 `lsd_db` 5.59 > 5.42 (spread) and > 5.40 (floor).

## Round 3: logistic swing in dac_dc only

- The user chose `dac_dc_only`: distortion's `levels` keeps the clamped swing.
- Fit: dac_dc 41.344 and filter 0.809, both unchanged from the previous run. Distortion **22.87** (main 20.91, previous run 18.10), still missed.
- T2 is byte-identical to the previous run. Distortion misses, so its only value (the mode resistor) falls back to pre-fit, and only the dac_dc and filter values reach the runtime.
- The tier therefore still fails, with the same two new failures (Warhawk #2, Last_Ninja_3 #2).
- Finding: the voice DC code that recovers the truth on synthetic references (0x300) moves the real fit from 0x5EC to 0x5F5. Together with the off-rail mixer amp, that worsens the median lsd. The stall was hiding a model mismatch, not causing it.

## Round 4: parked

- The user chose `park`. The code (logistic swing in dac_dc, the climb, the exact-0x300 test) and its `fitted.rs` are kept on branch `proto/103-voice-dc-climb`.
- This ticket is blocked until "M5: T2 worsens as the dac_dc voice DC fit converges" explains which modelled term the stalled code was compensating for.
