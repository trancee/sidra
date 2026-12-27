import sys, numpy as np
from scipy import signal
sys.path.insert(0, "scripts/t2-calibrate"); import metrics as m
p = sys.argv[1]
S, O = np.load(p + ".s48.npy"), np.load(p + ".o48.npy")
g = m.ls_gain(O, S); S = g * S
f, _, r = signal.stft(O, fs=48000, nperseg=m.NFFT, noverlap=m.NFFT - m.HOP)
_, _, t = signal.stft(S, fs=48000, nperseg=m.NFFT, noverlap=m.NFFT - m.HOP)
pr, pt = np.abs(r)**2, np.abs(t)**2
eps = pr.max() * 1e-8
d = 10*np.log10(pr+eps) - 10*np.log10(pt+eps)
lvl = 10*np.log10((pr+eps)/pr.max())
act = pr.sum(0) > eps*pr.shape[0]
d, lvl = d[:, act], lvl[:, act]
print("lsd", np.mean(np.sqrt(np.mean(d**2, 0))).round(3), "gain", round(g,1))
print("band(Hz)        bias(ref-sidra dB)  rms")
for lo, hi in [(0,125),(125,500),(500,2000),(2000,6000),(6000,12000),(12000,24000)]:
    k = (f>=lo)&(f<hi); x = d[k]
    print(f"{lo:>6}-{hi:<6} {x.mean():8.2f} {np.sqrt((x**2).mean()):8.2f}")
print("level below peak  bias rms share-of-msd")
tot = (d**2).sum()
for lo, hi in [(0,-20),(-20,-40),(-40,-60),(-60,-80),(-80,-200)]:
    k = (lvl<=lo)&(lvl>hi); x = d[k]
    print(f"{lo:>5}..{hi:<5} {x.mean():7.2f} {np.sqrt((x**2).mean()):7.2f} {(x**2).sum()/tot:6.1%}")
