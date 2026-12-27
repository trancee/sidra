# M5: Last Ninja 2 T2 failures

Type: slice
Status: claimed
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
- **Cause:** found. See Result B: it's the reference's write timing, not the chip.

### C. Small lsd misses: #1, #2, #7, #10, #12 (an analog-model residual)

sidra~vsid lsd is 3.52, 2.60, 2.98, 2.97 and 2.67, while the spread gates sit at 2.41–2.85. The snr of these subtunes is fine (12–18 dB).

- **Not timing:** the sidra~vsid lag is constant (−27/−28 samples, 1 s windows over 60 s).
- **Not vsid's sampling:** `-residsamp 2` reproduces the cached references exactly. Fast sampling (`-residsamp 0`) gives lsd 6.9–7.5.
- **Band breakdown:** the per-band RMS log-spectral difference is 2–3.7 dB across 125 Hz–12 kHz with near-zero mean, against 0.4–1.3 dB for reSID~reSIDfp. It is broadband per-frame level variation, not a spectral tilt.
- **Cause:** the open 6581 analog fit gaps (issues 87–90 and successors). Without vsid stems this can't be pinned to a voice or waveform.

## Next

1. ~~**A:**~~ done in PR #85 (see Result A).
2. ~~**B:**~~ diagnosed (Result B). Open: how T2 should judge subtunes whose reference write timing deviates from hardware.
3. ~~**C:**~~ shared residual characterised (Result C). Result C2 shows that part of it is T2's alignment. Open: the warp method.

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

## Result B (read-only; prototype branch `proto/113-ln2-4`)

The method: a throwaway test (`xtask/tests/proto113.rs`) replays a VICE-format write dump into `SidBank`, the same chip, board, resampler and dither the player uses, and writes the mix. Replaying sidra's own dump of #4 reproduces the T2 render (snr/lsd 2.16/6.57 against 2.17/6.53).

### sidra's chip on vsid's write stream

| #4 against the vsid mix | snr | lsd |
|---|---|---|
| sidra (machine), T2 | 2.17 | 6.53 |
| sidra's chip, replaying vsid's dump | **14.06** | **2.24** |
| gate (spread) | ≥ 10.29 | ≤ 2.73 |

The chip passes both mix gates when it gets vsid's write timing. The envelope gate needs stems and was not checked.

### What the timing does

- **The streams:** all 29,770 writes have the same register and value. The relative timing is identical except that 9,833 writes, whole play calls, land 3 cycles earlier in vsid (§3.1: x64sc and the `irqdma` dumps agree with sidra).
- **Bisection:** hybrid streams take vsid's timing everywhere except one register group, which gets sidra's. Voice 2, voice 3, filter, control and ADSR registers each leave snr at 12.5–14.0. Only voice 1's frequency high byte (`$D401`) collapses it, to 2.44.
- **The pattern:** voice 1 plays a noise drum: `$D404=$81`, then 31 cycles later `$D401=$80`. A 3-cycle shift of that frequency write moves the accumulator phase, which changes when the noise LFSR is clocked and how the ADSR prescaler lines up with the next gate.
- **Persistence:** in a voice-1 state trace, the oscillator output first differs at write 158 (2880 against 3712), a write whose relative timing is identical in both streams. The envelope is one step off a write later. The state set by earlier 3-cycle shifts carries forward, so every later noise hit is a different realisation.

### Other T0-exempt subtunes (mix against vsid)

| Subtune | sidra (machine) snr/lsd | vsid-timed replay snr/lsd |
|---|---|---|
| #1 | 12.29 / 3.52 | 17.32 / 2.32 |
| #4 | 2.17 / 6.53 | 14.06 / 2.24 |
| #10 | 15.48 / 2.97 | 16.15 / 2.57 |

#2, #3 and #12 have write timing identical to vsid's (only the constant start offset of 779 cycles differs).

### Conclusion

#4 is not a chip-model failure. sidra follows hardware timing; vsid's 3-cycle offsets leave the noise drum in a different state, which no reference with vsid's (or sidplayfp's) driver timing can match. The same mechanism explains #1's lsd miss and part of #10's.

## Result C2 (read-only): T2's alignment inflates the sidra~vsid lsd

- **Spurious drift:** for sidra against vsid, `fit_warp` finds drifts of −0.1 to −0.5 ppm, although both run the same PAL clock. Where it fits exactly 0 (Last Ninja 2 #10, Forbidden Forest #13), the scores don't change.
- **The cost:** that drift makes the lag fractional, so the cubic-spline warp interpolates every sample. Interpolation costs lsd, most near half-sample lags.
- **Start-phase sweep:** delaying vsid's stream for #3 by 0–21 cycles (one output sample is 20.5) moves the lsd between 1.38 and 1.65 dB with whole-sample lags. A spurious −0.9 ppm fit raises it to 2.10–2.24. Whole-sample delays of the same audio leave the metric unchanged.

| Mix against vsid | Warp (T2) snr / lsd | Zero drift, whole-sample shift snr / lsd |
|---|---|---|
| Last Ninja 2 #2 | 17.85 / 2.60 | 16.99 / 1.83 |
| Last Ninja 2 #7 | 17.90 / 2.98 | 17.55 / 2.24 |
| Last Ninja 2 #12 | 16.36 / 2.67 | 16.49 / 2.12 |
| Hawkeye #3 | 17.78 / 2.87 | 17.41 / 2.52 |
| Hawkeye #8 | 16.89 / 3.74 | 15.38 / 2.51 |
| Forbidden Forest #2 | 14.78 / 3.16 | 18.30 / 2.61 |
| Forbidden Forest #8 | 8.01 / 2.88 | 16.05 / 3.03 |

The whole-sample column also drops the first and last 1,000 samples. A zero-drift run without that trim leaves the lsd the same, but Forbidden Forest #8's snr stays at 8.05, so some of its snr gap is in the first ~20 ms (a start transient, not investigated).

- **Spread pairs:** reSID against reSIDfp drifts about 218 ppm, so the committed spread always carries the spline's cost too. Changing the warp for one pair only would make the comparison lopsided.
- **Spline at a fixed fractional lag (zero drift):** this costs 0.06–0.1 dB lsd at most lags. Hawkeye #8, at a lag fraction of 0.43, costs 1.3 dB (3.87 against 2.55).

## Decisions (after Results B and C2)

1. **Order:** the alignment first, since it affects more known entries; then the timing.
2. **Alignment:** precise (band-limited) interpolation and no spurious drift for every metric pair, then re-measure the spread (`cargo xtask spread rerun`). The gates may tighten.
3. **Timing:** for T0-exempt subtunes, T2 judges sidra's chip on vsid's own write stream (a replay mode; spec §4.3 change).

## Result C3: prototype of the precise warp (branch `proto/113-ln2-4`, `sincwarp.py`, `corpus.py`, `corpus.txt`)

The prototype uses a Kaiser-windowed sinc warp (±32 taps, β 8.6) and parabolic sub-sample window lags, scoring every pair (mix only; the envelope gates were not recomputed).

- **Drift:** the spurious sidra~vsid drift falls from −0.1…−0.5 ppm to about −0.05 ppm. reSID~reSIDfp stays at about 218 ppm.
- **Both pairs improve:** sidra~vsid lsd drops by 0.1–1.0 dB, but the spread pair reSID~reSIDfp drops by about 0.7 dB. Its 218 ppm drift swept the spline through every fractional phase, so the spline inflated the spread more than sidra.
- **Across the 119 gated subtunes:** the median sidra lsd goes 2.67 → 2.46 and the median spread lsd goes 2.07 → 1.47. The median sidra snr goes 14.52 → 15.06.
- **The gates under the current rule (spread + 0.5 dB):** none newly passes and 37 newly fail, all on lsd. Among them are Last Ninja 2 #3, #6, #8 and #13, Platoon, Green Beret and Rambo.

Conclusion: the cubic spline masked part of the residual from Result C. With precise alignment, sidra~vsid sits about 1 dB lsd above reSID~reSIDfp. Per decision Q5, the metric change is stopped and reported, not landed.

**Decision (after Result C3):** keep the current warp. The ~1 dB steady-state lsd gap is an analog-model target (Result C). Next: the replay mode for the T0-exempt subtunes (#1, #4, #10).

## Result B2: replay across every §3.1-exempt gated subtune (branch `proto/113-ln2-4`)

25 of the 38 T0 exemptions are gated in T2. Each was replayed into sidra's chip with vsid's write stream. The table shows mix snr/lsd against the vsid reference; envelope gates were not checked.

| Subtune | machine | replay | mix gates under replay |
|---|---|---|---|
| Last Ninja 2 #1 | 12.29 / 3.52 | 17.32 / 2.32 | newly pass (lsd ≤ 2.52) |
| Last Ninja 2 #4 | 2.17 / 6.53 | 14.06 / 2.24 | newly pass |
| Last Ninja 2 #10 | 15.48 / 2.97 | 16.15 / 2.57 | newly pass (lsd ≤ 2.85) |
| Wizball #7 | 13.74 / 4.11 | 14.81 / 2.44 | newly pass (snr ≥ 14.26, lsd ≤ 2.67) |
| Wizball #9 | 1.93 / 5.43 | 6.90 / 3.77 | better, still fails |
| Wizball #2, #5, #8 | 7.50 / 5.91, 10.94 / 4.49, 11.67 / 3.23 | 7.89 / 5.43, 10.88 / 4.48, 11.67 / 3.05 | still fail (filter, ticket 114) |
| Last Ninja #1 | 9.25 / 2.64 | 11.72 / 2.69 | still fails on lsd |
| Last Ninja #2 | 11.17 / 2.35 | 11.14 / 2.34 | unchanged |
| Last Ninja #6 | 13.50 / 2.20 | 9.97 / 3.55 | worse (known on envelopes; replay would add mix failures) |
| Green Beret #1 | 18.30 / 1.83 | 18.03 / 1.49 | passes either way |
| Forbidden Forest (13 gated) | | | none newly passes; changes range from −0.6 to +2.0 dB snr and −1.7 to +0.6 dB lsd |

**Clock trap:** Forbidden Forest's header says NTSC. T0 runs vsid at the header clock, but T2 forces PAL (`render-vice.sh`: `-pal -keepenv`), so the T0 dump cache does not match the T2 reference for NTSC tunes. A replay needs a vsid dump made with T2's settings: `-pal -keepenv -seed 1`, 60 PAL seconds.

**Conclusion:** the replay mode removes at most 4 known entries (Last Ninja 2 #1, #4 and #10, Wizball #7), pending the envelope gates. It does not help Forbidden Forest, Wizball's filter or Last Ninja's other subtunes.

## Decisions (after Result B2): T2 replay mode

1. Selection: an explicit list, `verification/t2-replay.toml`, with `[[replay]]` entries giving the tune, subtune, reason and issue. It starts with Last Ninja 2 #1, #4 and #10 and Wizball #7.
2. Render path: inside xtask, through `SidBank`; no new CLI surface.
3. Dumps: a separate vsid dump cache made with T2's settings (`-pal -keepenv -seed 1`, 60 PAL seconds), not the T0 cache.
4. The replay renders the mix and the muted stems, so the envelope gates apply.
5. The report labels these "(vsid replay)"; spec §4.3 is amended.
6. Seams: the replay function (replaying sidra's own dump matches `sidra render`; an ignored test, needs ROMs) and the list selection (a unit test). Remove entries that newly pass; stop and report on new failures.

## Result D: T2 replay mode (branch `feat/t2-vsid-replay`)

- **Replay:** `xtask/src/t2/replay.rs` boots sidra's machine for the subtune with PAL forced and takes its chip where the song starts. It replays the VICE-format stream into that chip and writes the same 48 kHz mono 16-bit WAV as `sidra render`.
  - Replaying sidra's own `--vice-compat` dump reproduces `sidra render` bit for bit (an ignored test, Last Ninja 2 #4 with voice 2 muted).
  - A fresh chip did not: the chip's free-running state since power-on (2,141,788 cycles of boot) changes the first gated note. So the chip must come from the booted machine.
- **Dumps:** vsid runs with `-pal -keepenv -seed 1` for 60 s plus a frame, cached in `.cache/t2/vsid-dump/`.
- **`verify t2`:** Last Ninja 2 #1 and #10 and Wizball #7 pass under replay and were removed from `t2-known.toml` (77 → 74). Last Ninja 2 #4 passes its mix gates (it previously failed snr and lsd), but still misses `env_act_p95_max_db` (10.46 > 8.86), so it stays known. No new failures.

Merged in PR #86 (69be846). 113 stays open for Last Ninja 2 #4's `env_act_p95_max_db` miss.
