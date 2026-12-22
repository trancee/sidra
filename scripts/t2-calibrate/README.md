# T2 audio-tolerance calibration

Measures the reSID-vs-reSIDfp spread that the T2 gate is based on
([issue 13](../../.scratch/sid-emulation/issues/13-calibrating-t2-audio-tolerances.md)).
These scripts only run the oracle binaries. Never read their source code (ADR 0001).

| Step | Command | Output |
|---|---|---|
| Install / check | `scripts/t2-calibrate/install.sh` (wraps `cargo xtask oracles`; pins in `verification/oracles.toml`, each tarball SHA-256-verified before any build) | brew build tools on macOS (`pkg-config`, `dos2unix`, `xa`, `texinfo`, `subversion`, `python@3.13`; elsewhere they must be on `PATH`); `.tools/vice-3.10/` (headless, reSID only); `.cache/vice-testprogs-r46460/` (subset, tree-hash verified); `.cache/suites/nestest/`; `.tools/sidplayfp-2.16.2/` (libsidplayfp 2.16.1 + sidplayfp 2.16.2 from SHA-256-pinned release tarballs); `.tools/venv` (numpy 2.3.5, scipy 1.16.3); `.tools/sidplayfp-config/sidplayfp/sidplayfp.ini` → `files/ROM/` |
| Corpus | `python3 scripts/t2-calibrate/corpus.py` (run by the render scripts) | `.cache/t2/corpus.csv`: every `files/*.sid` and `files/*/*.sid` with format, version, model, clock, SID count, group and the subtunes to render |
| Render | `scripts/t2-calibrate/render.sh` | `.cache/t2/render/<tune>-<n>-{resid,residfp}-{mix,v1…v3·sids}.wav` plus a reSIDfp rerun; failures in `.cache/t2/render-failures.txt` (2028 WAVs, ~9 min with 14 cores). Existing WAVs are skipped; each WAV is written as `.part-<name>` and renamed when complete, so an interrupted render resumes cleanly |
| Render VICE | `scripts/t2-calibrate/render-vice.sh` | `.cache/t2/render/<tune>-<n>-vice-mix.wav` (real time, ~15 min for the corpus; not part of the committed baselines). `cargo xtask verify t2` runs it when a gated subtune's render is missing and scores sidra's mix against it too (spec §4.3, driver timing) |
| Metrics | `.tools/venv/bin/python scripts/t2-calibrate/metrics.py [--baseline]` | `.cache/t2/metrics.csv`, per-group distributions and gate checks (~45 s); `--baseline` rewrites the committed `spread-*.csv` |
| sidra T2 | `cargo xtask verify t2` | sidra's renders in `.cache/t2/sidra/<tune>-<n>-sidra-{mix,v1…v3·sids}.wav` (mono, 60 s), scored by `metrics.py --sidra .cache/t2/sidra --out .cache/t2/sidra-metrics.csv` against reSIDfp and the vsid mix (`vice_*` columns), and gated in Rust on the closer reference by SNR (spec §4.3, `verification/t2-known.toml`) |
| Rerun tolerance (M0) | `cargo xtask spread rerun` | 3× (clear `.cache/t2/render`, render, `metrics.py --out .cache/t2/rerun-<i>`), then `verification/spread-tolerance.toml`: per metric 2 × the largest spread of any row over the committed `spread-*.csv` and the 3 reruns (the baseline counts as one more oracle sample), with the machine and oracle versions; then checks the committed `spread-*.csv` against every rerun (metrics within the tolerance, `format`/`model`/`sids`/`drift_fit`/`degenerate` equal). Ctrl-C kills the running step's process group and writes nothing |
| Rerun record | `cargo xtask spread record` | the tolerance and check from the cached `.cache/t2/rerun-*`, without rendering |
| Rerun check | `cargo xtask spread check` | the same check with the committed tolerance and the cached `.cache/t2/rerun-*` (no rendering) |
| Oracle probes | `scripts/t2-calibrate/oracle-probes.sh` | answers to the VICE/sidplayfp open questions |

Committed baselines (metrics only, no audio), one row per subtune:

| File | Group | Subtunes |
|---|---|---|
| `spread-6581.csv` | single-SID 6581 tunes (PSID and RSID) | 187 from 21 tunes |
| `spread-8580.csv` | single-SID 8580 tunes (RoboCop 3 only) | 20 from 1 tune |
| `spread-multisid.csv` | 2SID/3SID tunes, mono mixdown ([issue 19](../../.scratch/sid-emulation/issues/19-multi-sid-mixing-and-output-layout.md)) | 24 from 5 tunes |

Why sidplayfp 2.16 and not brew's libsidplayfp 3.1.2: version 3.x removed reSID and moved reSIDfp
into a separate `libresidfp`. The brew bottle ships only the `sidlite` builder.

## Corpus

- Every subtune up to `MAX_SUBTUNES` (default 20). Above that: an evenly spaced, deterministic
  sample that always includes the start song (Super Mario Bros 64: 20 of 37; Green Beret 20 of 21;
  Rambo 20 of 23).
- Model from the header's SID 1 bits; "unknown"/"any" would render as 6581 (none in the corpus).
  Multi-SID tunes in the corpus never mix models, so one forced model applies to every chip.
- Clock: every render forces PAL. Supremacy has clock "unknown" in its header and is rendered as PAL;
  the NTSC tunes Decathlon and Forbidden Forest are rendered as PAL too (spec §4.6).
- Not rendered: `files/v5/Devils_ReSIDence_3SID_v5_LCR.sid`. sidplayfp 2.16 rejects PSID v5 with
  "Unsupported PSID version". Its song data is identical to `files/3SID/Devils_ReSIDence_3SID.sid`,
  which is in the multi-SID baseline.
- RSIDs (Myth, Arkanoid, RoboCop, Analoque with its 2nd SID at `$D500`) render without errors with
  both engines.

## Pinned render settings

```
sidplayfp --resid|--residfp -mof|-mnf -vpf --delay=0 --fcurve=0.5 --frange=0.5 -cwa \
  -f48000 -p16 -m -os -t60 -fo0 -q -o<n> [-u<v>…] -w<out.wav> tune.sid
```

The model is forced from the header: `-mof` for 6581 tunes (reSIDfp 6581 preset fcurve 0.5, average
combined waveforms) and `-mnf` for 8580 tunes (reSIDfp 8580 defaults: frange 0.5, average combined
waveforms). The clock is forced to PAL. `-m` mixes multi-SID tunes down to mono. Resampling uses the
default interpolation. A per-voice stem is made by muting every other voice with `-u`; multi-SID
tunes have voices 1…3·sids (`-u4`…`-u9` address the 2nd and 3rd SID).

## Metrics (reference = reSIDfp)

1. Apply a 20 Hz DC block.
2. Compute the cross-correlation lag in 1 s windows that are not silent (±250 ms).
3. Fit `lag(t) = lag0 + drift·t` with RANSAC, then warp the test signal onto the reference with a
   cubic spline. reSIDfp emits about 218 ppm more samples per emulated second than reSID or VICE.
   Short tunes use the corpus-median drift. A confident drift more than 50 ppm from that median is
   refit with only slopes within 50 ppm competing, so musical repetition can't lock the warp onto a
   wrong slope (issue 107). Unit tests: `.tools/venv/bin/python -m unittest discover scripts/t2-calibrate`.
4. Apply a least-squares gain.
5. Compute:
   - SNR;
   - STFT log-spectral distance (2048/512 Hann, 80 dB floor; mean over active frames);
   - per-voice envelope error (10 ms RMS in dB, mean and p95 |Δ| where the reference is above
     -50 dBFS; maximum over the voices): `env_max_db`, `env_p95_max_db` (issue 13 definition);
   - `env_act_max_db`, `env_act_p95_max_db`: the same, but only over voices that are above the gate
     for at least 0.5 s. reSIDfp's stems of idle voices have a start-up transient (and the odd DC step)
     that crosses the gate for 1–8 frames, while reSID's stay below -60 dBFS, which gives spurious 12–18 dB errors in
     `env_max_db` (Warhawk, Rambo, Green Beret, Super Mario Bros 64).
6. Flag degenerate subtunes (`degenerate` column): reference mix below -50 dBFS RMS ("silent") or
   audible (10 ms frames above -50 dBFS) for under 5 % of the 60 s ("short", mostly jingles and sound
   effects). Their spread comes from a few hundred ms of sound and isn't a usable gate.

`metrics.py` prints min/p5/median/p95/max per group, with and without the degenerate subtunes, and
checks the issue-13 corpus floors and medians against the reSID spread.

## Results (2026-12-02, files/ corpus)

reSID vs reSIDfp spread over non-degenerate subtunes (min / median / p95 / max):

| Metric | 6581 (115) | 8580 (9, RoboCop 3 only) | multi-SID (12) |
|---|---|---|---|
| SNR (dB) | 3.72 / 15.13 / 19.71 / 22.97 | 3.85 / 13.29 / 14.97 / 15.07 | 1.76 / 14.41 / 18.39 / 18.46 |
| LSD (dB) | 1.31 / 2.08 / 2.62 / 4.92 | 1.87 / 2.02 / 3.00 / 3.10 | 2.15 / 2.26 / 4.27 / 4.48 |
| `env_act_max_db` | 0.20 / 0.52 / 1.56 / 4.09 | 0.44 / 0.59 / 2.15 / 2.92 | 0.14 / 0.70 / 3.18 / 5.41 |
| `env_act_p95_max_db` | 0.18 / 1.24 / 8.46 / 13.38 | 1.07 / 3.15 / 5.57 / 6.82 | 0.44 / 2.83 / 7.06 / 10.04 |
| rerun SNR (dB), min | 43.84 | 45.17 | 49.13 |
| rerun LSD (dB), max | 0.27 | 0.33 | 0.56 |

Degenerate (excluded above): 49 of 164 6581 subtunes, 11 of 20 8580, 12 of 24 multi-SID.
With them the minimum SNR drops to 0.08 dB and the maximum LSD rises to 9.14 dB.

Against the issue-13 floors (SNR ≥ 1.5, LSD ≤ 3.7, envelope ≤ 13 / 20, rerun ≥ 45 dB / ≤ 0.3 dB):
the SNR floor and both medians (SNR ≥ 10.7, LSD ≤ 2.75) hold in every group. LSD fails for 6581
(Last Ninja 3 #2 4.92, Last Ninja #7 3.88) and multi-SID (Acid Storm 4.48, Analoque 4.10). The
issue-13 envelope metric fails because of idle-voice transients; `env_act_*` passes. Self-regression
fails on rerun noise (Last Ninja 3 #1 43.8 dB; RoboCop 3 #16 0.33 dB; Super Mario Bros 64 up to 0.56 dB).
