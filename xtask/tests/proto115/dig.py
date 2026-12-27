# PROTOTYPE (issue 115): OSC3/ENV3 agreement, sidra vs reSIDfp.
import sys, numpy as np
p = sys.argv[1]
s = np.fromfile(p + ".regs3", dtype=np.uint8).reshape(-1, 2)
o = np.fromfile(p + ".oracle.bin", dtype=np.uint8).reshape(-1, 4)[:, 2:4]
for i, name in enumerate(("osc3", "env3")):
    bad = np.nonzero(s[:, i] != o[:, i])[0]
    first = bad[0] if len(bad) else -1
    print(f"{p} {name}: mismatch {len(bad)/len(s)*100:.3f}% first {first}", end="")
    if len(bad): print(f" sidra {s[first,i]} oracle {o[first,i]} ctx {list(s[first-3:first+3,i])} {list(o[first-3:first+3,i])}")
    else: print()
