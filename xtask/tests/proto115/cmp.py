# PROTOTYPE (issue 115): sidra chip vs reSIDfp chip on one write stream.
import sys, numpy as np
from scipy import signal
sys.path.insert(0, "scripts/t2-calibrate")
import metrics as m
p = sys.argv[1]
s = np.fromfile(p + ".sidra.f32", dtype="<f4").astype(np.float64)
o = np.frombuffer(open(p + ".oracle.bin", "rb").read(), dtype="<i2")[0::2].astype(np.float64)
def to48(x):
    x = signal.resample_poly(x, 1, 96 * 3)          # 985248 -> 3421 Hz? no
    return x
# 985248 = 96 * 10263; 48000 = 500 * 96. Resample in two steps via up=500 down=10263.
def r48(x): return signal.resample_poly(x, 500, 10263)
S, O = r48(s), r48(o)
np.save(p + ".s48.npy", S); np.save(p + ".o48.npy", O)
g = m.ls_gain(O, S)
print(p, "gain", g, "snr", round(m.snr_db(O, g * S), 2), "lsd", round(m.lsd_db(O, g * S), 3))
