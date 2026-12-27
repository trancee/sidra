# PROTOTYPE (issue 115): per-frame lsd (sidra vs reSIDfp, same writes) grouped by filter regime.
import sys, numpy as np
from scipy import signal
sys.path.insert(0, "scripts/t2-calibrate"); import metrics as m
dump, p = sys.argv[1], sys.argv[2]
CLK, FS, N, H = 985248, 48000, 2048, 1024
ev = []
for line in open(dump).read().split("\n")[1:]:
    if line:
        c, chip, r, v = map(int, line.split()); 
        if chip == 0: ev.append((c, r, v))
def lsd_frames(p):
    S, O = np.load(p + ".s48.npy"), np.load(p + ".o48.npy"); S = m.ls_gain(O, S) * S
    _, _, ZO = signal.stft(O, FS, nperseg=N, noverlap=N - H, boundary=None, padded=False)
    _, _, ZS = signal.stft(S, FS, nperseg=N, noverlap=N - H, boundary=None, padded=False)
    PO, PS = np.abs(ZO) ** 2, np.abs(ZS) ** 2
    eps = PO.max() * 1e-8
    d = 10 * np.log10((PO + eps) / (PS + eps))
    loud = 10 * np.log10(PO.sum(0) / PO.sum(0).max() + 1e-12)
    global D; D = d
    return np.sqrt((d ** 2).mean(0)), loud
full, loud = lsd_frames(p); DF = D; nf, _ = lsd_frames(p + "-nf"); DN = D
k = min(len(full), len(nf)); full, nf, loud = full[:k], nf[:k], loud[:k]
# state at each frame centre (cycles; dump cycles count from load, the harness starts at 0 = first write?)
regs = np.zeros(32, int); st = []; j = 0
t0 = 0  # harness replays dump cycles relative to the first line's base used in proto115.rs
for f in range(k):
    cyc = int((f * H + N / 2) / FS * CLK) + t0
    while j < len(ev) and ev[j][0] <= cyc:
        regs[ev[j][1]] = ev[j][2]; j += 1
    fc = (regs[0x16] << 3) | (regs[0x15] & 7); res = regs[0x17] >> 4; route = regs[0x17] & 7; mode = (regs[0x18] >> 4) & 7
    st.append((mode if route else 0, res, fc, route))
st = np.array(st)
ok = (loud > -40) & (np.arange(k) * H / FS > 1.0)
print(f"{p}: frames {ok.sum()} lsd full {full[ok].mean():.2f} nofilt {nf[ok].mean():.2f}")
names = {0: "none", 1: "LP", 2: "BP", 3: "LP+BP", 4: "HP", 5: "LP+HP", 6: "BP+HP", 7: "all"}
for mode in np.unique(st[ok, 0]):
    for rlo, rhi in [(0, 7), (8, 11), (12, 15)]:
        for flo, fhi in [(0, 127), (128, 511), (512, 1023), (1024, 2047)]:
            s = ok & (st[:, 0] == mode) & (st[:, 1] >= rlo) & (st[:, 1] <= rhi) & (st[:, 2] >= flo) & (st[:, 2] <= fhi)
            if mode == 0 and (rlo, flo) != (0, 0):
                s = ok & (st[:, 0] == 0) & False
            if mode == 0:
                s = ok & (st[:, 0] == 0)
            if s.sum() >= 5:
                print(f"  {names[mode]:6} r{rlo:2}-{rhi:<2} fc{flo:4}-{fhi:<4} n={s.sum():4d} full {full[s].mean():.2f} nofilt {nf[s].mean():.2f} excess {full[s].mean()-nf[s].mean():+.2f}")
                fr = np.arange(N // 2 + 1) * FS / N
                prof = []
                for lo in [60, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]:
                    b = (fr >= lo) & (fr < 2 * lo)
                    x, y = DF[b][:, s[:DF.shape[1]]], DN[b][:, s[:DN.shape[1]]]; prof.append(f"{x.mean():+4.1f}/{np.sqrt((x**2).mean()):3.1f}/{np.sqrt((y**2).mean()):3.1f}")
                print("      ref-sidra dB mean/rms full/rms nofilt @63..16k:", " ".join(prof))
            if mode == 0: break
        if mode == 0: break
