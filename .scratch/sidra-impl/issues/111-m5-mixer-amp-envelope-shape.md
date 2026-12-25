# M5: mixer amp envelope shape (Warhawk #2)

Type: slice
Status: claimed
Label: needs-triage
Milestone: M5
Blocked by: none

## What

T2 judges Warhawk #2 (unfiltered) on `vice_env_act_p95_max_db`, sidra's stems against reSIDfp's at a loudness-matched gain, with a spread limit of 2.67 dB. Main before issue 108 passed by 0.03 dB (2.64). Every refit since issue 103 misses it:

| Build | Value |
| --- | --- |
| 103 | 2.71 |
| 106+103 | 2.70 |
| 108vt | 2.68 |
| 109alt | 2.85 |
| 108 as merged | 2.70 |

Issue 108's investigation (`.cache` probe, renders of main and 108):
- All three voices worsen uniformly: p95 +0.06–0.07 dB, mean +0.02 dB.
- Each stem's level matches reSIDfp within 0.4 %.
- The cause is dac_dc refitting the shared mixer amp (gain 2.14 → 2.02, centre 6.55 → 6.61), which reshapes the compression all voices go through.

The fit has no stimulus that pins the envelope shape through the mixer amp's compression. Listed as a known failure under this issue by explicit user approval (issue 108, round 9).

## Acceptance

- Warhawk #2 passes T2 again, and its `t2-known.toml` entry is removed.
- No other tier regresses.
