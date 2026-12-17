# Raise the 6581 resonance rise at high cutoffs

Type: slice
Status: claimed
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Split from issue 101. The RES 15 band-pass peak's rise over RES 0 (noise on voice 3, `$D417=$F4`/`$04`, below 20 kHz) grows with fc in reSIDfp but stays flat in sidra:

| fc | 1024 | 1280 | 1536 | 1792 | 2047 |
| --- | --- | --- | --- | --- | --- |
| reSIDfp | 10.1 dB | 10.6 dB | 11.8 dB | 13.7 dB | 13.3 dB |
| sidra | 9.9 dB | 9.5 dB | 10.0 dB | 10.7 dB | 9.0 dB |

No single parameter gives the slope: the filter amp gain, `hp_res` and `hp_feedback` shift the rise uniformly, and θ and the fc ceiling leave it alone (`proto/101-fc-ceiling`). A structural cause needs its own prototype.

Issue 101's refit also left the mid-range BP peak high: fc 768 peaks at 5.77 kHz against 5.3 kHz (+8.9%) and fc 1024 at 8.66 kHz against 7.7 kHz (+12.5%). On main both were within 3.1%.

## Acceptance criteria

- [ ] The RES 15 rise is within 1.5 dB of reSIDfp's for fc 1024–2047.
- [ ] The 6581 BP peak is within ±10% of reSIDfp's at fc 768 and 1024.
- [ ] No new T2 failures; `cargo xtask fit --check` passes.
