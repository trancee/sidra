# M5: T2 worsens as the dac_dc voice DC fit converges

Type: investigation
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: none

## What

The fix for the dac_dc voice DC code stall (logistic swing and hill-climb, branch `proto/103-voice-dc-climb`) is a better optimiser:
- on synthetic references it recovers the truth exactly (0x300 against a 0x30A stall);
- on the real references it moves the fitted code from 0x5EC to 0x5F5, takes the mixer amp off its rail (centre 5.57, gain 2.92, swing 5.57, was 6.55 / 2.14 / 5.45) and improves dac_dc (41.34 vs 41.28) and filter (0.809 vs 0.902).

T2 nevertheless worsens:
- median snr 13.44 vs 13.07 (better), median lsd 2.99 vs 2.82 (worse);
- two tunes that pass on main now fail: Warhawk #2 `env_act_p95_max_db` 2.71 > 2.67, and Last_Ninja_3 #2 `lsd_db` 5.59 > 5.42 / 5.40.

So the stalled code was compensating for a model mismatch elsewhere: a voice, mixer or output level/DC term that the dac_dc references don't constrain the way the tunes do.

## Acceptance

- Name the modelled term, with evidence, for example:
  - a sweep of the voice DC code from 0x5EC to 0x5F5 with per-tune T2 lsd/env;
  - the mixer amp's off-rail curve on its own, against the code on its own.
- Then either a fix that lets issue 103's converged fit pass T2, or a decision recorded here.

## Context

- Issue 103 rounds 1–4; logs of both fits and T2 runs are summarised there.
- Issue 93: per-count mixer, parked as 104.

## Round 1 (user: all yes)

- Q1 method: splice the 103 fit's dac_dc group and filter group into main's `fitted.rs` separately, and run T2 on each splice.
- Q2 read-out: median snr and lsd, the two tunes, and the 10 tunes that move most.
- Q3: spliced fits are evidence of which group is responsible, not candidates; any fix needs a real fit and T2.

Results (branch `proto/105-t2-attribution`, `prototype/105-t2-attribution/`), median snr / lsd:

| Variant | snr | lsd | Notes |
|---|---|---|---|
| main | 13.07 | 2.82 | |
| A: dac_dc group from 103 | 13.74 | 3.15 | lsd worse on 75 of 119 subtunes |
| B: filter group from 103 | 11.34 | 3.36 | |
| Full 103 fit | 13.44 | 2.99 | lsd better on 46, worse on 34 |

Each half on its own is worse than the joint fit, so the two groups are coupled and splicing can't say which one is responsible. In every variant the losses cluster in Last_Ninja_3 and Hawkeye.

## Round 2 (user: all yes)

- Q1: stop splicing.
- Q2: per-stem lsd split into three bands (`stems.py`, output in `stems.txt`). Bias is the mean of reference minus sidra in dB, so positive means sidra is quieter.

Per-band bias above 2 kHz:

| Stem | main | 103 |
|---|---|---|
| Last_Ninja_3 #2, v1 | +0.30 dB (lsd 4.12) | +3.31 dB (lsd 5.84) |
| Hawkeye #10, v1 | +0.56 dB | +1.80 dB |

- In both tunes v1 dominates the mix and is routed through the low-pass at full resonance (`$D417 = $F1`, `$D418 = $1F`, per `sidra dump`).
- So the regression is in the filtered path: with the 103 fit's levels, a resonant low-pass loses high frequencies.
- The filter stimulus already covers LP/BP/HP at every resonance and FC (`stimuli.rs` `filter`), but only with full-scale noise at full envelope. The 103 fit lowers the voice zero/range (7.90/3.53 → 6.22/2.47), which moves the filter's nonlinear operating point to voltages the full-scale stimulus never visits.
- Hypothesis: the filter stage is under-constrained in input level. `log_psd` also removes a common offset.

## Round 3 (user: all yes)

Probe: `xtask/examples/probe105.rs` on the proto branch, output in `probe105.txt`. Voice 1 into the low-pass at resonance 0/8/15 and FC 256/1024/1792, oracle capture against each build's registry.

| Noise, sustain | main: snr / log-PSD | 103: snr / log-PSD |
|---|---|---|
| F | 7.98 / 1.57 | 5.65 / 2.16 |
| 8 | 4.79 / 2.70 | 3.35 / 2.64 |
| 4 | 3.33 / 2.67 | 2.53 / 4.97 |

- The 103 fit's low-pass error grows at low input level; main's stays flat.
- On this low-pass subset the 103 fit is worse even at full level, although over the whole filter stimulus it is better (0.809 against 0.902). The filter stage trades low-pass accuracy for band-pass/high-pass.
- The sawtooth rows are unusable: both builds score about 0 dB snr, most likely a phase or alignment artefact in the probe.

## Answer

The voice DC fit (issue 103) changes the voices' zero and range. That moves the filtered path to input levels the filter stimulus never covers, because it drives only full-scale noise.

- The filter stage is under-constrained in input level, so the T2 losses land in resonant low-pass voices (Last_Ninja_3, Hawkeye).
- Follow-up: "M5: filter stimulus across input levels" (106).
- Open question, not taken up: the probe's sawtooth comparison (about 0 dB snr for both builds), and whether a pitched waveform belongs in the filter stimulus.
