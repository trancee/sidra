import sys, glob
sys.path.insert(0, "scripts/t2-calibrate")
import metrics as M
p = glob.glob(".cache/t2/**/Warhawk-2-residfp-v1.wav", recursive=True)[0][:-len("-residfp-v1.wav")]
for name, d in [("pre108", "pre"), ("merged", None), ("leak", "leak")]:
    tp = f".cache/proto111/{d}/Warhawk-2" if d else ".cache/t2/sidra/Warhawk-2"
    rm, tm = M.load(p + "-residfp-mix.wav"), M.load(tp + "-sidra-mix.wav")
    w = M.fit_warp(rm, tm, None, None); r, t = M.align(rm, tm, w)
    env = M.envelopes(p, "sidra", tp, w, r.std() / t.std(), 3)
    print(name, "vice_env_act_p95_max_db", env["env_act_p95_max_db"], "env_act_max_db", env["env_act_max_db"])
