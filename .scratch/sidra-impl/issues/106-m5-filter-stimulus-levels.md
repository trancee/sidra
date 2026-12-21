# M5: filter stimulus across input levels

Type: slice
Status: claimed
Label: needs-triage
Milestone: M5
Blocked by: none

## What

The filter stage's stimulus (`xtask/src/fit/stimuli.rs` `filter`) drives voice 1 noise only at full sustain. Issue 105 showed that this leaves the filtered path under-constrained in input level.

The fit stalled in issue 103 moves the voices' zero and range. Once that stall is fixed, the low-pass error at sustain 4 almost doubles (log-PSD 4.97 against main's 2.67), and T2 loses resonant low-pass tunes: Warhawk #2 and Last_Ninja_3 #2 fail.

Add filtered noise at lower envelope levels (sustain 8 and 4) into LP/BP/HP over a subset of resonance × FC, so the filter fit sees the operating points the tunes use.

## Acceptance

- A `fit_stage` test at the filter stage seam: a filter fit with the new stimulus recovers a level-dependent truth that the full-scale stimulus cannot.
- A full refit and T2 with main's dac_dc procedure: no tier regression against main.
- The same with issue 103's procedure (branch `proto/103-voice-dc-climb`). If T2 passes, 103 is unblocked.

## Context

- Issue 105 (attribution, probe `xtask/examples/probe105.rs` on branch `proto/105-t2-attribution`).
- Issue 103 (parked).

## Round 1 (user: all yes)

- **Q1 (stimulus):** append voice 1 noise at sustain 8 and 4 into LP/BP/HP.
  - res {0, 5, 10, 15} × FC {0, 256, …, 1792, 2047}, 10 ms each, re-gated per level with decay 0.
  - The full-scale part is unchanged.
- **Q2 (test seam):** a coverage test in `xtask/tests/capture.rs`, "the filter sweep drives every mode at sustain F, 8 and 4".
  - No `fit_stage` recovery test: synthetic self-references stay identifiable from full scale alone, so it could not fail for the intended reason.
  - The behaviour is proved by a real refit and T2.
- **Q3 (verification):** refit and T2 with main's dac_dc procedure. It must not regress against main (13.07 / 2.82) and must not fail a new tune.
  - Then the same on a proto branch with issue 103's commits on top.
  - 106 ships with main's procedure.
  - 103 is unblocked only if its run passes T2.
- **Q4 (target):** the filter target stays at 0.6.

## Result 1: main's procedure with the level-varied stimulus

Coverage test red, then green (commit 32e253c on `feat/106-filter-stimulus-levels`).

Full fit:
- dac_dc 40.91 (main 41.28);
- filter 0.952, missed, on the larger stimulus (main 0.902 on the old one);
- distortion 24.46, missed.

Fitted values:
- voice DC 0x5D3 (main 0x5EC);
- voice zero/range 8.42/3.89 (main 7.90/3.53);
- the mixer and volume amps sit at their rail again (swing = centre);
- VCR vt 0.57 (main 0.76).

T2, against main's 13.07 / 2.82: median snr **13.22**, median lsd **3.11** (worse). Nine subtunes that pass on main now fail:
- Green_Beret #4, #5, #7;
- Last_Ninja_2 #8;
- Last_Ninja_3 #2;
- Platoon #7, #8;
- Rambo #2, #7.

All fail on lsd. Most of them miss narrowly, and against vsid.

By Q3 this regresses, so I'm asking before going further.

## Result 2: the level-varied stimulus with 103's procedure (Q3 step 2)

The user chose step 2. The work is on branch `proto/106-with-103`:
- 106's stimulus, plus 103's three commits (the logistic swing only in `dac_dc`, and the voice DC climb).
- Fit, T2 log and per-tune metrics are in `prototype/106-with-103/` (543086e).

The first run panicked after about 2 h: `levels` let the amp centre reach VDD, because `VDD - f64::EPSILON == VDD`. That bug is fixed on main by PR #79, test first, with no change to fitted output.

Full fit:
- dac_dc 41.02, then 41.37 after the second pass;
- filter **0.876**, missed (106 alone 0.952, main 0.902);
- distortion 19.15, missed, so it falls back at runtime.

T2 against main:
- Median snr is **13.50** (main 13.07); median lsd is **3.00** (main 2.82, gate 2.75).
- Per tune, it beats main on 77/119 lsd and 88/119 snr. Against vsid, 72/119 lsd and 88/119 snr. 106 alone managed 33/119 lsd.
- Four known failures now pass: Last_Ninja_2 #11, Ocean_Loader_1 #1, Ocean_Loader_2 #1, Supremacy #3.
- Two subtunes that pass on main now fail:
  - Last_Ninja_3 #2: `env_act_max_db` 5.41, which also crosses the 5.00 floor.
  - Warhawk #2: `env_act_p95_max_db` 2.70 against 2.67, the same miss as 103 alone.
- Largest lsd losses: Last_Ninja_3 #9 **+5.42**, Miami_Vice #1 +1.50, Last_Ninja_3 #8 +1.38, Cybernoid #2 +1.35.

Verdict:
- 103's procedure fixes most of what 106's stimulus broke, and the pair is better than main on most tunes.
- It can't ship: two new failures (one at the floor), a worse median lsd, and the outliers. The policy forbids weakening `t2-known.toml`.
- The losses cluster in Last_Ninja_3, the resonant-LP tune of issue 105.

## Result 3: outlier diagnosis (no refit)

The user chose to diagnose the outliers. Tools and output are on `proto/106-with-103`, in `prototype/106-with-103/` (b76be37):
- `stems106.py` gives per-stem, per-band lsd for main and the combo;
- `excess106.py` gives unscaled band powers;
- `peak106.py` gives 1/6-octave stem spectra.

Two separate mechanisms, neither a level error.

1. **Last_Ninja_3 #9 (+5.4 dB lsd) is an alignment artefact.**
   - The combo's fitted drift is **−61 ppm**; every other tune and build sits at +193…+219 ppm.
   - The warp latched onto a wrong solution and the render decorrelated: gain 0.13, snr 0.09.
   - Undoing the gain, the unscaled band powers match reSIDfp within 2 dB. The v2 stem's 1/6-octave spectrum matches within 1 dB in both builds.
   - On main too, Last_Ninja_3 #9 and #8 barely correlate with reSIDfp: snr about 1 dB, and #8's lag is +414 against the usual −546.
   - So their reSIDfp lsd measures alignment, not timbre. Against vsid, #9 still loses 2.3 → 3.1.
2. **Last_Ninja_3 #2 is a real low-cutoff shift.**
   - v1 goes through LP at resonance 15 with `$D416` around 44–55 (FC11 about 350–440).
   - The combo's v1 spectrum peaks at 1796 Hz against reSIDfp's 1425 (main 1425), a third of an octave too high: −1.1 dB below 1 kHz and +1.5…+2.9 dB above 2.5 kHz.
   - The fit lowered VCR vt (0.76 → 0.55) and raised n (0.66 → 0.75), lifting the bottom of the cutoff curve.
   - The filter stimulus samples FC at 0, 256, 512 …, so nothing constrains FC11 350–440 at resonance 15.

Miami_Vice #1 and Cybernoid #2 lose snr (8.0 → 6.4 and 12.2 → 8.3) with a matching mix spectrum. This is not diagnosed further.
