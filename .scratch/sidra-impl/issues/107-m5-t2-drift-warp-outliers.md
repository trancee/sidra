# M5: T2 drift warp latches onto wrong slopes

Type: slice
Status: claimed
Label: needs-triage
Milestone: M5
Blocked by: none

## What

`scripts/t2-calibrate/metrics.py` `fit_warp` fits a per-subtune linear time warp `lag(t) = lag0 + drift·t` by exhaustive RANSAC over 1 s window lags. It marks a fit confident whenever at least 3 inliers span 5 s or more. Nothing ties the slope to the engine pair's known clock drift (about +219 ppm, reSIDfp against sidra).

Some fits latch onto a wrong slope and decorrelate the whole render. The least-squares gain then collapses, and the render's snr/lsd/envelope metrics measure alignment, not timbre.

Observed:
- Main: Forbidden_Forest #16 at −305.7 ppm and Last_Ninja #4 at +458.0. Every other subtune lies between 192.9 and 231.7, median 217.4.
- Issue 106's combo build: Last_Ninja_3 #9 at −61.2 ppm, gain 0.13, lsd +5.4 dB against main, while its spectra match reSIDfp within 1–2 dB (issue 106, result 3).

Make the warp reject slopes far from the engine pair's drift, so a T2 verdict reflects the emulation and not the alignment.

## Acceptance

- A test where a warp candidate far from the prior is rejected in favour of an in-band one. It is red on today's `fit_warp`.
- `verify t2` on main: tunes whose drift was in band are unchanged; the out-of-band ones are re-aligned; no new failure; no weakening of `t2-known.toml` or the gates.
- The committed spread CSVs still check (`cargo xtask spread check`), or are re-recorded by their owning command with the change justified.

## Context

- Issue 106, result 3 (diagnosis tools on `proto/106-with-103`).
- Spec §4.3 (T2 gates); `metrics.py` module docstring (pipeline).
