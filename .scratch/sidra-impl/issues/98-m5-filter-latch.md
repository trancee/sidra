# Stop the 6581 filter latching silent under the fitted voices' DC

Type: slice
Status: resolved
Label: needs-triage
Milestone: M5
Blocked by: none

## What

17 T2 subtunes score SNR ≈ 0 (issue 39 triage). Among them, Wizball #2 goes silent after about 1 s, while the player keeps writing to the SID and the reference plays on. A `sidra dump` replayed into `Sid` (prototype on `proto/98-latch`) reproduces the problem deterministically, and so does a plain `sidra render`.

The cause is in the runtime parameter mix. The runtime takes the fitted dac_dc levels, including the voices' zero at 8.66 V and the mixer amp centre at 7.02 V. The filter stage still misses its target, so the filter amp keeps its pre-fit 6.0 V centre. The result:

- With all voices and EXT IN filtered (`$D417=$x7`), the silent voices' DC pins the HP summer.
- Both integrators then saturate at the rails, each with its input node at its input voltage.
- The VCR current is zero, so the filter freezes and stays silent.

Minimal repro: `$D418=$1F`, `$D417=$F7`, `$D416=$96`, then a gated saw on voice 1.

## Resolution

- The unfitted filter amp centres on the fitted mixer amp's centre, since it is the same op-amp design. It keeps its pre-fit gain and swing.
- The pre-fit VCR threshold shifts by Δ·(w − n), where Δ is the centre shift, w is the BP gate's input weight `g0/(g0+g1)` and n is the slope factor. This keeps the integrators' gate overdrive, and so the cutoff, about the new rest point. Without the shift the cutoff drops (the HP tilt at FC 512 goes from −19.8 to −10.4 dB); with it, the noise tilts match the old values within 0.3 dB.
- The change is to the runtime composition only (`DIE_6581_FILTER`). The fit chain still starts from `DIE_6581_PREFIT`, so `fit --check` is unaffected.

Ruled out:

- A filter-amp `tail`: it leaks a little signal past the latch but does not break it.

## Acceptance criteria

- [x] A 6581 with every voice and EXT IN filtered passes a saw (`tests/filter.rs`).
- [x] An unfitted filter amp centres on the mixer amp and keeps its pre-fit shape (`tests/registry.rs`).
- [x] T2: the latched subtunes recover. No known entry starts passing; two new narrow misses are listed as known (issue 98).

## Outcome

T2 (`cargo xtask verify t2`) before and after:

| Measure | Before | After |
| --- | --- | --- |
| median snr_db (gate ≥ 10.7) | 7.26 | 7.59 |
| median lsd_db (gate ≤ 2.75) | 4.49 | 4.54 |
| Green_Beret #1 snr / lsd | 3.11 / 7.98 | 5.82 / 4.86 |
| Cybernoid #1 snr | 7.89 | 10.19 |
| Hawkeye #3 snr | 7.27 | 9.22 |
| Last_Ninja_3 #5 lsd (already catastrophic) | 15.16 | 20.63 |

- Wizball #2 now plays at the reference's per-second loudness (about 70 dB), instead of going silent after 1 s. Its SNR stays ≈ 0 and its per-voice envelope errors are about 26 dB. It now belongs to the loudness-matched but uncorrelated class (Rambo #1, Platoon #3, Green Beret #9), which this fix does not address.
- New narrow LSD misses, now listed as known: Ocean_Loader_1 #1 (2.26 vs ≤ 2.24) and Ocean_Loader_2 #1 (2.34 vs ≤ 2.33).
