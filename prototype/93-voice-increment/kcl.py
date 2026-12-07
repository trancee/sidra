# PROTOTYPE (issue 93): can a one-node KCL mixer (tanh amp) explain the oracle's static levels?
import numpy as np
from scipy.optimize import least_squares, brentq
o, _ = np.load('.cache/diag93/mix/levels.npy')
pts = []  # (inputs: list of 'silent'/'full', y in k)
for blk, full in [(1, False), (49, True)]:
    for filt in range(16):
        i = blk + 3*filt
        ins = [('E' if b == 3 else ('F' if full else 'S')) for b in range(4) if not filt >> b & 1]
        pts.append((ins, (o[i+1]-o[i])/1e3, (o[i+2]-o[i])/1e3))
y = np.array([p[1] for p in pts])
def mix(ins, z, e, r, A, sw, rho):
    v = [ {'S': z, 'F': z + r, 'E': e}[k] for k in ins ]
    amp = lambda x: -sw*np.tanh(A*x/sw)
    f = lambda x: sum(vi - x for vi in v) + (amp(x) - x)/rho
    x = brentq(f, -50, 50)
    return amp(x)
def model(p):
    z, e, r, A, sw, rho, a, b = p
    return np.array([a*mix(ins, z, e, r, A, abs(sw), abs(rho)) + b for ins, _, _ in pts])
best = None
rng = np.random.default_rng(0)
for t in range(200):
    p0 = [rng.normal(0, 2), rng.normal(0, 2), rng.normal(0, 2), 10**rng.uniform(-0.5, 2), rng.uniform(0.5, 6), 10**rng.uniform(-1, 1), rng.normal(0, 10), rng.normal(0, 10)]
    try:
        r = least_squares(lambda p: model(p) - y, p0)
    except Exception:
        continue
    if best is None or r.cost < best.cost:
        best = r
p = best.x
print('params z e r A sw rho a b:', np.round(p, 3), ' rms', np.sqrt(np.mean(best.fun**2)))
for (ins, yo, _), ym in zip(pts, model(p)):
    print(f"{''.join(ins):5s} {yo:7.1f} {ym:7.1f}")
