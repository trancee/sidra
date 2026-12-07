# PROTOTYPE (issue 93): HP-inverted static mixer levels, oracle vs sidra.
import numpy as np, sys
d = np.fromfile('.cache/diag93/mix/mix.f64').reshape(-1, 2)
fs = 985248; fc = 1.2372116458937017; a = 1/(1+2*np.pi*fc/fs)
def inv(y):
    x = np.empty_like(y); x[0] = y[0]; x[1:] = y[1:]/a - y[:-1]; return np.cumsum(x)
O = inv(d[:, 0]); S = inv(d[:, 1])
segs = [l.split(' ', 2) for l in open('.cache/diag93/mix/mix.segs')]
G = [(int(s), int(n), [int(x, 16) for x in r.strip('[]\n').split(',')]) for s, n, r in segs]
lv = lambda X, s, n: X[s+n-20000:s+n].mean()
o = np.array([lv(O, s, n) for s, n, _ in G]); s = np.array([lv(S, s, n) for s, n, _ in G])
np.save('.cache/diag93/mix/levels.npy', np.vstack([o, s]))
A = np.vstack([s, np.ones_like(s)]).T; k, b = np.linalg.lstsq(A, o, rcond=None)[0]
print(f"affine k {k:.1f}  rms {np.sqrt(np.mean((A@[k,b]-o)**2)):.0f}")
sk = s*k
def name(filt):
    return ''.join(n for i, n in enumerate(['1', '2', '3', 'E']) if not filt >> i & 1) or '-'
for blk, lab in [(1, 'silent'), (49, 'full')]:
    print(f"--- {lab} voices: direct set: volF-vol0 (oracle/sim k), vol8-vol0")
    for filt in range(16):
        i = blk + 3*filt
        print(f"{name(filt):5s} F {(o[i+1]-o[i])/1e3:7.1f} / {(sk[i+1]-sk[i])/1e3:7.1f}   8 {(o[i+2]-o[i])/1e3:7.1f} / {(sk[i+2]-sk[i])/1e3:7.1f}")
print("--- voice 1 sustain F..0 (+gate retrigger), rel. to S=0: alone | with silent 2,3,E")
for j, start in enumerate([97, 114]):
    r = [o[start+i] - o[start+15] for i in range(17)]; q = [sk[start+i] - sk[start+15] for i in range(17)]
    print(['alone', 'all'][j], ' '.join(f"{x/1e3:5.1f}" for x in r))
    print('  sim', ' '.join(f"{x/1e3:5.1f}" for x in q))
