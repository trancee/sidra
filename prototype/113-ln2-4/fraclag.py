# PROTOTYPE (issue 113): zero drift + the warp's mean lag (fractional, spline) vs whole-sample shift.
import sys, os, numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../scripts/t2-calibrate")); import metrics as M
from multiprocessing import Pool
def one(name):
    ref=M.load(f'.cache/t2/render/{name}-vice-mix.wav'); t=M.load(f'.cache/t2/sidra/{name}-sidra-mix.wav')
    w=M.fit_warp(ref,t); mid=w[0]+w[1]*len(ref)/2
    out=[name.ljust(22), f"mean lag {mid:8.3f}"]
    for lab,lag in (("frac-spline",mid),("int",round(mid))):
        r,a=M.align(ref,t,(lag,0.0)); g=M.ls_gain(r,a); out.append(f"{lab}: snr {M.snr_db(r,g*a):5.2f} lsd {M.lsd_db(r,g*a):4.2f}")
    return "  ".join(out)
if __name__ == '__main__':
    with Pool(8) as p:
        for l in p.map(one, sys.argv[1:]): print(l, flush=True)
