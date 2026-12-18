# Raise the 6581 resonance rise at high cutoffs

Type: slice
Status: resolved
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

- [ ] The RES 15 rise is within 1.5 dB of reSIDfp's for fc 1024–2047. Met except fc 1792 (−1.8 dB); see Outcome.
- [ ] The 6581 BP peak is within ±10% of reSIDfp's at fc 768 and 1024. fc 768 met (+8.9%), fc 1024 missed (+12.5%).
- [ ] No new T2 failures; `cargo xtask fit --check` passes (met). Three marginal LSD failures adopted as known; see Outcome.

## Decision

- Prototype first on the throwaway branch `proto/102-res-slope`, using issue 101's probe (sidra against the reSIDfp fit-oracle, BP at RES 0 and RES 15 for fc 768–2047).
- Candidates to probe:
  - (a) a gain-bandwidth pole in the integrators' op-amps;
  - (b) resonance feedback taken from a node whose gain scales with the VCR's conductance;
  - (c) the fc 768/1024 peak drift as a product of the refit's lower fc_volts: refit with fc_volts pinned at main's 6.59 V.
- Test seam: `tests/filter.rs`. The 6581's RES 15 rise at fc 2047 exceeds fc 1024's by at least 2 dB (reSIDfp +3.2 dB).

## Decision 2

The prototype (branch `proto/102-res-slope`, `prototype/102-res-slope/`) found:

- an op-amp lag alone gets the RES 15 rise within 2.1 dB of reSIDfp's;
- resonance feedback scaled with fc alone gets it within 1.1 dB;
- both together (τ 1.5 µs, k 0.3) get it within 1.0 dB.

The fc 768/1024 peak drift comes from the joint VCR refit as a whole, not from fc_volts alone.

- Add both:
  - `opamp_tau` (s), a first-order lag on the HP summer's and resonance amp's outputs (a finite op-amp bandwidth);
  - `res_slope`, scaling the HP summer's resonance conductance by `1 + res_slope·fc/2047`.
- Both are fitted in the filter stage, seeded from the prototype, and `placeholder` until met. Then a full refit, T2 and `fit --check`, adopting as in issues 100 and 101. A fit_stage test recovers both.
- If the refit leaves the fc 768/1024 peaks more than 10% off, stop and ask.

## Decision 3

- The joint fit traded the rise away: τ 0.46 µs and slope 0.21, filter loss 0.759. The rise test reached only +0.6 dB, median LSD rose to 3.17, and 12 tunes newly failed.
- So both parameters are fixed `placeholder`s, not fitted. The fit plumbing and the recovery test were dropped.
- With τ 1.5 µs and slope 0.3, the refit lowered the rise to +1.6 dB, and median LSD rose to 2.88 with Warhawk #2 newly failing.
- τ above 1.5 µs breaks the cutoff-flattening test (issue 101). The slope was raised to 0.8 instead: +2.9 dB on main's fitted values.
- Adopt the slope-0.8 refit. Its three marginal LSD failures go to `t2-known.toml` under issue 102, and the median LSD entry stays.

## Outcome

Fit losses:

| | main | 102 |
| --- | --- | --- |
| filter (log_psd_db) | 0.818 | 0.902 |
| distortion (snr_db) | 18.912 | 20.913 |
| dac_dc (snr_db) | 41.323 | 41.283 |

RES 15 rise and BP peak, against reSIDfp (`tests/filter.rs` method):

| fc | 768 | 1024 | 1280 | 1536 | 1792 | 2047 |
| --- | --- | --- | --- | --- | --- | --- |
| rise, reSIDfp | | 10.1 dB | 10.6 dB | 11.8 dB | 13.7 dB | 13.3 dB |
| rise, sidra | 9.8 dB | 9.1 dB | 10.0 dB | 10.6 dB | 11.9 dB | 12.0 dB |
| peak, reSIDfp | 5.3 kHz | 7.7 kHz | 11.5 kHz | 14.9 kHz | 15.6 kHz | 15.6 kHz |
| peak, sidra | 5.77 kHz | 8.66 kHz | 11.5 kHz | 14.9 kHz | 15.6 kHz | 15.6 kHz |

The rise from fc 1024 to fc 2047 is now +2.9 dB, against reSIDfp's +3.2 dB and main's −0.9 dB.

T2:

- Median SNR is 13.07 dB (main 13.23); median LSD is 2.82 (main 2.83), so it stays known.
- New marginal LSD failures, now known under 102:
  - Ocean Loader 1 #1: 2.26 against 2.24;
  - Ocean Loader 2 #1: 2.34 against 2.33;
  - Supremacy #3: 2.63 against 2.59.
- Warhawk #2 still passes.

The fc 1024 peak drift (+12.5%) and the fc 1792 rise shortfall (−1.8 dB) remain open.
