# T2 audio-tolerance calibration

Measures the reSID-vs-reSIDfp spread that the T2 gate is based on
([issue 13](../../.scratch/sid-emulation/issues/13-calibrating-t2-audio-tolerances.md)).
These scripts only run the oracle binaries. Never read their source code (ADR 0001).

| Step | Command | Output |
|---|---|---|
| Install / check | `scripts/t2-calibrate/install.sh` | brew `vice` 3.10, `pkg-config` and `python@3.13`; `.tools/sidplayfp-2.16.2/` (libsidplayfp 2.16.1 + sidplayfp 2.16.2 from SHA-256-pinned release tarballs); `.tools/venv` (numpy 2.3.5, scipy 1.16.3); `.tools/sidplayfp-config/sidplayfp/sidplayfp.ini` → `files/ROM/` |
| Render | `scripts/t2-calibrate/render.sh` | `.cache/t2/render/<tune>-<n>-{resid,residfp}-{mix,v1,v2,v3}.wav` plus a reSIDfp rerun (~1 min with 14 cores) |
| Render VICE (optional) | `scripts/t2-calibrate/render-vice.sh` | `.cache/t2/render/<tune>-<n>-vice-mix.wav` (renders in real time, ~3 min) |
| Metrics | `.tools/venv/bin/python scripts/t2-calibrate/metrics.py` | `.cache/t2/metrics.csv` and a summary table |
| Oracle probes | `scripts/t2-calibrate/oracle-probes.sh` | answers to the VICE/sidplayfp open questions |

`spread-6581.csv` is the committed baseline: the metrics from one run, with no audio.

Why sidplayfp 2.16 and not brew's libsidplayfp 3.1.2: version 3.x removed reSID and moved reSIDfp
into a separate `libresidfp`. The brew bottle ships only the `sidlite` builder.

## Pinned render settings

```
sidplayfp --resid|--residfp -mof -vpf --delay=0 --fcurve=0.5 --frange=0.5 -cwa \
  -f48000 -p16 -m -os -t60 -fo0 -q -o<n> [-u<a> -u<b>] -w<out.wav> tune.sid
```

This forces a 6581 and PAL timing. The reSIDfp 6581 filter preset is fcurve/frange 0.5 with
average combined waveforms. Resampling uses the default interpolation. A per-voice stem is made by
muting the other two voices with `-u`.

## Metrics (reference = reSIDfp)

1. Apply a 20 Hz DC block.
2. Compute the cross-correlation lag in 1 s windows that are not silent (±250 ms).
3. Fit `lag(t) = lag0 + drift·t` with RANSAC, then warp the test signal onto the reference with a
   cubic spline. reSIDfp emits about 218 ppm more samples per emulated second than reSID or VICE.
   Short tunes use the corpus-median drift.
4. Apply a least-squares gain.
5. Compute:
   - SNR;
   - STFT log-spectral distance (2048/512 Hann, 80 dB floor; mean over active frames);
   - per-voice envelope error (10 ms RMS in dB, mean and p95 |Δ| where the reference is above
     -50 dBFS; maximum over the voices).
