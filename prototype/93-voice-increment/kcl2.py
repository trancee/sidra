# PROTOTYPE (issue 93): physical amp-curve variants for the one-node mixer, fitted to the oracle.
import numpy as np, sys
from scipy.optimize import least_squares, brentq
o, _ = np.load('.cache/diag93/mix/levels.npy')
pts = []
for blk, full in [(1, False), (49, True)]:
    for filt in range(16):
        i = blk + 3*filt
        ins = [('E' if b == 3 else ('F' if full else 'S')) for b in range(4) if not filt >> b & 1]
        pts.append((ins, (o[i+1]-o[i])/1e3))
y = np.array([p[1] for p in pts])
P = lambda v: np.log1p(np.exp(v))  # softplus keeps physical parameters positive
def amps(kind, q):
    if kind == 'tanh':
        A, sw = P(q[0]), P(q[1]); return lambda x: -sw*np.tanh(A*x/sw)
    if kind == 'tail':
        A, sw, t = P(q[0]), P(q[1]), P(q[2]); return lambda x: -sw*np.tanh(A*x/sw) - t*x
    if kind == 'asym':
        A, hi, lo = P(q[0]), P(q[1]), P(q[2])
        return lambda x: np.where(x < 0, hi*np.tanh(-A*x/hi), -lo*np.tanh(A*x/lo))
    if kind == 'asymtail':
        A, hi, lo, t = P(q[0]), P(q[1]), P(q[2]), P(q[3])
        return lambda x: np.where(x < 0, hi*np.tanh(-A*x/hi), -lo*np.tanh(A*x/lo)) - t*x
NQ = dict(tanh=2, tail=3, asym=3, asymtail=4)
def model(kind, p):
    z, e, r, rho, a, b = p[:6]; amp = amps(kind, p[6:]); rho = P(rho)
    out = []
    for ins, _ in pts:
        v = [{'S': z, 'F': z + r, 'E': e}[k] for k in ins]
        f = lambda x: sum(vi - x for vi in v) + (amp(x) - x)/rho
        out.append(a*amp(brentq(f, -100, 100)) + b)
    return np.array(out)
rng = np.random.default_rng(1)
for kind in sys.argv[1:]:
    best = None
    for t in range(25):
        p0 = list(rng.normal(0, 3, 3)) + [rng.normal(0, 1), rng.normal(0, 10), rng.normal(0, 10)] + list(rng.normal(1, 1.5, NQ[kind]))
        try:
            r = least_squares(lambda p: model(kind, p) - y, p0)
        except Exception:
            continue
        if best is None or r.cost < best.cost: best = r
    p = best.x
    print(kind, 'rms %.3f' % np.sqrt(np.mean(best.fun**2)), 'z e r', np.round(p[:3], 3), 'rho %.3f a %.2f b %.2f' % (P(p[3]), p[4], p[5]), 'amp', np.round(P(p[6:]), 3), flush=True)
    print('   resid', np.round(best.fun, 1))
