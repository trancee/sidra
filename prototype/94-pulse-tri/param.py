# PROTOTYPE: compact families, linear given falloffs; grid falloffs, LP for the rest.
# pull of a zero d above = sa*fa^(d-1), d below = sb*fb^(d-1); threshold t_i = t0 + t1*(i-4) [+ tm if i==11]
# [msb: the MSB zero's own pull scaled by m -> extra linear term].
import numpy as np, itertools
from scipy.optimize import linprog
d={}
for l in open('prototype/94-pulse-tri/pulse_tri.txt'):
    a,o,n=map(int,l.split()); d[a]=(o<<4,n)
R=[(a,i,1 if o>>i&1 else -1,n) for a,(o,n) in d.items() for i in range(4,12) if a>>i&1]
total=sum(n for a,i,y,n in R)
def run(fa,fb,slope,msb,msbzero):
    A=[]
    for a,i,y,n in R:
        pa=sum(fa**(j-i-1) for j in range(i+1,12) if not a>>j&1 and not (msbzero and j==11))
        pz=1.0 if (msbzero and i<11 and not a>>11&1) else 0.0
        pb=sum(fb**(i-j-1) for j in range(0,i) if not a>>j&1)
        f=[-pa,-pb,1.0]+([i-4] if slope else [])+([1.0 if i==11 else 0.0] if msb else [])+([-pz] if msbzero else [])
        A.append([-y*v for v in f])
    A=np.array(A); m=len(R); nv=A.shape[1]
    res=linprog(np.concatenate([np.zeros(nv),np.ones(m)]),A_ub=np.hstack([A,-np.eye(m)]),b_ub=-np.ones(m),
                bounds=[(-1e4,1e4)]*nv+[(0,None)]*m,method='highs')
    s=res.x[nv:]
    wrong=sum(n for (a,i,y,n),si in zip(R,s) if si>=1-1e-6)
    return wrong,res.x[:nv]
grid=np.round(np.arange(0.70,1.001,0.02),3)
for slope,msb,msbzero in itertools.product((False,True),repeat=3):
    best=min((run(fa,fb,slope,msb,msbzero)[0],fa,fb) for fa in grid for fb in grid)
    w,x=run(best[1],best[2],slope,msb,msbzero)
    print(f"slope={slope} msb_threshold={msb} msb_zero_weight={msbzero}: best wrong {best[0]} samples / {total} at fa={best[1]} fb={best[2]} params {np.round(x,2)}")
