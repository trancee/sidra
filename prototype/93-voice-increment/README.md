# PROTOTYPE — issue 93: 6581 distortion gap (throwaway)

Question: why does the distortion stage stall at ~16.8 dB SNR (target 40), and does a die-justified mixer
structure close it?

## Probes
- `xtask/examples/mix93.rs` + `mixtab.py`: static mixer levels by FILT routing, voice count and volume.
- `xtask/examples/env93.rs`: one direct voice's level by waveform and envelope.
- `kcl.py`, `kcl2.py`, `post.py`: one-node KCL mixer fits to the 32 static levels.
- `xtask/examples/fit93.rs`: distortion stage alone from `fitted.rs` values (`TAIL93=1` adds amp tails).
- `xtask/examples/seg93.rs`: residual share per stimulus segment.
- Prototype `Amp.tail` (linear slope past the tanh knee) in registry/tables/stage.

## Findings
1. Oracle static levels (k, relative to vol 0): empty mixer −23.1; 1–4 silent inputs 6.9 / 9.9 / 12.3 / 14.2.
   EXT IN equals a silent voice. A full voice adds ~6.2 (n ≤ 2) down to 5.3 (n = 4); the per-voice swing is
   independent of input count (no node loading); compression tracks output level.
2. One-node KCL fits to those 32 levels: tanh 1.63k rms; tanh + linear tail 0.25k rms, but only with
   ρ = Rf/Rin ≈ 0.13; with the die's ρ = 1.41 it is 1.21k.
3. Re-running only the distortion stage from `fitted.rs` reaches **19.8 dB** (no structure change): the chained
   pipeline sits in a local minimum. With the tail it reaches 19.3 dB; Nelder–Mead collapses the mixer gain
   to ~0.3–0.6 (near linear) instead of finding the saturated basin.
4. ~55 % of the residual is in the **empty-mixer** segments (FILT 0F/08, no mode bit, vol F/8), where the oracle
   drops ~23k and the sim stays flat (`Amp::solve` with no inputs self-biases at the centre).

## Verdict
The tail alone does not close the gap; a local search cannot reach it. The dominant error is the empty-mixer
level, which needs the inputs' DC far from the mixer centre (saturated first input, finite tail), seeded by a
static-level pre-fit rather than from the current point. The die ratio ρ = 1.41 conflicts with the static levels.

## Follow-up: static-level seeding (`xtask/examples/pre93.rs`)
- Multi-start pre-fit on 60 DC-structure segment means: rms 6.0k → 1.5k (inputs ~1.5 V above mixer centre).
- Distortion SNR from that seed is 15.6 dB; the distortion search from it ends at **19.7 dB**, the same as the
  unseeded refit (19.8). Again the mixer collapses to near-linear (gain ~0.5) and the vol amp to a pure tail.
- The residual of the 19.8 dB fit (`seg93.rs`) is no longer the empty mixer. It is spread out:
  - direct saw AC is about 0.6× the oracle's, while low-pass saw AC is about 1.2× (a direct-vs-filter path gain error of about 2×);
  - DC offsets of 1–3k remain in the full-voice static segments.
- Verdict: seeding does not beat the local search; the remaining gap is the direct/filter path gain ratio
  (the mode resistor and the placeholder filter levels) plus the static DC, not the amp curve.

## Follow-up: free the mode resistor (`MODE93=1 TAIL93=1 FROM198=1 fit93`)
- Distortion **23.16 dB** (from 19.8), mode resistor 522 kΩ vs the die's 251.5 kΩ (2.07×), which halves the
  filtered path's gain, matching the ~2× direct/filtered ratio error above. The mixer is still near linear
  (gain 0.17); the vol amp keeps a small tail (0.05).
- 2× the die resistor is not die-justified on its own. The likelier cause is the filter path's absolute level
  (placeholder filter amp / voice resistor; the filter stage fits a log-PSD and the board high-pass absorbs DC),
  which this ratio stands in for.

## Correction: probes used the pre-fit filter
`Params::of` only takes `Fitted` values, so the probes above ran the *pre-fit* filter (voice resistor 328.8),
while the fit chain runs the filter stage's (placeholder) values (voice resistor 143). With those (`filt93.rs`,
`fitted_filter`):
- filter log-PSD at voice resistor 143 / 300 / 500 / 755: 0.92 / 1.93 / 2.46 / 2.71 dB, so the filter stage
  pins it at 143 and it can't carry the distortion's level;
- distortion refit alone: **16.5 dB** (no gain: the earlier "+3 dB restart" was the filter values, not a local minimum);
- distortion with the mode resistor (and tails) free: **19.7 dB**, mode 572 kΩ.
- The mode resistor only scales the filtered path into the mixer, which `log_psd_db`'s offset removal ignores,
  so freeing it in the distortion stage does not disturb the filter fit.
