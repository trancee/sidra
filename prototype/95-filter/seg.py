# PROTOTYPE (issue 95): per-segment residual rows for one mode/FC.
import numpy as np, sys, os
exec(open('prototype/95-filter/brk.py').read().split("tags=np.array")[0].replace("sys.argv[1:]","['0_3','1_3']"))
MODE=int(os.environ.get('MODE','16')); FC=int(os.environ.get('FC','0'))
f=np.arange(1,NB+1)*985248/2048
print("kHz           ", " ".join(f"{x/1000:5.1f}" for x in f[::3]))
for r in rows:
    if r[3]==MODE and r[1]==FC:
        D=np.array(r[7]); print(f"{r[0]} res{r[2]:2d} L{D.mean():+5.1f}", " ".join(f"{x:+5.1f}" for x in D[::3]))
