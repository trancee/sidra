# PROTOTYPE (issue 113): T2 mix metrics with the metric's warp fit vs a whole-sample shift at zero drift.
import sys, glob, os, numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../scripts/t2-calibrate")); import metrics as M
from multiprocessing import Pool
def one(name):
    ref=M.load(f'.cache/t2/render/{name}-vice-mix.wav'); t=M.load(f'.cache/t2/sidra/{name}-sidra-mix.wav')
    w=M.fit_warp(ref,t); r,a=M.align(ref,t,w); g=M.ls_gain(r,a)
    L=int(round(w[0])); n=min(len(ref),len(t))-1000; rr=ref[1000:n]; aa=t[1000-L:n-L]; g2=M.ls_gain(rr,aa)
    return f"{name:22s} lag {w[0]:8.3f} drift {w[1]*1e6:6.2f}ppm  warp: snr {M.snr_db(r,g*a):5.2f} lsd {M.lsd_db(r,g*a):4.2f}  int: snr {M.snr_db(rr,g2*aa):5.2f} lsd {M.lsd_db(rr,g2*aa):4.2f}"
if __name__ == '__main__':
    with Pool(8) as p:
        for l in p.map(one, sys.argv[1:]): print(l, flush=True)
