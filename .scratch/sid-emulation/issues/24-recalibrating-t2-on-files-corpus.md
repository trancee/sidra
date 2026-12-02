# Recalibrating T2 tolerances on the files/ corpus

Type: task
Status: resolved
Blocked by:

## Question

AFK. The tune corpus moved from `roms/` (6 tunes, all 6581) to `files/`: 24 tunes, including the 8580 tune RoboCop 3, the RSIDs Myth/Arkanoid/RoboCop/Analoque, the 2SIDs Phonky and Super Mario Bros 64, and the 3SID Acid Storm. Re-run `scripts/t2-calibrate/` on the whole corpus and update the baselines:
- a 6581 baseline against the pinned preset;
- a new 8580 baseline against reSIDfp's 8580 defaults;
- multi-SID baselines on mono mixdowns, as decided in [Multi-SID mixing and output channel layout](19-multi-sid-mixing-and-output-layout.md).

Check whether the proposed gates from [Calibrating T2 audio tolerances](13-calibrating-t2-audio-tolerances.md) still hold, and adjust them per model if they don't. Note any tune the oracles can't render (for example Supremacy, which has no clock set, and RSIDs under `sidplayfp`).

## Answer

Done by an AFK agent (2026-12-02) and committed as `8739fd6`. The metric numbers for subtunes in the old baseline were reproduced exactly. VICE was not re-run.

**What was done:**
- `scripts/t2-calibrate/corpus.py` (new) parses the headers in `files/`.
- Each tune renders with its header model: 6581 with the pinned preset (`fcurve=0.5`, `-cwa`), 8580 with reSIDfp's defaults (`frange=0.5`, `-cwa`), and multi-SID as a mono mixdown with per-chip voice stems.
- Tunes with more than 20 subtunes get a deterministic, evenly spaced sample that includes the start song (Super Mario Bros 64: 20 of 37). Supremacy (no clock set) renders as PAL.
- New baselines: `spread-6581.csv` (164 subtunes), `spread-8580.csv` (20) and `spread-multisid.csv` (24).
- `metrics.py --baseline` flags `degenerate` subtunes (silent, or audible for under 3 s). A new metric, `env_act_*`, skips voices active for under 0.5 s: reSIDfp's unused-voice stems cross the −50 dBFS gate for a few frames, causing spurious 12–18 dB envelope errors.
- Runtime: about 9 minutes on 14 cores for 2,028 WAVs, plus about 45 s for metrics.

**Spread on non-degenerate subtunes (min / median / p95 / max):**

| Metric | 6581 (115) | 8580 (9, RoboCop 3 only) | Multi-SID (12) |
|---|---|---|---|
| SNR (dB) | 3.72 / 15.13 / 19.71 / 22.97 | 3.85 / 13.29 / 14.97 / 15.07 | 1.76 / 14.41 / 18.39 / 18.46 |
| LSD (dB) | 1.31 / 2.08 / 2.62 / 4.92 | 1.87 / 2.02 / 3.00 / 3.10 | 2.15 / 2.26 / 4.27 / 4.48 |
| `env_act` mean, max (dB) | 4.09 | 2.92 | 5.41 |
| `env_act` p95, max (dB) | 13.38 | 6.82 | 10.04 |

**Gates.** The gates from [Calibrating T2 audio tolerances](13-calibrating-t2-audio-tolerances.md) mostly hold: the per-subtune relative gates, the SNR floor of 1.5 dB and the medians all pass. The LSD floor of 3.7 dB fails for 6581 (Last Ninja 3 #2 at 4.92 dB, Last Ninja #7 at 3.88 dB) and for multi-SID (Acid Storm 4.48 dB, Analoque 4.10 dB). As the ticket allows, the floors are adjusted per model and these supersede the absolute floors from that ticket:

| Floor | 6581 | 8580 | Multi-SID |
|---|---|---|---|
| LSD (dB) | ≤ 5.4 | ≤ 3.6 | ≤ 5.0 |
| Envelope mean, using `env_act` (dB) | ≤ 5.0 | ≤ 4.0 | ≤ 6.4 |
| Envelope p95, using `env_act` (dB) | ≤ 14.5 | ≤ 8.8 | ≤ 12.0 |

- The SNR floor stays at 1.5 dB.
- Self-regression: SNR ≥ 40 dB and LSD ≤ 0.6 dB.
- Degenerate subtunes are excluded from the SNR and LSD gates.
- Caveat: the 8580 floors rest on one tune, so they are revisited when more 8580 tunes arrive.

**Unrenderable or degenerate:**
- `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid` is rejected by sidplayfp 2.16 ("Unsupported PSID version"). Its T2 reference is therefore the v4 original, which has identical song data. T0/T2 for the v5 file compare its mono mixdown against the v4 renders, and its panning is checked by unit tests against the spec tables.
- All RSIDs render with both engines, including Analoque with its second SID at `$D500`, and so do the 2- and 3-SID tunes.
- Degenerate subtunes: 49 (6581), 11 (8580) and 12 (multi-SID).
  - Silent: Arkanoid #16; RoboCop 3 #10, #13, #14, #17, #18 and #20; Super Mario Bros 64 #20, #26, #31, #33 and #35.
  - The rest are short jingles or sound effects.

**Amendment (2026-12-02):** amended by [Spec review gaps](25-spec-review-gaps.md); see its answer.
