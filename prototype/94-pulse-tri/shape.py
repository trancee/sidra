# PROTOTYPE: minimum-L1 exact separator, zeros pull with shared weight by signed distance,
# per-bit threshold. Shows the shape the data demands.
import numpy as np
from scipy.optimize import linprog
d={}
for l in open('prototype/94-pulse-tri/pulse_tri.txt'):
    a,o,n=map(int,l.split()); d[a]=(o<<4,n)
R=[(a,i,1 if o>>i&1 else -1) for a,(o,n) in d.items() for i in range(4,12) if a>>i&1]
D=[x for x in range(-11,12) if x]
A=[]
for a,i,y in R:
    f=np.zeros(len(D)+8)
    for k,x in enumerate(D):
        j=i+x
        if 0<=j<12 and not a>>j&1: f[k]=-1
    f[len(D)+i-4]=1          # threshold term: survive iff t_i - pull > 0
    A.append(-y*f)
A=np.array(A); nv=A.shape[1]
# variables w = p - q (free sign) via bounds; minimise sum |w| -> split
A2=np.hstack([A,-A]); c=np.ones(2*nv)
res=linprog(c,A_ub=A2,b_ub=-np.ones(len(R)),bounds=[(0,None)]*(2*nv),method='highs')
w=res.x[:nv]-res.x[nv:]
print(res.status, res.message)
s=w[len(D)+7]  # scale to MSB threshold
for k,x in enumerate(D): print(f"d={x:+3d} pull {w[k]:9.3f}")
print("thresholds bits 4..11:",[round(v,3) for v in w[len(D):]])
