# M5: filter stimulus at low cutoff and high resonance

Type: slice
Status: claimed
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
