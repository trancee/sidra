import sys, glob, numpy as np
sys.path.insert(0, "scripts/t2-calibrate")
import metrics as M
p = glob.glob(".cache/t2/**/Warhawk-2-residfp-v1.wav", recursive=True)[0][:-len("-residfp-v1.wav")]
tp = ".cache/t2/sidra/Warhawk-2"
rm, tm = M.load(p + "-residfp-mix.wav"), M.load(tp + "-sidra-mix.wav")
w = M.fit_warp(rm, tm, None, None); r, t = M.align(rm, tm, w); g = r.std() / t.std()
rv, tv = M.align(M.load(f"{p}-residfp-v1.wav"), M.load(f"{tp}-sidra-v1.wav"), w)
er, et = M.envelope_db(rv), M.envelope_db(g * tv)
m = er > M.ENV_GATE_DB
idx = np.where(m & (np.abs(et - er) > 2.0))[0]
print("bad frames", len(idx), "first", idx[:40])
for i in idx[:6]:
    s = slice(max(i - 6, 0), i + 4)
    print(f"frame {i} ({i/100:.2f} s): ref", np.round(er[s], 1), "\n   sidra", np.round(et[s], 1))
