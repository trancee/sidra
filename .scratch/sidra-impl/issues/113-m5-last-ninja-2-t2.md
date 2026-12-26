# M5: Last Ninja 2 T2 failures

Type: slice
Status: open
Label: needs-triage
Milestone: M5
Blocked by: none

## What

Ten Last Ninja 2 subtunes are `[[known]]` T2 failures. All are judged against vsid; #3, #6, #8 and #11 pass. Read-only diagnosis splits them into three groups.

### A. Envelope-only misses: #5, #9, #13 (a reference artefact)

| Subtune | `env_act_max` / `env_act_p95_max` (spread) |
|---|---|
| 5 | 1.97 (1.53) / 9.28 (3.73) |
| 9 | — / 6.64 (4.14) |
| 13 | 2.35 (1.57) / 10.08 (3.57) |

vsid renders no stems, so the vsid-side envelope metric compares sidra's stems with reSIDfp's, warped by the mix fit (`metrics.py` `sidra_row`). sidplayfp's driver timing differs from vsid's, which sidra follows (spec §3.7). That offsets single voices, with v1 the worst. A per-voice lag search against the reSIDfp stems finds:

- **#5:** v1 is best at +1 ms, p95 9.28 → 4.28.
- **#9:** v1 is best at +1 ms, p95 6.64 → 4.88.
- **#13:** v1 and v3 are best at +3 ms, p95 10.08 → 2.10 and 2.92 → 1.70.
- **v2:** best at 0 ms in all three.

At the mix level, sidra's envelope follows vsid more closely than vsid follows reSIDfp. Mean/p95 envelope error in dB:

| Subtune | sidra~vsid | sidra~reSIDfp | vsid~reSIDfp | reSID~reSIDfp |
|---|---|---|---|---|
| 5 | 0.37/1.00 | 0.83/2.40 | 0.75/2.25 | 0.22/0.58 |
| 9 | 0.75/2.18 | 1.00/3.18 | 0.91/3.21 | 0.35/1.26 |
| 13 | 0.52/1.39 | 1.51/3.93 | 1.30/3.53 | 0.20/0.58 |

vsid 3.10 has no voice-mute option (`vsid -help`), so vsid stems aren't available. Fixing this needs a spec §4.3 and metric change. One option is to align each stem individually (bounded lag search) for the `vice_env_*` metrics; another is to judge the envelope on the vsid mix. Either is a gate-method change, so it needs explicit approval.

### B. #4: uncorrelated with every reference

- **Scores (snr/lsd):** sidra~vsid 2.17/6.53, sidra~reSIDfp 2.09/6.58, vsid~reSIDfp 1.38/7.96, reSID~reSIDfp 13.29/2.23.
- **Per stem against reSIDfp:** v1 1.71 dB and v2 2.25 dB, against 10.56 and 21.99 for reSID. v3 matches (10.07 dB).
- **Write stream:** T0 exempts #4 from write 57 (§3.1: vsid's pushes, RMW writes and IRQ entry under BA differ from hardware). #1 and #10 are exempt too, but still correlate.
- **Activity:** #4's v1 writes its control register about 3,400 times in 60 s, mostly pulse and gate toggles, with 500 noise writes. This is the densest of the subtunes checked.
- **Cause:** open. A candidate is that the T0-exempt cycle offsets meet timing-sensitive gate and waveform toggling (ADSR rate-counter phase, noise LFSR state). That needs a cycle-level comparison of the sidra and vsid streams around write 57.

### C. Small lsd misses: #1, #2, #7, #10, #12 (an analog-model residual)

sidra~vsid lsd is 3.52, 2.60, 2.98, 2.97 and 2.67, while the spread gates sit at 2.41–2.85. The snr of these subtunes is fine (12–18 dB).

- **Not timing:** the sidra~vsid lag is constant (−27/−28 samples, 1 s windows over 60 s).
- **Not vsid's sampling:** `-residsamp 2` reproduces the cached references exactly. Fast sampling (`-residsamp 0`) gives lsd 6.9–7.5.
- **Band breakdown:** the per-band RMS log-spectral difference is 2–3.7 dB across 125 Hz–12 kHz with near-zero mean, against 0.4–1.3 dB for reSID~reSIDfp. It is broadband per-frame level variation, not a spectral tilt.
- **Cause:** the open 6581 analog fit gaps (issues 87–90 and successors). Without vsid stems this can't be pinned to a voice or waveform.

## Next

1. ~~**A:**~~ done in PR #85 (see Result A).
2. **B:** cycle-level diagnosis of #4 around write 57.
3. **C:** check whether the same residual appears in Forbidden Forest's remaining misses and Hawkeye's, which would suggest a shared fit target.

## Result A (branch `feat/113-vice-env-voice-lag`)

The approved design:

- **Scope:** the vsid-side `vice_env_*` metrics only.
- **Lag:** the cross-correlation of the 1 ms RMS envelopes, not a minimization of the error itself.
- **Bound:** ±5 ms.

Implementation:

- `metrics.py` adds `envelope_lag`, and `envelopes(..., voice_lag=True)` in `sidra_row`.
- `test_metrics.py` adds `EnvelopeLag`: a 3 ms delay gives −144 samples, and an 8 ms delay stays within the bound.
- Spec §4.3 is amended.

Outcome:

- Last Ninja 2 #13 and Rambo #1 pass and were removed from `t2-known.toml` (79 → 77 entries). The next `verify t2` passes (rc 0; medians snr 14.52, lsd 2.66).
- No subtune that passed before fails now.
- #5 (p95 4.28 against 3.73) and #9 (4.88 against 4.14) still miss on v1, even aligned. They keep their entries, together with groups B and C.

## Result C (read-only): the residual across Forbidden Forest, Hawkeye and Last Ninja 2

Scope: all 94 vsid-judged subtunes, sidra's mix against the vsid mix.

### The signature is shared

- **Per band:** failing subtunes have a per-band RMS log-spectral difference of 2.6–3.2 dB from 125 Hz to 12 kHz, with a small mean bias (+0.6 to +0.8 dB, vsid above sidra). Passing subtunes have about 2 dB and +0.1 dB. Forbidden Forest, Hawkeye and Last Ninja 2 failures all show it.
- **Quiet bins:** the error grows as the reference bin gets quieter. It's under 0.5 dB within 30 dB of the peak and 3–5 dB RMS at 40–70 dB below. reSID against reSIDfp shows a similar rising bias, so the bias alone is not specific to sidra.
- **Steady state:** stable frames (the third with the least spectral change) still carry the error. Failing subtunes score 2.7–3.4 there, passing ones 1.1–2.3. It's not transients or timing.

### Engine comparison (stable-frame lsd)

| Pair | Failing | Passing |
|---|---|---|
| sidra~vsid | 0.3–1.7 dB above reSID~reSIDfp | within ~0.4 dB of reSID~reSIDfp |
| sidra~reSIDfp | ≈ vsid~reSIDfp (driver timing) | ≈ vsid~reSIDfp |

| Subtune | sidra~vsid | reSID~reSIDfp |
|---|---|---|
| Forbidden Forest #2 | 2.74 | 1.88 |
| Hawkeye #3 | 3.10 | 2.13 |
| Hawkeye #8 | 3.40 | 1.72 |
| Last Ninja 2 #1 | 3.16 | 1.87 |

In these passages, sidra's steady timbre is further from reSID than reSIDfp's is.

### Ruled out

- **Noise:** frames where noise dominates a stem are rare and score lower, not higher.
- **Timing:** see group C above.
- **vsid's sampling method:** see group C above.

### By voice state

sidra's write stream gives each voice's waveform and filter routing per frame. This covers the stable half of the frames of 43 failing and 22 passing subtunes from Forbidden Forest, Hawkeye, Last Ninja 1 and 2, Platoon and Green Beret.

| State | Fail: with / without | Pass: with / without |
|---|---|---|
| Pulse (89 % / 85 % of frames) | 2.85 / 2.72 | 2.06 / 1.83 |
| Noise | 3.09 / 2.78 | 2.26 / 1.93 |
| Filtered voice | 3.14 / 2.73 | 2.05 / 2.02 |
| Saw only | 2.61 / 2.93 | 1.78 / 2.12 |
| Triangle only | 2.65 / 2.91 | 2.09 / 2.00 |
| Combined waveform (< 1 % of frames) | 5.25 / 2.83 | 4.58 / 2.01 |

- Failing subtunes sit about 0.7 dB above passing ones in every category, even without pulse or filter. The residual is not tied to one waveform.
- Filter routing adds about 0.4 dB only in the failing subtunes.
- Combined waveforms are poor but too rare to matter.

### Wizball is a separate cluster

It has a +2 to +5 dB bias at every level and in every band: vsid is broadly louder than sidra in the failing frames, which points to a filter or mixer difference. It needs its own diagnosis.

### Conclusion

The residual is shared and steady-state, but no single fit target was found. The leads, in order:

1. The filter-routed share (+0.4 dB).
2. The quiet-bin content, 40–70 dB below the peak: waveform-DAC or mixer nonlinearity relative to reSID.
3. Combined waveforms, which are rare.
