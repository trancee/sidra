# PROTOTYPE (issue 113 B): scores WAVs against a reference with metrics.py's warp/gain/snr/lsd.
import sys, os
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../scripts/t2-calibrate"))
import metrics as M
ref = M.load(sys.argv[1])
for p in sys.argv[2:]:
    t = M.load(p)
    w = M.fit_warp(ref, t)
    r, a = M.align(ref, t, w)
    g = M.ls_gain(r, a)
    print(f"{os.path.basename(p):40s} lag0={w[0]:8.1f} drift={w[1]*1e6:6.1f}ppm conf={w[2]} gain={g:.3f} snr={M.snr_db(r, g*a):6.2f} lsd={M.lsd_db(r, g*a):5.2f}")
