#!/usr/bin/env python3
"""T2 metrics: reSIDfp (reference) vs reSID, reSIDfp vs its own rerun (noise floor), and
optionally reSIDfp vs VICE vsid reSID (mix only).

Pipeline per subtune: DC-block (20 Hz 1st-order HP) -> cross-correlation lag (+-250 ms) on the mix in 1 s
windows, robust (exhaustive RANSAC + inlier LS) linear fit lag(t) = lag0 + drift*t (sidplayfp 2.16 reSIDfp emits ~219 ppm
more samples per emulated second than reSID) -> cubic-spline time-warp of the test signal onto the
reference -> least-squares gain -> SNR, STFT log-spectral distance, per-voice envelope error.
Run with .tools/venv/bin/python; reads .cache/t2/render, writes .cache/t2/metrics.csv.
"""
import csv
import glob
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
ACTIVE_RMS = 10 ** (ENV_GATE_DB / 20)  # windows quieter than this are ignored for alignment


def load(path):
    x = np.fromfile(path, dtype=np.int16, offset=44).astype(np.float64) / 32768.0
    b, a = signal.butter(1, 20.0, "highpass", fs=FS)
    return signal.lfilter(b, a, x)


def window_lag(ref, test, start, n):
    """Lag k (ref[m] ~ test[m - k]) maximising cross-correlation, and its normalised peak."""
    x, y = ref[start: start + n], test[start: start + n]
    if len(x) < n or len(y) < n or min(x.std(), y.std()) < ACTIVE_RMS:
        return None
    x, y = x - x.mean(), y - y.mean()
    c = signal.correlate(x, y, mode="full", method="fft")[n - 1 - MAX_LAG: n + MAX_LAG]
    k = int(np.argmax(c))
    return k - MAX_LAG, c[k] / np.sqrt(np.dot(x, x) * np.dot(y, y))


def fit_warp(ref, test, prior=None):
    """Returns (lag0, drift, confident) with lag(m) = lag0 + drift * m in samples.

    1 s non-silent windows every 1 s; RANSAC over all window pairs (inliers within 2 samples), then a
    least-squares refit on the inliers. Rejects correlation peaks at multiples of a musical period.
    Short tunes without enough evidence use the corpus-wide drift `prior` of the same engine pair.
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
    best = None
    for i in range(len(m)):
        for j in range(i + 1, len(m)):
            d = (k[j] - k[i]) / (m[j] - m[i])
            inl = np.abs(k - (k[i] + d * (m - m[i]))) <= 2
            if best is None or inl.sum() > best.sum():
                best = inl
    if best.sum() < 3 or np.ptp(m[best]) < 5 * FS:  # not enough evidence for a drift estimate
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


def env_err_db(ref, test):
    er, et = envelope_db(ref), envelope_db(test)
    m = er > ENV_GATE_DB
    if not m.any():
        return 0.0, 0.0
    d = np.abs(er[m] - et[m])
    return float(np.mean(d)), float(np.percentile(d, 95))


def drift_prior(prefixes, test_engine, test_suffix=""):
    drifts = []
    for prefix in prefixes:
        path = f"{prefix}-{test_engine}-mix{test_suffix}.wav"
        if os.path.exists(path):
            _, d, ok = fit_warp(load(f"{prefix}-residfp-mix.wav"), load(path))
            if ok:
                drifts.append(d)
    return float(np.median(drifts)) if drifts else 0.0


def compare(prefix, test_engine, test_suffix="", mix_only=False, prior=None):
    ref = load(f"{prefix}-residfp-mix.wav")
    test = load(f"{prefix}-{test_engine}-mix{test_suffix}.wav")
    w = fit_warp(ref, test, prior)
    r, t = align(ref, test, w)
    g = ls_gain(r, t)
    row = {"lag": round(w[0], 1), "drift_ppm": round(w[1] * 1e6, 1), "drift_fit": w[2], "gain": round(g, 4), "snr_db": round(snr_db(r, g * t), 2),
           "lsd_db": round(lsd_db(r, g * t), 2)}
    if mix_only:
        return row
    means, p95s = [], []
    for v in (1, 2, 3):
        rv, tv = align(load(f"{prefix}-residfp-v{v}.wav"), load(f"{prefix}-{test_engine}-v{v}.wav"), w)
        m, p = env_err_db(rv, g * tv)
        row[f"env_v{v}_db"] = round(m, 2)
        means.append(m)
        p95s.append(p)
    row["env_max_db"] = round(max(means), 2)
    row["env_p95_max_db"] = round(max(p95s), 2)
    return row


def main():
    mixes = sorted(glob.glob(os.path.join(RENDER, "*-residfp-mix.wav")))
    if not mixes:
        sys.exit("no renders; run scripts/t2-calibrate/render.sh first")
    prefixes = [p[: -len("-residfp-mix.wav")] for p in mixes]
    priors = {e: drift_prior(prefixes, e, sfx) for e, sfx in (("resid", ""), ("residfp", ".rerun"), ("vice", ""))}
    print("drift priors (ppm):", {e: round(d * 1e6, 1) for e, d in priors.items()})
    rows = []
    for prefix in prefixes:
        tune, n = re.match(r"(.+)-(\d+)$", os.path.basename(prefix)).groups()
        row = {"tune": tune, "subtune": int(n), **compare(prefix, "resid", prior=priors["resid"])}
        rerun = compare(prefix, "residfp", ".rerun", mix_only=True, prior=priors["residfp"])
        row.update({"rerun_snr_db": rerun["snr_db"], "rerun_lsd_db": rerun["lsd_db"]})
        if os.path.exists(f"{prefix}-vice-mix.wav"):  # optional, from render-vice.sh
            vice = compare(prefix, "vice", mix_only=True, prior=priors["vice"])
            row.update({"vice_drift_ppm": vice["drift_ppm"], "vice_snr_db": vice["snr_db"], "vice_lsd_db": vice["lsd_db"]})
        rows.append(row)
        print(row, flush=True)
    rows.sort(key=lambda r: (r["tune"], r["subtune"]))
    out = os.path.join(ROOT, ".cache", "t2", "metrics.csv")
    with open(out, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)

    def col(k):
        return np.array([r[k] for r in rows], dtype=float)

    print(f"\n{len(rows)} subtunes -> {out}")
    print("| metric | min | median | max |")
    print("|---|---|---|---|")
    for k in ("snr_db", "lsd_db", "env_max_db", "env_p95_max_db", "rerun_snr_db", "rerun_lsd_db", "lag", "drift_ppm",
              "vice_snr_db", "vice_lsd_db", "vice_drift_ppm"):
        if k not in rows[0]:
            continue
        c = col(k)
        print(f"| {k} | {c.min():.2f} | {np.median(c):.2f} | {c.max():.2f} |")


if __name__ == "__main__":
    main()
