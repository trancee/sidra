"""PROTOTYPE (issue 106): where does sidra's mix carry energy the reference lacks? Unscaled band powers."""
import sys, numpy as np
sys.path.insert(0, "scripts/t2-calibrate")
import metrics as M
from scipy import signal
BANDS=[(0,20),(20,60),(60,200),(200,2000),(2000,24000)]
def bands(x):
    f,p=signal.welch(x,fs=M.FS,nperseg=8192)
    return [10*np.log10(p[(f>=lo)&(f<hi)].sum()+1e-20) for lo,hi in BANDS]
for arg in sys.argv[1:]:
    tune,song=arg.split(":")
    ref=M.load(f".cache/t2/render/{tune}-{song}-residfp-mix.wav")
    print(f"{tune} {song}  bands dB " + " ".join(f"{lo}-{hi}" for lo,hi in BANDS))
    print(f"  ref        " + " ".join(f"{v:7.1f}" for v in bands(ref)))
    for b in ["main","combo"]:
        x=M.load(f"/tmp/stems106/{tune}-{song}-{b}-mix.wav")
        w=M.fit_warp(ref,x); r,t=M.align(ref,x,w); g=M.ls_gain(r,t)
        print(f"  {b:6} g={g:5.2f} " + " ".join(f"{v:7.1f}" for v in bands(g*t)) + f"   rms ref {np.sqrt(np.mean(r**2)):.4f} sidra*g {np.sqrt(np.mean((g*t)**2)):.4f}")
