# PROTOTYPE (issue 113 C2): Kaiser-windowed sinc warp + parabolic sub-sample window lags, against metrics.py's
# spline warp. Prints old/new snr and lsd for sidra~vsid and the spread pair reSID~reSIDfp.
import sys, os, numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../scripts/t2-calibrate")); import metrics as M
from scipy import signal
from multiprocessing import Pool
TAPS, BETA = 32, 8.6

def window_lag(ref, test, start, n):
    x, y = ref[start: start + n], test[start: start + n]
    if len(x) < n or len(y) < n or min(x.std(), y.std()) < M.ACTIVE_RMS:
        return None
    x, y = x - x.mean(), y - y.mean()
    c = signal.correlate(x, y, mode="full", method="fft")[n - 1 - M.MAX_LAG: n + M.MAX_LAG]
    k = int(np.argmax(c))
    d = 0.0
    if 0 < k < len(c) - 1:
        den = c[k - 1] - 2 * c[k] + c[k + 1]
        if den < 0:
            d = 0.5 * (c[k - 1] - c[k + 1]) / den
    return k - M.MAX_LAG + d, c[k] / np.sqrt(np.dot(x, x) * np.dot(y, y))

def warp(test, lag0, drift, n):
    m = np.arange(n, dtype=np.float64)
    src = m - (lag0 + drift * m)
    valid = (src >= TAPS) & (src <= len(test) - 1 - TAPS)
    base = np.floor(src[valid]).astype(np.int64); frac = src[valid] - base
    acc = np.zeros(len(base))
    for k in range(-TAPS + 1, TAPS + 1):
        t = frac - k
        h = np.sinc(t) * np.kaiser_like(t) if False else np.sinc(t) * np.i0(BETA * np.sqrt(np.clip(1 - (t / TAPS) ** 2, 0, None))) / np.i0(BETA)
        acc += h * test[base + k]
    out = np.zeros(n); out[valid] = acc
    return out, valid

def score(ref, t):
    w = M.fit_warp(ref, t); r, a = M.align(ref, t, w); g = M.ls_gain(r, a)
    return w, M.snr_db(r, g * a), M.lsd_db(r, g * a)

def one(name):
    out = [name.ljust(20)]
    for lab, refp, testp in (("sidra~vsid", f".cache/t2/render/{name}-vice-mix.wav", f".cache/t2/sidra/{name}-sidra-mix.wav"),
                             ("resid~residfp", f".cache/t2/render/{name}-residfp-mix.wav", f".cache/t2/render/{name}-resid-mix.wav")):
        ref, t = M.load(refp), M.load(testp)
        M.window_lag, M.warp = OLD
        w0, s0, l0 = score(ref, t)
        M.window_lag, M.warp = window_lag, warp
        w1, s1, l1 = score(ref, t)
        out.append(f"{lab}: drift {w0[1]*1e6:7.2f}->{w1[1]*1e6:7.2f}ppm snr {s0:5.2f}->{s1:5.2f} lsd {l0:4.2f}->{l1:4.2f}")
    return "  ".join(out)

OLD = (M.window_lag, M.warp)
if __name__ == "__main__":
    with Pool(8) as p:
        for l in p.map(one, sys.argv[1:]): print(l, flush=True)
