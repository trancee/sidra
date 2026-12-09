# PROTOTYPE: which parts of the exact rule (zeros pull by signed distance, per-bit threshold) can be
# made parametric and stay exact? Geometric sides are gridded; the rest is LP (hard margin feasibility).
import numpy as np, itertools
from scipy.optimize import linprog
d={}
for l in open('prototype/94-pulse-tri/pulse_tri.txt'):
    a,o,n=map(int,l.split()); d[a]=(o<<4,n)
R=[(a,i,1 if o>>i&1 else -1,n) for a,(o,n) in d.items() for i in range(4,12) if a>>i&1]
def feasible(above, below, thr, fa=None, fb=None):
    # above/below: 'free' or 'geo'; thr: 'free','lin','lin+msb','const'
    rows=[]
    for a,i,y,n in R:
        f=[]
        if above=='free': f+= [-(1.0 if (i+k<12 and not a>>(i+k)&1) else 0.0) for k in range(1,8)]
        else: f+=[-sum(fa**(j-i-1) for j in range(i+1,12) if not a>>j&1)]
        if below=='free': f+= [-(1.0 if (i-k>=0 and not a>>(i-k)&1) else 0.0) for k in range(1,12)]
        else: f+=[-sum(fb**(i-j-1) for j in range(i) if not a>>j&1)]
        if thr=='free': f+=[1.0 if i==b else 0.0 for b in range(4,12)]
        elif thr=='const': f+=[1.0]
        elif thr=='lin': f+=[1.0,i-4]
        else: f+=[1.0,i-4,1.0 if i==11 else 0.0]
        rows.append([-y*v for v in f])
    A=np.array(rows)
    r=linprog(np.zeros(A.shape[1]),A_ub=A,b_ub=-np.ones(len(R)),bounds=[(-1e5,1e5)]*A.shape[1],method='highs')
    return r.status==0
g=np.round(np.arange(0.5,1.2001,0.02),3)
for above,below,thr in itertools.product(('free','geo'),('free','geo'),('free','lin+msb','lin','const')):
    if above=='free' and below=='free':
        ok=feasible(above,below,thr); where=''
    else:
        hits=[(fa,fb) for fa in (g if above=='geo' else [None]) for fb in (g if below=='geo' else [None]) if feasible(above,below,thr,fa,fb)]
        ok=bool(hits); where=f" e.g. {hits[:3]} ({len(hits)} grid pts)" if hits else ''
    print(f"above={above:4} below={below:4} threshold={thr:7}: exact={ok}{where}",flush=True)
