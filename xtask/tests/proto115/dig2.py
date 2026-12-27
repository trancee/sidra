import sys, numpy as np
p = sys.argv[1]
s = np.fromfile(p + ".regs3", dtype=np.uint8).reshape(-1, 2)
o = np.fromfile(p + ".oracle.bin", dtype=np.uint8).reshape(-1, 4)[:, 2:4]
# control register per cycle from stim (slot 2 = reg 0x12)
ctrl = np.zeros(len(s), np.uint8); t = 0; cur = 0
for line in open(p + ".stim"):
    a = line.split()
    if a[0] == "w" and int(a[1], 16) == 0x12: cur = int(a[2], 16)
    elif a[0] == "c": n = int(a[1]); ctrl[t:t+n] = cur; t += n
for i, name in enumerate(("osc3", "env3")):
    bad = s[:, i] != o[:, i]
    idx = np.nonzero(bad)[0]
    if len(idx) == 0: continue
    runs = np.split(idx, np.nonzero(np.diff(idx) > 1)[0] + 1)
    print(name, "runs", len(runs), "longest", max(len(r) for r in runs), "first runs", [(int(r[0]), len(r)) for r in runs[:4]])
    w = ctrl[bad] >> 4
    u, c = np.unique(w, return_counts=True)
    tot = np.unique(ctrl >> 4, return_counts=True)
    print("  by waveform nibble (mismatch/total cycles):", {int(a): (int(b), int(dict(zip(*tot))[a])) for a, b in zip(u, c)})
