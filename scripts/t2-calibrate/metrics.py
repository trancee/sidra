#!/usr/bin/env python3
"""T2 metrics: reSIDfp (reference) vs reSID, reSIDfp vs its own rerun (noise floor), and
optionally reSIDfp vs VICE vsid reSID (mix only). Per-voice stems cover every voice of every SID
(3 per chip); multi-SID tunes are compared as mono mixdowns (issue 19).

Pipeline per subtune: DC-block (20 Hz 1st-order HP) -> cross-correlation lag (+-250 ms) on the mix in 1 s
windows, robust (exhaustive RANSAC + inlier LS) linear fit lag(t) = lag0 + drift*t (sidplayfp 2.16 reSIDfp emits ~219 ppm
more samples per emulated second than reSID; a drift over 50 ppm off the engine pair's corpus median is refit within
that band, issue 107) -> cubic-spline time-warp of the test signal onto the
reference -> least-squares gain -> SNR, STFT log-spectral distance, per-voice envelope error.
Run with .tools/venv/bin/python; reads .cache/t2/render and .cache/t2/corpus.csv, writes .cache/t2/metrics.csv,
with --baseline the committed scripts/t2-calibrate/spread-{6581,8580,multisid}.csv, and with --out DIR the same
three files into DIR (used by `cargo xtask spread rerun`). With --sidra DIR --out CSV it scores sidra's renders in
DIR instead and writes one row per subtune to CSV (used by `cargo xtask verify t2`). Prints per-group
distributions and checks the issue-13 floors/medians against the reSID spread.
"""
import csv
import glob
import multiprocessing
import os
import re
import sys

import numpy as np
from scipy import interpolate, signal

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
RENDER = os.path.join(ROOT, ".cache", "t2", "render")
FS = 48000
MAX_LAG = FS // 4  # 250 ms; VICE start offsets differ from sidplayfp
NFFT, HOP = 2048, 512
ENV_WIN = FS // 100
ENV_FLOOR_DB, ENV_GATE_DB = -60.0, -50.0
ENV_MIN_FRAMES = 50  # env_act_*: ignore voices above the gate for < 0.5 s (idle voices, power-on click)
# vsid-side envelopes: each sidra stem is shifted by its 1 ms envelope lag within +-5 ms against the reSIDfp stem,
# since sidplayfp's PSID driver offsets single voices by 1-3 ms against vsid's timing (issue 113).
LAG_WIN, VOICE_LAG = FS // 1000, 5 * FS // 1000
ACTIVE_RMS = 10 ** (ENV_GATE_DB / 20)  # windows quieter than this are ignored for alignment
# A confident drift further than this from its engine pair's prior is refit within it (issue 107): the
# corpus's drifts lie within 25 ppm of their prior, the wrong-slope fits 250+ ppm away.
DRIFT_BAND = 50e-6


def load(path):
    x = np.fromfile(path, dtype=np.int16, offset=44).astype(np.float64) / 32768.0
    b, a = signal.butter(1, 20.0, "highpass", fs=FS)
    return signal.lfilter(b, a, x)


def window_lag(ref, test, start, n):
    """Lag k (ref[m] ~ test[m - k]) maximizing cross-correlation, and its normalized peak."""
    x, y = ref[start: start + n], test[start: start + n]
    if len(x) < n or len(y) < n or min(x.std(), y.std()) < ACTIVE_RMS:
        return None
    x, y = x - x.mean(), y - y.mean()
    c = signal.correlate(x, y, mode="full", method="fft")[n - 1 - MAX_LAG: n + MAX_LAG]
    k = int(np.argmax(c))
    return k - MAX_LAG, c[k] / np.sqrt(np.dot(x, x) * np.dot(y, y))


def fit_line(m, k, prior=None, band=None):
    """Inlier mask of the line through the window lags `k` at times `m` (samples) that the most lags lie
    within 2 samples of: exhaustive RANSAC over all point pairs. With a `band`, only slopes within
    `prior` ± `band` compete (issue 107)."""
    best = np.zeros(len(m), dtype=bool)
    for i in range(len(m)):
        for j in range(i + 1, len(m)):
            d = (k[j] - k[i]) / (m[j] - m[i])
            if band is not None and prior is not None and abs(d - prior) > band:
                continue
            inl = np.abs(k - (k[i] + d * (m - m[i]))) <= 2
            if inl.sum() > best.sum():
                best = inl
    return best


def fit_warp(ref, test, prior=None, band=None):
    """Returns (lag0, drift, confident) with lag(m) = lag0 + drift * m in samples.

    1 s non-silent windows every 1 s; RANSAC over all window pairs (inliers within 2 samples), then a
    least-squares refit on the inliers. Rejects correlation peaks at multiples of a musical period.
    Short tunes without enough evidence use the corpus-wide drift `prior` of the same engine pair. With a
    `band`, a confident drift outside `prior` ± `band` is refit with only in-band slopes competing; fits
    without enough evidence are unaffected (issue 107).
    """
    pts = []
    for start in range(0, min(len(ref), len(test)) - FS, FS):
        r = window_lag(ref, test, start, FS)
        if r and r[1] > 0.5:
            pts.append((start + FS / 2, r[0]))
    def fallback():
        drift = prior or 0.0
        if pts:
            m, k = np.array(pts, dtype=float).T
            return float(np.median(k - drift * m)), drift, False
        r = window_lag(ref, test, 0, min(len(ref), len(test), 10 * FS))
        return float(r[0] if r else 0), drift, False

    if len(pts) < 3:
        return fallback()
    m, k = np.array(pts, dtype=float).T
    enough = lambda b: b.sum() >= 3 and np.ptp(m[b]) >= 5 * FS  # evidence for a drift estimate
    best = fit_line(m, k)
    if enough(best) and band is not None and prior is not None and abs(np.polyfit(m[best], k[best], 1)[0] - prior) > band:
        best = fit_line(m, k, prior, band)
    if not enough(best):
        pts = [p for p, b in zip(pts, best) if b]
        return fallback()
    drift, lag0 = np.polyfit(m[best], k[best], 1)
    return float(lag0), float(drift), True


def warp(test, lag0, drift, n):
    """Resamples test onto the reference timeline: out[m] = test(m - lag(m))."""
    m = np.arange(n, dtype=np.float64)
    src = m - (lag0 + drift * m)
    valid = (src >= 0) & (src <= len(test) - 1)
    out = np.zeros(n)
    out[valid] = interpolate.CubicSpline(np.arange(len(test)), test)(src[valid])
    return out, valid


def align(ref, test, w):
    lag0, drift = w[0], w[1]
    n = len(ref)
    t, valid = warp(test, lag0, drift, n)
    idx = np.nonzero(valid)[0]
    return ref[idx[0]: idx[-1] + 1], t[idx[0]: idx[-1] + 1]


def ls_gain(ref, test):
    den = np.dot(test, test)
    return np.dot(ref, test) / den if den > 0 else 1.0


def snr_db(ref, test):
    err = ref - test
    return 10 * np.log10(np.dot(ref, ref) / max(np.dot(err, err), 1e-30))


def lsd_db(ref, test):
    _, _, r = signal.stft(ref, fs=FS, nperseg=NFFT, noverlap=NFFT - HOP)
    _, _, t = signal.stft(test, fs=FS, nperseg=NFFT, noverlap=NFFT - HOP)
    pr, pt = np.abs(r) ** 2, np.abs(t) ** 2
    eps = pr.max() * 1e-8  # 80 dB below the loudest bin
    d = 10 * np.log10(pr + eps) - 10 * np.log10(pt + eps)
    frame = np.sqrt(np.mean(d ** 2, axis=0))
    active = pr.sum(axis=0) > eps * pr.shape[0]
    return float(np.mean(frame[active])) if active.any() else 0.0


def envelope_db(x):
    n = len(x) // ENV_WIN
    rms = np.sqrt(np.mean(x[: n * ENV_WIN].reshape(n, ENV_WIN) ** 2, axis=1))
    return np.maximum(20 * np.log10(rms + 1e-12), ENV_FLOOR_DB)


def env_err_db(ref, test, min_frames=1):
    er, et = envelope_db(ref), envelope_db(test)
    m = er > ENV_GATE_DB
    if m.sum() < min_frames:
        return None
    d = np.abs(er[m] - et[m])
    return float(np.mean(d)), float(np.percentile(d, 95))


def envelope_lag(ref, test):
    """Lag k (ref[m] ~ test[m - k]) within +-VOICE_LAG maximizing the cross-correlation of the 1 ms RMS envelopes."""
    def env(x):
        n = len(x) // LAG_WIN
        return np.sqrt(np.mean(x[: n * LAG_WIN].reshape(n, LAG_WIN) ** 2, axis=1))
    er, et = env(ref), env(test)
    n, b = min(len(er), len(et)), VOICE_LAG // LAG_WIN
    er, et = er[:n] - er[:n].mean(), et[:n] - et[:n].mean()
    c = signal.correlate(er, et, mode="full", method="fft")[n - 1 - b: n + b]
    return (int(np.argmax(c)) - b) * LAG_WIN


def fit_pair(args):
    """`(prefix, engine, suffix)` -> its warp; `(prefix, engine, suffix, prior)` -> its warp within the drift band."""
    (prefix, test_engine, test_suffix), prior = args[:3], (args[3] if len(args) > 3 else None)
    path = f"{prefix}-{test_engine}-mix{test_suffix}.wav"
    if not os.path.exists(path):
        return args[:3], None
    band = None if prior is None else DRIFT_BAND
    return args[:3], fit_warp(load(f"{prefix}-residfp-mix.wav"), load(path), prior, band)


def out_of_band(fit, prior):
    """Whether a confident warp's drift lies outside the band around its engine pair's prior (issue 107)."""
    return bool(fit) and fit[2] and abs(fit[1] - prior) > DRIFT_BAND


def compare(prefix, test_engine, fit, test_suffix="", voices=0, prior=None, test_prefix=None, ref_engine="residfp"):
    test_prefix = test_prefix or prefix
    ref = load(f"{prefix}-{ref_engine}-mix.wav")
    test = load(f"{test_prefix}-{test_engine}-mix{test_suffix}.wav")
    w = fit if fit[2] else fit_warp(ref, test, prior, DRIFT_BAND)
    r, t = align(ref, test, w)
    g = ls_gain(r, t)
    row = {"lag": round(w[0], 1), "drift_ppm": round(w[1] * 1e6, 1), "drift_fit": w[2], "gain": round(g, 4), "snr_db": round(snr_db(r, g * t), 2),
           "lsd_db": round(lsd_db(r, g * t), 2)}
    if voices:
        row.update(envelopes(prefix, test_engine, test_prefix, w, g, voices))
    return row


def envelopes(prefix, test_engine, test_prefix, w, g, voices, voice_lag=False):
    """Per-voice envelope errors of the test stems, warped by `w` and scaled by `g`, against the reSIDfp stems;
    with `voice_lag`, each stem is shifted further by its `envelope_lag`."""
    row, errs, act = {}, [], []
    for v in range(1, voices + 1):
        rv, tv = align(load(f"{prefix}-residfp-v{v}.wav"), load(f"{test_prefix}-{test_engine}-v{v}.wav"), w)
        if voice_lag:
            k = envelope_lag(rv, tv)
            rv, tv = (rv[k:], tv[: len(tv) - k]) if k >= 0 else (rv[:k], tv[-k:])
        e = env_err_db(rv, g * tv) or (0.0, 0.0)
        row[f"env_v{v}_db"] = round(e[0], 2)
        errs.append(e)
        if env_err_db(rv, g * tv, ENV_MIN_FRAMES):
            act.append(e)
    row["env_max_db"] = round(max(m for m, _ in errs), 2)
    row["env_p95_max_db"] = round(max(p for _, p in errs), 2)
    row["env_act_max_db"] = round(max((m for m, _ in act), default=0.0), 2)
    row["env_act_p95_max_db"] = round(max((p for _, p in act), default=0.0), 2)
    return row


def activity(prefix):
    """Reference mix level (dBFS RMS) and the fraction of 10 ms frames above the -50 dBFS envelope gate."""
    x = load(f"{prefix}-residfp-mix.wav")
    e = envelope_db(x)
    return round(20 * np.log10(x.std() + 1e-12), 1), round(float(np.mean(e > ENV_GATE_DB)), 3)


def degenerate(row):
    """Subtunes whose spread is not a usable gate: silent, or audible for less than 3 of the 60 s (jingles and
    sound effects); their SNR/LSD come from a few hundred ms of sound plus the noise floor."""
    why = []
    if row["ref_rms_dbfs"] < -50:
        return "silent"
    if row["active_frac"] < MIN_ACTIVE:
        return f"short (<{MIN_ACTIVE * 60:.0f} s audible)"
    return ""


def subtune_row(args):
    prefix, info, fits, priors = args
    tune, n = re.match(r"(.+)-(\d+)$", os.path.basename(prefix)).groups()
    voices = 3 * int(info["sids"])
    rms, act = activity(prefix)
    row = {"tune": tune, "subtune": int(n), "format": info["format"], "model": info["model"], "sids": int(info["sids"]),
           "ref_rms_dbfs": rms, "active_frac": act,
           **compare(prefix, "resid", fits[(prefix, "resid", "")], voices=voices, prior=priors["resid"])}
    rerun = compare(prefix, "residfp", fits[(prefix, "residfp", ".rerun")], ".rerun", prior=priors["residfp"])
    row.update({"rerun_snr_db": rerun["snr_db"], "rerun_lsd_db": rerun["lsd_db"]})
    if fits.get((prefix, "vice", "")):  # optional, from render-vice.sh
        vice = compare(prefix, "vice", fits[(prefix, "vice", "")], prior=priors["vice"])
        row.update({"vice_drift_ppm": vice["drift_ppm"], "vice_snr_db": vice["snr_db"], "vice_lsd_db": vice["lsd_db"]})
    row["degenerate"] = degenerate(row)
    return row


MIN_ACTIVE = 0.05
STATS = ("snr_db", "lsd_db", "env_max_db", "env_p95_max_db", "env_act_max_db", "env_act_p95_max_db", "rerun_snr_db", "rerun_lsd_db", "drift_ppm",
         "vice_snr_db", "vice_lsd_db", "vice_drift_ppm")
# Issue 13 proposal (6581 corpus from roms/): corpus floors and medians for the emulator; the reSID spread must pass them.
FLOORS = {"snr_db": (">=", 1.5), "lsd_db": ("<=", 3.7), "env_max_db": ("<=", 13.0), "env_p95_max_db": ("<=", 20.0),
          "env_act_max_db": ("<=", 13.0), "env_act_p95_max_db": ("<=", 20.0),
          "rerun_snr_db": (">=", 45.0), "rerun_lsd_db": ("<=", 0.3)}
MEDIANS = {"snr_db": (">=", 10.7), "lsd_db": ("<=", 2.75)}


def summarize(name, rows):
    print(f"\n## {name}: {len(rows)} subtunes from {len({r['tune'] for r in rows})} tunes "
          f"({sum(bool(r['degenerate']) for r in rows)} flagged degenerate)")
    print("| metric | min | p5 | median | p95 | max |")
    print("|---|---|---|---|---|---|")
    for k in STATS:
        c = np.array([r[k] for r in rows if k in r], dtype=float)
        if len(c):
            q = np.percentile(c, [0, 5, 50, 95, 100])
            print(f"| {k} | " + " | ".join(f"{v:.2f}" for v in q) + " |")
    ok = lambda op, v, lim: v >= lim if op == ">=" else v <= lim
    for k, (op, lim) in FLOORS.items():
        bad = [f"{r['tune']}#{r['subtune']}={r[k]}" for r in rows if not ok(op, r[k], lim)]
        print(f"floor {k} {op} {lim}: {'ok' if not bad else 'FAIL ' + ', '.join(bad)}")
    for k, (op, lim) in MEDIANS.items():
        med = float(np.median([r[k] for r in rows]))
        print(f"median {k} {op} {lim}: {med:.2f} {'ok' if ok(op, med, lim) else 'FAIL'}")


def write_csv(path, rows):
    fields = []
    for r in rows:
        fields += [k for k in r if k not in fields]
    with open(path, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=fields)
        w.writeheader()
        w.writerows(rows)


def sidra_fit(args):
    """`(prefix, test_prefix)` -> its warp; `(prefix, test_prefix, prior)` -> its warp within the drift band."""
    prefix, test_prefix, prior = (*args, None)[:3]
    band = None if prior is None else DRIFT_BAND
    return prefix, fit_warp(load(f"{prefix}-residfp-mix.wav"), load(f"{test_prefix}-sidra-mix.wav"), prior, band)


def sidra_row(args):
    prefix, test_prefix, sids, fit, prior = args
    tune, n = re.match(r"(.+)-(\d+)$", os.path.basename(prefix)).groups()
    row = {"tune": tune, "subtune": int(n), **compare(prefix, "sidra", fit, voices=3 * sids, prior=prior, test_prefix=test_prefix)}
    # sidra's PSID driver follows vsid's timing (spec §3.7), which sidplayfp's doesn't; both clocks are exact, so no drift.
    vice = compare(prefix, "sidra", (0.0, 0.0, False), prior=0.0, test_prefix=test_prefix, ref_engine="vice")
    row.update({"vice_lag": vice["lag"], "vice_snr_db": vice["snr_db"], "vice_lsd_db": vice["lsd_db"]})
    # vsid has no stems. Where its timing differs, sidra and reSIDfp are uncorrelated and the least-squares
    # gain collapses, so the envelopes are compared at the mixes' loudness ratio instead, each voice at its own
    # envelope lag (issue 113).
    w = fit if fit[2] else fit_warp(load(f"{prefix}-residfp-mix.wav"), load(f"{test_prefix}-sidra-mix.wav"), prior, DRIFT_BAND)
    r, t = align(load(f"{prefix}-residfp-mix.wav"), load(f"{test_prefix}-sidra-mix.wav"), w)
    env = envelopes(prefix, "sidra", test_prefix, w, r.std() / max(t.std(), 1e-12), 3 * sids, voice_lag=True)
    row.update({f"vice_{k}": env[k] for k in ("env_act_max_db", "env_act_p95_max_db")})
    return row


def sidra_main(test_dir, out):
    """`--sidra DIR --out CSV`: sidra's mono renders `DIR/<tune>-<n>-sidra-{mix,v<k>}.wav` against the reSIDfp
    references, plus the mix against the VICE vsid one and the stems' envelopes at a loudness-matched gain
    (`vice_*`), one metrics row per subtune for
    `cargo xtask verify t2` to gate (spec §4.3)."""
    corpus = {r["tune"]: r for r in csv.DictReader(open(os.path.join(ROOT, ".cache", "t2", "corpus.csv")))}
    tests = sorted(glob.glob(os.path.join(test_dir, "*-sidra-mix.wav")))
    pairs = [(os.path.join(RENDER, os.path.basename(t)[: -len("-sidra-mix.wav")]), t[: -len("-sidra-mix.wav")]) for t in tests]
    with multiprocessing.Pool() as pool:
        fits = dict(pool.map(sidra_fit, pairs))
        drifts = [f[1] for f in fits.values() if f[2]]
        prior = float(np.median(drifts)) if drifts else 0.0
        fits.update(pool.map(sidra_fit, [(p, t, prior) for p, t in pairs if out_of_band(fits[p], prior)]))
        sids = lambda p: int(corpus[re.match(r"(.+)-\d+$", os.path.basename(p)).group(1)]["sids"])
        rows = pool.map(sidra_row, [(p, t, sids(p), fits[p], prior) for p, t in pairs])
    rows.sort(key=lambda r: (r["tune"], r["subtune"]))
    write_csv(out, rows)


def main():
    if "--sidra" in sys.argv:
        return sidra_main(sys.argv[sys.argv.index("--sidra") + 1], sys.argv[sys.argv.index("--out") + 1])
    corpus = {r["tune"]: r for r in csv.DictReader(open(os.path.join(ROOT, ".cache", "t2", "corpus.csv")))}
    mixes = sorted(glob.glob(os.path.join(RENDER, "*-residfp-mix.wav")))
    if not mixes:
        sys.exit("no renders; run scripts/t2-calibrate/render.sh first")
    prefixes = [p[: -len("-residfp-mix.wav")] for p in mixes]
    prefixes = [p for p in prefixes if re.match(r"(.+)-\d+$", os.path.basename(p)).group(1) in corpus]
    pairs = [(p, e, s) for p in prefixes for e, s in (("resid", ""), ("residfp", ".rerun"), ("vice", ""))]
    with multiprocessing.Pool() as pool:
        fits = dict(pool.map(fit_pair, pairs))
        priors = {}
        for e, s in (("resid", ""), ("residfp", ".rerun"), ("vice", "")):
            d = [f[1] for (p, e2, s2), f in fits.items() if (e2, s2) == (e, s) and f and f[2]]
            priors[e] = float(np.median(d)) if d else 0.0
        print("drift priors (ppm):", {e: round(d * 1e6, 1) for e, d in priors.items()})
        refit = [(*k, priors[k[1]]) for k, f in fits.items() if out_of_band(f, priors[k[1]])]
        print("refit within the drift band:", [f"{os.path.basename(k[0])} {k[1]}{k[2]}" for k in refit])
        fits.update(pool.map(fit_pair, refit))
        info = lambda p: corpus[re.match(r"(.+)-\d+$", os.path.basename(p)).group(1)]
        rows = pool.map(subtune_row, [(p, info(p), {k: v for k, v in fits.items() if k[0] == p}, priors) for p in prefixes])
    rows.sort(key=lambda r: (r["tune"], r["subtune"]))
    write_csv(os.path.join(ROOT, ".cache", "t2", "metrics.csv"), rows)
    groups = {g: [r for r in rows if (r["model"] if r["sids"] == 1 else "multisid") == g] for g in ("6581", "8580", "multisid")}
    for g, rs in groups.items():
        if rs:
            summarize(g, rs)
            summarize(f"{g} without degenerate", [r for r in rs if not r["degenerate"]])
            if "--baseline" in sys.argv:
                write_csv(os.path.join(ROOT, "scripts", "t2-calibrate", f"spread-{g}.csv"), rs)
            if "--out" in sys.argv:
                write_csv(os.path.join(sys.argv[sys.argv.index("--out") + 1], f"spread-{g}.csv"), rs)
    print("\ndegenerate:", [f"{r['tune']}#{r['subtune']} ({r['degenerate']})" for r in rows if r["degenerate"]])
    skipped = [f"{t} ({r['notes']})" for t, r in corpus.items() if r["renderable"] != "True"]
    print("not rendered:", skipped)


if __name__ == "__main__":
    main()
