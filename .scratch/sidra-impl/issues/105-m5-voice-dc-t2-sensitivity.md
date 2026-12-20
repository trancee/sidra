# M5: T2 worsens as the dac_dc voice DC fit converges

Type: investigation
Status: claimed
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
