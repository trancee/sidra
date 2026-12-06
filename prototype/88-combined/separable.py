# PROTOTYPE (issue 88): is each OSC3 bit a linear-threshold function of the zero pattern?
import numpy as np, sys
from scipy.optimize import linprog
for n in ['saw_tri','pulse_tri']:
    t=np.loadtxt(f'.cache/diag88/{n}.txt',dtype=np.int64); a,r=t[:,0],t[:,1]<<4
    Z=1-((a[:,None]>>np.arange(12))&1)
    for i in range(4,12):
        rows=(a>>i)&1==1; y=((r[rows]>>i)&1)*2-1; X=Z[rows]
        # find w>=0? allow any sign: y*(th - w.z) >= 1
        A=-(y[:,None]*np.hstack([-X,np.ones((len(y),1))])); b=-np.ones(len(y))
        res=linprog(np.zeros(13),A_ub=A,b_ub=b,bounds=[(None,None)]*13,method='highs')
        w=res.x
        print(n,'bit',i,'separable' if res.status==0 else 'NOT', '' if res.status else np.round(w/abs(w[-1]),2))
