# PROTOTYPE — issue 90: 6581 mixer/volume DC structure (throwaway)

Question: why does the distortion stage miss 40 dB, and which die-justifiable structure fixes it?

## Probes (`probe90.rs`, `inv.py`)
HP-inverted static levels, oracle vs sidra (k units):

| Routing (vol 0→15 step) | Oracle | sidra (main) |
|---|---|---|
| filt 07, mode 0 (EXT only direct) | 7.0 | 0 |
| filt 00 (silent voices + EXT direct) | 14.4 | 13.3 |
| filt 0F (mixer empty) | −23.2 | 0 |
| filt 08 (EXT filtered) | 12.4 | 14.7 |

Verdict: the oracle has a voice-independent mixer/volume DC and an EXT IN bias; sidra
had neither, so dac_dc inflated the voice zero (≈1.8×) and over-drove the filter.

## Structure tried (source diff on this branch)
Separate volume amp (`vol_amp`, own centre/gain/swing) and EXT IN bias (`ext_in`).
`fitdc90.rs` evaluates SNR per group for parameter vectors on stdin; `nmdc3.py` runs NM.

| Objective | distortion | dac+dc | static probe |
|---|---|---|---|
| main (fitted filter) | 8.7 | 36.2 | 4.4 |
| dist + ½ dac/dc | 23.1 | 39.8 | 4.4 |
| + static probe | 13.8–19 | 28–40 | ≤17 |

Volume-step table reproduced (incl. −23 k). Remaining mismatch: direct full-voice
increments are ~½ the oracle's relative to the DC offsets; freeing mix/vol feedback ratios
did not help. 40 dB is out of reach with this structure. Decision: adopt; follow-up for the
voice-increment mismatch.
