# PROTOTYPE (issue 114): mean EKV small-signal VCR conductance dI/dvin over a sine swing of vin
# (amplitude A, vx held), relative between sustain 4 (A=0.23 V) and F (A=0.92 V), by rest overdrive
# u0 = vp - vx (V) and slope factor n; gate weight w = 0.53, Ut = 26 mV, theta 0.
import numpy as np
ut, w = 0.026, 0.53
def dF(u):  # d/du of ln^2(1+e^(u/2)), u in Ut units
    l = np.logaddexp(0, u/2); return l/(1+np.exp(-u/2))
def mean_g(u0, n, A):
    ph = np.linspace(0, 2*np.pi, 4000, endpoint=False); dv = A*np.sin(ph)
    a = (u0 + (w/n)*dv)/ut; b = (u0 + (w/n - 1)*dv)/ut
    return np.mean((w/n)*dF(a) - (w/n - 1)*dF(b))
print("n     u0(V) | g0      | gF/g4 ")
for n in (0.704, 1.0, 1.3, 1.6):
    for u0 in (-0.30, -0.20, -0.10, -0.05, 0.0, 0.065, 0.2):
        g0, g4, gF = (mean_g(u0, n, A) for A in (1e-4, 0.23, 0.92))
        print(f"{n:<5} {u0:+.3f} | {g0:.3e} | {gF/g4:7.2f}")
