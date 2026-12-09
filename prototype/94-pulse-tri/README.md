# PROTOTYPE — issue 94 pulse+tri combined-waveform structure (throwaway)

Data: `pulse_tri.txt` is the oracle's OSC3 per 12-bit AND (decimal key, OSC3, sample count), from
issue 88's `probe88` (`.cache/diag88`). Scripts run from the repo root with `.tools/venv/bin/python`.

- `look.py`: binary tables. `prefix.py`: OSC3 is the AND's top bits down to a cut in 2041/2048 keys.
- `sep.py`, `shape.py`: LP separability of per-bit survival; minimum-L1 exact profile.
- `param.py`, `relax.py`, `shapes2.py`: which compact forms stay exact. `snr.py`: OSC3 SNR.

Verdict:
- 40 dB OSC3 SNR allows less than one wrong MSB sample, so the rule must be exact.
- Exact: a 1-bit survives iff the summed pull of the 0-bits around it, weighted by **signed
  distance** (one shared weight per distance: 7 above, 11 below), stays under a **per-bit
  threshold linear in the bit index** (20 parameters). Constant threshold: not exact.
- Min-L1 profile: above ≈ 204, 199, 192, 184, 179, 174, 108 (slow fall); below ≈ 172, 146, 124,
  112, 100, 90, 80, 74, 66, 62 (≈ ×0.89/step); thresholds ≈ 489 → 453 (bits 4 → 10), 385 at bit 11.
- Not exact: geometric/offset-geometric/power/linear/quadratic/double-geometric sides with linear
  or linear+MSB thresholds; geometric both sides gives 15.9 dB. A geometric above side is exact only
  with 8 free thresholds and a free below side.
- The profile family contains issue 88's asymmetric pull-down (saw+tri stays exact).
- Exactly separable data means a perceptron finds an exact rule deterministically (no LP solver).
