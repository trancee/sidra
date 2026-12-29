# M5: quiet direct-path level

Type: slice
Status: resolved
Label: wontfix
Milestone: M5
Blocked by: none

## What

A 220 Hz triangle on voice 1, routed past the filter and re-gated at a lower sustain, plays about 2 dB quieter in sidra than in reSIDfp relative to its full-level segment. Sustain 8: oracle −5.60 dB, sidra −7.75 dB (main). Sustain 2: oracle −17.01 dB, sidra −19.10 dB (main). reSIDfp's ratios match the ideal envelope ratio (0x88/0xFF = −5.46 dB, 0x22/0xFF = −17.5 dB) within 0.5 dB. The probe is `xtask/tests/proto95_balance.rs` on branch `proto/95-balance` (issue 95).

env_dac's metric scores release levels relative to the release's highest code, at volume 15 and 7, so a level error that is uniform over the lower codes, or one that comes from the mixer's or volume amp's response to the voice's swing rather than from the envelope DAC, may not show in it.

## Acceptance

- [ ] Cause located: envelope DAC, voice DC/swing through the mixer, or the volume amp.
- [ ] The sustain 8 and 2 direct levels sit within 0.5 dB of reSIDfp's.
- [ ] `verify t2` doesn't regress.

## Answer

Not a defect: a measurement artifact. The probe read 12 000 cycles after each re-gate, while the board's DC-blocking high-pass still settled from the gate's DC step. Measured 200 000 cycles on (`proto95_settled.rs`, `proto/95-balance`), the direct level relative to full sustain is sustain 8: oracle −6.38, sidra −6.18 (main) / −6.19 (rejected refit); sustain 2: oracle −16.80, sidra −16.72 / −16.73, within 0.2 dB.
