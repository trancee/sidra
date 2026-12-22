# M5: filter stimulus at low cutoff and high resonance

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

The filter stage's stimulus samples FC11 at 0, 256, 512 …, 1792 and 2047. Last_Ninja_3 #2 drives v1 through LP at resonance 15 with FC11 around 350–440, a region nothing constrains.

Issue 106's combo fit (106's stimulus plus 103's procedure) lowered VCR vt from 0.76 to 0.55 and raised n from 0.66 to 0.75. The LP peak there moved a third of an octave up (1796 Hz against reSIDfp's 1425), and Last_Ninja_3 #2 started failing (issue 106, result 3).

Add denser low-FC points at high resonance (for example FC11 64…448 in steps of 64, at resonance 15 and 10, LP and BP), so the fit sees the low end of the cutoff curve where tunes use it.

## Acceptance

- A coverage test in `xtask/tests/capture.rs`: red, then green.
- Refit and T2 on top of `proto/106-with-103`: Last_Ninja_3 #2's LP peak is back within the reference's 1/6-octave band, and no tier regresses against main. If it passes, 103 and 106 ship together.

## Context

- Issue 106 (results 2–3), issue 103 (parked), issue 105.
- Blocked by 107, so that its T2 judges alignment-robustly.
