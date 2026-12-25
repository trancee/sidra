import sys, numpy as np
sys.path.insert(0, "scripts/t2-calibrate")
import metrics as M
ref = ".cache/t2/render/Warhawk-2" if False else None
import glob, os
p = [d for d in glob.glob(".cache/t2/**/Warhawk-2-residfp-v1.wav", recursive=True)][0]
prefix = p[:-len("-residfp-v1.wav")]
for name, tp in [("pre108", ".cache/proto111/pre/Warhawk-2"), ("merged", ".cache/t2/sidra/Warhawk-2")]:
    rm, tm = M.load(prefix + "-residfp-mix.wav"), M.load(tp + "-sidra-mix.wav")
    w = M.fit_warp(rm, tm, None, None)
    r, t = M.align(rm, tm, w)
    g = r.std() / t.std()
    print(name, "warp", w, "gain", round(g, 4))
    for v in (1, 2, 3):
        rv, tv = M.align(M.load(f"{prefix}-residfp-v{v}.wav"), M.load(f"{tp}-sidra-v{v}.wav"), w)
        er, et = M.envelope_db(rv), M.envelope_db(g * tv)
        m = er > M.ENV_GATE_DB
        d = et[m] - er[m]
        print(f"  v{v}: frames {m.sum()} mean|d| {np.abs(d).mean():.3f} p95|d| {np.percentile(np.abs(d),95):.3f} bias {d.mean():+.3f}")
        for lo in range(-50, 0, 5):
            b = (er[m] >= lo) & (er[m] < lo + 5)
            if b.sum():
                print(f"    ref {lo:>4}..{lo+5:>4} dB: n {b.sum():5d} mean {d[b].mean():+.3f} p95|d| {np.percentile(np.abs(d[b]),95):.3f}")
