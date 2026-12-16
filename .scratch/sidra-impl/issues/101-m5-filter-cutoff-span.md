# Match the 6581 filter's resonance and top-end cutoff at high fc

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

After issue 100, sidra's 6581 cutoff curve tracks reSIDfp's up to fc 1792 (band-pass peak with noise on voice 3, `$D417=$F4`, measured below 20 kHz). Two gaps remain at high fc:

| fc | reSIDfp peak (gain) | sidra peak (gain) |
| --- | --- | --- |
| 768 | 5.3 kHz (4.6 dB) | 5.3 kHz (3.8 dB) |
| 1024 | 7.7 kHz (3.9 dB) | 7.9 kHz (2.4 dB) |
| 1280 | 11.5 kHz (4.6 dB) | 11.5 kHz (2.3 dB) |
| 1536 | 14.9 kHz (7.1 dB) | 14.9 kHz (3.2 dB) |
| 1792 | 15.6 kHz (7.4 dB) | 15.6 kHz (2.8 dB) |
| 2047 | 15.6 kHz (6.4 dB) | 19.5 kHz (1.3 dB) |

- Resonance gain is 3–5 dB below reSIDfp's from fc 1024 up.
- The cutoff doesn't flatten at the top: fc 2047 peaks at 19.5 kHz against 15.6 kHz.

RES 15 rise over RES 0 at the peak: reSIDfp 11.8/13.7/13.3 dB at fc 1536/1792/2047, sidra 10.0/10.7/9.0 dB. sidra's RES 0 passband is also 1–2 dB lower above fc 1024.

## Decision

- Prototype first, on a throwaway branch, to find the structural cause of the missing top-end flattening (candidates: fc DAC buffer saturation, a VCR gate-voltage ceiling), then fit.
- Test seam: `tests/filter.rs`. The 6581 band-pass peak at fc 2047 is no more than 10% above fc 1792's, and the RES 15 rise at fc 1792 is at least 12 dB (expected values from the reSIDfp measurement above).

## Acceptance criteria

- [ ] Within 20 kHz, the 6581 BP peak is within ±10% of reSIDfp's for fc 0–2047, and the RES 15 rise is within 1.5 dB.
- [ ] The `tests/filter.rs` flattening and resonance test passes.
- [ ] No new T2 failures, and adoption doesn't regress T2. `cargo xtask fit --check` passes.
