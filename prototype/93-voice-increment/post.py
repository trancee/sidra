# PROTOTYPE (issue 93): ideal (unloaded) summer, then a static amp curve: tanh+tail vs tanh.
import numpy as np
from scipy.optimize import least_squares
o, _ = np.load('.cache/diag93/mix/levels.npy')
pts = []
for blk, full in [(1, False), (49, True)]:
    for filt in range(16):
        i = blk + 3*filt
        ins = [('E' if b == 3 else ('F' if full else 'S')) for b in range(4) if not filt >> b & 1]
        pts.append((ins, (o[i+1]-o[i])/1e3))
y = np.array([p[1] for p in pts])
# Voice-1 sustain sweep (n=1 and n=4): gives the curve's slope at two operating points.
sw1 = np.array([o[97+i]-o[97+15] for i in range(16)])/1e3; sw4 = np.array([o[114+i]-o[114+15] for i in range(16)])/1e3
P = lambda v: np.log1p(np.exp(v))
def curve(x, sw, t, kind): return -sw*np.tanh(x/sw) - (t*x if kind == 'tail' else 0)
def model(p, kind):
    z, e, r, a, b, sw, t = p
    I = np.array([sum({'S': z, 'F': z + r, 'E': e}[k] for k in ins) for ins, _ in pts])
    return a*curve(I, P(sw), P(t), kind) + b
for kind in ['tanh', 'tail']:
    best = None
    for s in range(200):
        rng = np.random.default_rng(s)
        p0 = [rng.normal(0, 3), rng.normal(0, 3), rng.normal(0, 3), rng.normal(0, 10), rng.normal(-20, 5), rng.normal(0, 2), rng.normal(-1, 2)]
        r = least_squares(lambda p: model(p, kind) - y, p0)
        if best is None or r.cost < best.cost: best = r
    p = best.x
    print(kind, 'rms %.3f' % np.sqrt(np.mean(best.fun**2)), 'z e r', np.round(p[:3], 3), 'a %.2f b %.2f sw %.3f t %.3f' % (p[3], p[4], P(p[5]), P(p[6])))
    print('   resid', np.round(best.fun, 1))
    z, e, r, a, b, sw, t = p
    for n, base in [(1, z), (4, 3*z + e)]:
        g = a*(curve(base + r, P(sw), P(t), kind) - curve(base, P(sw), P(t), kind))
        print(f'   predicted full-voice swing at n={n}: {g:.2f}  (oracle sweep {[sw1, sw4][n > 1][0]:.2f})')
