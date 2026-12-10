# PROTOTYPE (issue 93): DC-restored static levels by FILT, oracle vs sim (mix93r output).
import numpy as np, sys
d = np.fromfile(sys.argv[1]).reshape(-1, 2)
fs = 985248; fc = 1.2327172001174742; a = 1 / (1 + 2 * np.pi * fc / fs)
def inv(y):
    x = np.empty_like(y); x[0] = y[0]; x[1:] = y[1:] / a - y[:-1]; return np.cumsum(x)
O = inv(d[:, 0]); S = inv(d[:, 1])
segs = [l.split(' ', 2) for l in open(sys.argv[1].replace('.f64', '.segs'))]
G = [(int(s0), int(n), [int(x, 16) for x in r.strip('[]\n').split(',')]) for s0, n, r in segs]
lv = lambda X, s0, n: X[s0 + n - 20000:s0 + n].mean()
# parts A and B: 16 FILT x 3 vols each, after the first settle segment
blocks = G[1:1 + 96]
o = np.array([lv(O, s0, n) for s0, n, _ in blocks]); s = np.array([lv(S, s0, n) for s0, n, _ in blocks])
A = np.vstack([s, np.ones_like(s)]).T; k, b = np.linalg.lstsq(A, o, rcond=None)[0]
sm = k * s + b
print(f"affine gain {k:.1f}, resid rms {np.sqrt(np.mean((sm - o) ** 2)):.0f}")
for part, name in [(0, 'silent'), (1, 'full')]:
    print(f"{name}: FILT  vol0 o/s (k)   volF o/s   vol8 o/s   (volF-vol0) o/s")
    for f in range(16):
        i = part * 48 + f * 3
        r = [(o[i + j] / 1000, sm[i + j] / 1000) for j in range(3)]
        print(f"  {f:02x} " + "  ".join(f"{x:6.1f}/{y:6.1f}" for x, y in r) + f"   {r[1][0]-r[0][0]:6.1f}/{r[1][1]-r[0][1]:6.1f}")
