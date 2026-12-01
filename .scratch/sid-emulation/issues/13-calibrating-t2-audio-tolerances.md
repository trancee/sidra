# Calibrating T2 audio tolerances against the reference oracles

Type: task
Status: resolved
Blocked by:

## Question

Set up the pinned oracles (brew VICE 3.10; `sidplayfp` CLI built from source against brew `libsidplayfp`, ROMs from `roms/`, `--delay=0`, pinned 6581 filter preset), render every **Subtune** in `roms/` with reSID and reSIDfp, compute the T2 metrics (aligned SNR, STFT log-spectral distance, per-voice envelope error), and record the reSID-vs-reSIDfp spread as the proposed T2 thresholds. Along the way answer the oracle open questions: does VICE 3.10 record WAV from CLI flags alone and flush on `-limitcycles`; what `addr` format and multi-SID encoding the `dump` log uses; whether any randomness remains in sidplayfp renders. Record tool versions, install locations and commands. AFK; tools go into a gitignored `.tools/` dir, not system-wide beyond brew bottles.

## Answer

Scripts are in `scripts/t2-calibrate/` (README; baseline `spread-6581.csv` holds metrics only). Renders go to `.cache/t2/`; `.tools/` and `.cache/` are gitignored.

- **Tools:** brew `vice` 3.10 and `python@3.13`. Brew `libsidplayfp` 3.1.2 is unusable: 3.x dropped reSID and moved reSIDfp out (bottle has only `sidlite`). `install.sh` builds libsidplayfp 2.16.1 + sidplayfp 2.16.2 from SHA-256-pinned tarballs into `.tools/sidplayfp-2.16.2/`, plus a venv in `.tools/venv` (numpy 2.3.5, scipy 1.16.3). ROMs come in through `.tools/sidplayfp-config/sidplayfp/sidplayfp.ini`.
- **Render:** `sidplayfp --resid|--residfp -mof -vpf --delay=0 --fcurve=0.5 --frange=0.5 -cwa -f48000 -p16 -m -os -t60 -fo0 -o<n>`, with `-u` solo stems per voice. 33 subtunes, 297 WAVs, about 1 min.
- **Metrics:** 20 Hz DC block → windowed cross-correlation → RANSAC lag+drift fit → cubic-spline warp → least-squares gain. Then SNR, STFT LSD (2048/512), and per-voice 10 ms envelope error (mean, p95) where the reference is above -50 dBFS.
- **Drift:** reSIDfp emits about 218 ppm more samples per emulated second than reSID and VICE (both nominal 48 kHz), so every T2 comparison against reSIDfp needs the drift warp.

**Spread, reSID vs reSIDfp, 33 subtunes:**

| Metric | min | median | max |
|---|---|---|---|
| SNR (dB) | 4.68 | 13.73 | 20.62 |
| LSD (dB) | 1.56 | 2.24 | 3.22 |
| Envelope mean, worst voice (dB) | 0.24 | 0.87 | 12.04 |
| Envelope p95 (dB) | 0.18 | 3.45 | 18.30 |

reSIDfp rerun noise floor: SNR 48.0–73.4 dB, LSD ≤ 0.23 dB. VICE vs reSIDfp: median SNR 8.6 dB, LSD 3.9 dB, with outliers.
**Proposed T2 gate, emulator vs reSIDfp:**
- Per subtune: SNR ≥ spread − 3 dB, LSD ≤ spread + 0.5 dB, envelope mean ≤ spread + 1 dB, envelope p95 ≤ spread + 2 dB.
- Corpus floor: SNR ≥ 1.5 dB, LSD ≤ 3.7 dB, envelope mean ≤ 13 dB, envelope p95 ≤ 20 dB. Corpus median: SNR ≥ 10.7 dB, LSD ≤ 2.75 dB.
- Self-regression against reSIDfp can't use hashes: SNR ≥ 45 dB and LSD ≤ 0.3 dB.

**Open questions:**
- **VICE WAV from CLI flags:** yes, with `-sounddev wav -soundarg f.wav` only. `-soundrecdev wav` writes just the header; `-warp` writes no data, so rendering is real-time. `-limitcycles` flushes (exit code 1, consistent header) but drops the last 32-sample fragment. The seed is random per run; `-seed 1` makes output byte-identical.
- **`dump` format:** decimal `<delta_cycles> <reg> <value>`, where `reg` is the chip-relative offset 0–24. 2nd/3rd SID writes have the same `reg` and no chip id, so multi-SID is ambiguous (checked with a 3-SID PSID). Output is deterministic, with or without `-warp`.
- **sidplayfp randomness:** with `--delay=0`, reSID is bit-identical across runs. reSIDfp is not: each rerun differs at about −55 dB, even with all voices muted, `-nf`, or 8580.

**Blockers:** none. Not done: VICE trunk with reSIDfp; VICE per-voice stems.
