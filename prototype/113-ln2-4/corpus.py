# PROTOTYPE (issue 113 C2): mix snr/lsd gates (spread + margin) under the spline and the sinc warp, corpus-wide.
import sys, os, re
sys.path.insert(0, os.path.dirname(__file__)); import sincwarp as S
M = S.M
from multiprocessing import Pool
def one(item):
    name, refname = item
    res = {}
    for mode in ("old", "new"):
        M.window_lag, M.warp = S.OLD if mode == "old" else (S.window_lag, S.warp)
        ref = M.load(f".cache/t2/render/{name}-{'vice' if refname=='vsid' else 'residfp'}-mix.wav")
        _, s, l = S.score(ref, M.load(f".cache/t2/sidra/{name}-sidra-mix.wav"))
        sref = M.load(f".cache/t2/render/{name}-residfp-mix.wav")
        _, ss, sl = S.score(sref, M.load(f".cache/t2/render/{name}-resid-mix.wav"))
        res[mode] = (s, l, ss, sl)
    return name, refname, res
if __name__ == "__main__":
    items = []
    for line in open(".cache/verify/t2.txt"):
        m = re.match(r"verify t2: (\S+) #(\d+) \((vsid|reSIDfp)\)", line)
        if m: items.append((f"{m[1]}-{m[2]}", m[3]))
    with Pool(9) as p:
        for name, refname, r in p.imap_unordered(one, items):
            o, n = r["old"], r["new"]
            f = lambda x: ("F" if (x[0] < x[2] - 3.0 or x[1] > x[3] + 0.5) else "p")
            print(f"{name:26s} {refname:7s} old {f(o)} snr {o[0]:5.2f}/{o[2]-3:5.2f} lsd {o[1]:4.2f}/{o[3]+0.5:4.2f}   new {f(n)} snr {n[0]:5.2f}/{n[2]-3:5.2f} lsd {n[1]:4.2f}/{n[3]+0.5:4.2f}", flush=True)
