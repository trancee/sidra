import sys, numpy as np
sys.path.insert(0, "scripts/t2-calibrate"); import metrics as m
from scipy import signal
p = sys.argv[1]
S, O = np.load(p + ".s48.npy"), np.load(p + ".o48.npy")
S = m.ls_gain(O, S) * S
# high-pass at 150 Hz to separate the LF part
b, a = signal.butter(4, 150, "hp", fs=48000)
for name, (x, y) in {"broadband": (O, S), "hp150": (signal.filtfilt(b,a,O), signal.filtfilt(b,a,S))}.items():
    n = 2400  # 50 ms
    k = len(x)//n
    ex = (x[:k*n].reshape(k,n)**2).mean(1); ey = (y[:k*n].reshape(k,n)**2).mean(1)
    top = ex.max()
    lv = 10*np.log10(ex/top+1e-12); r = 10*np.log10((ex+1e-9*top)/(ey+1e-9*top))
    print(name)
    for lo, hi in [(0,-6),(-6,-12),(-12,-20),(-20,-30),(-30,-45),(-45,-90)]:
        s = (lv<=lo)&(lv>hi)
        if s.any(): print(f"  frame {lo:>4}..{hi:<4} n={s.sum():4d} ref/sidra dB median {np.median(r[s]):6.2f} p10 {np.percentile(r[s],10):6.2f} p90 {np.percentile(r[s],90):6.2f}")
