# PROTOTYPE: candidate side shapes as linear bases (given a gridded nonlinear knob), threshold linear.
import numpy as np, itertools
from scipy.optimize import linprog
d={}
for l in open('prototype/94-pulse-tri/pulse_tri.txt'):
    a,o,n=map(int,l.split()); d[a]=(o<<4,n)
R=[(a,i,1 if o>>i&1 else -1) for a,(o,n) in d.items() for i in range(4,12) if a>>i&1]
def bases(kind,k):
    # returns list of functions dist->value; weights linear on these
    if kind=='free7': return [lambda x,m=m: 1.0*(x==m) for m in range(1,8)]
    if kind=='free11': return [lambda x,m=m: 1.0*(x==m) for m in range(1,12)]
    if kind=='geo': return [lambda x: k**(x-1)]
    if kind=='geo+c': return [lambda x: k**(x-1), lambda x: 1.0]
    if kind=='pow': return [lambda x: x**-k]
    if kind=='pow+c': return [lambda x: x**-k, lambda x: 1.0]
    if kind=='lin': return [lambda x: 1.0, lambda x: x]
    if kind=='quad': return [lambda x: 1.0, lambda x: x, lambda x: x*x]
    if kind=='2geo': return [lambda x: k**(x-1), lambda x: (k*k)**(x-1)]
def feasible(ab,bb,thr):
    rows=[]
    for a,i,y in R:
        f=[-sum(b(j-i) for j in range(i+1,12) if not a>>j&1) for b in ab]
        f+=[-sum(b(i-j) for j in range(i) if not a>>j&1) for b in bb]
        f+=[1.0,i-4]+([1.0*(i==11)] if thr else [])
        rows.append([-y*v for v in f])
    A=np.array(rows)
    return linprog(np.zeros(A.shape[1]),A_ub=A,b_ub=-np.ones(len(R)),bounds=[(-1e5,1e5)]*A.shape[1],method='highs').status==0
knobs={'geo':np.arange(0.5,1.0,0.02),'geo+c':np.arange(0.3,1.0,0.02),'pow':np.arange(0.1,3,0.1),'pow+c':np.arange(0.1,3,0.1),'lin':[0],'quad':[0],'2geo':np.arange(0.5,1.0,0.02),'free7':[0],'free11':[0]}
for above in ('free7','geo','lin','geo+c'):
    for below in ('geo+c','pow','pow+c','lin','quad','2geo'):
        for thr in (False,True):
            hits=[(round(ka,2),round(kb,2)) for ka in knobs[above] for kb in knobs[below] if feasible(bases(above,ka),bases(below,kb),thr)]
            print(f"above={above:6} below={below:6} msb={thr}: exact={bool(hits)} {hits[:4]}",flush=True)
