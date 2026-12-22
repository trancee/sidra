# M5: T2 drift warp latches onto wrong slopes

Type: slice
Status: resolved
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

## Round 1 (user: all yes)

- **Q1, mechanism:** two passes. Pass 1 stays as today and gives each engine pair its prior, the median of its confident drifts. Pass 2 refits only subtunes whose confident drift lies more than the band from the prior, by RANSAC restricted to slopes within prior ± band. With too few inliers it falls back to the prior drift (today's non-confident path).
- **Q2, band:** ±50 ppm. Every committed spread row is in band, so the spread CSVs stay unchanged.
- **Q3, scope:** one path in `fit_warp` for every engine pair, the spread baselines as well as sidra's T2.
- **Q4, test seam:** a pure `fit_line(points, prior, band)` factored out of the RANSAC, tested with synthetic (time, lag) points. 6 points on a wrong slope and 4 on the true one: red today, green with the band. The test lives in `scripts/t2-calibrate/test_metrics.py` (unittest).
- **Q5, CI:** none. The test runs locally with `.tools/venv/bin/python -m unittest`, documented in AGENTS.md.
- **Q6, verification:** `cargo xtask spread check` (cached; the CSVs stay unchanged), then `verify t2` on main. Only the out-of-band subtunes may change, with no new failure.

## Result

Branch `feat/107-drift-warp-band`, implemented test first.

- `fit_line` was factored out of `fit_warp` without changing behaviour. The new test, `test_metrics.FitLine`, was red: it picked the 6-point wrong slope. With the band it is green.
- First wiring attempt: the band also applied to the fallback refits in `compare`/`sidra_row`. That changed three short, non-confident spread rows (Green_Beret #8 and #16, Super_Mario_Bros_64_2SID #12) for the worse, because the band reshaped the inlier group their fallback lag comes from.
- Final rule: the band only overrides a fit that is confident **and** out of band. Everything else follows today's path.

Baseline path (`metrics.py --out`, main's script against the branch's, on the same render cache):
- Byte-identical, except Last_Ninja #4's **vsid** pair: drift 456.5 → 217.5 (prior, no in-band evidence), vice lsd 27.22 → 14.09.
- The committed `spread-*.csv` carry no `vice_*` columns, so they are unaffected (Q2 holds).
- `cargo xtask spread check` couldn't judge this: its cached reruns are stale (run 1 has 208 rows against the committed 231), and it never runs `metrics.py`.

`verify t2` on main's build:
- Medians unchanged (snr 13.07, lsd 2.82). No new failure, and no known failure newly passes.
- Only the two out-of-band subtunes changed, both known failures:
  - Last_Ninja #4 falls back to the prior: reSIDfp lsd 26.63 → 14.08, vsid `env_act_p95` 9.03 → 7.70.
  - Forbidden_Forest #16 now fits in band (188.9 ppm) but stays uncorrelated with reSIDfp (snr 0.52 → 0.26).

Other checks: `cargo test -p xtask --test t2 --test spread` ok. AGENTS.md and `scripts/t2-calibrate/README.md` document the band and the unittest command.

Merged as #80 (12169bb).
