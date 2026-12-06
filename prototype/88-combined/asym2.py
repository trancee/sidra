# PROTOTYPE (issue 88): asymmetric pull-down variants for pulse+tri.
import numpy as np
from scipy.optimize import differential_evolution
def load(n):
    t=np.loadtxt(f'.cache/diag88/{n}.txt',dtype=np.int64); return t[:,0],t[:,1]<<4,t[:,2]
bits=np.arange(12); d=bits[None,:]-bits[:,None]
def model(a,p,fam):
    A=((a[:,None]>>bits)&1).astype(float)
    if fam=='asym_th':   fu,fd,r,th,t1=p; W=np.where(d>0,fu**(d-1),np.where(d<0,r*fd**(-d-1),0)); T=th+t1*bits
    if fam=='asym_pow':  pu,pd,r,th,t1=p; W=np.where(d>0,np.abs(d)**-pu,np.where(d<0,r*np.abs(d)**-pd,0)+0); T=th+t1*bits
    if fam=='asym_frac': fu,fd,r,th=p; W=np.where(d>0,fu**(d-1),np.where(d<0,r*fd**(-d-1),0)); W=W/W.sum(1,keepdims=True); T=th+0*bits
    pull=(1-A)@W.T
    return (((A>0)&(pull<T)).astype(np.int64)<<bits).sum(1)&0xFF0
def err(p,a,r,c,f): return (c*(model(a,p,f)!=r)).sum()
B={'asym_th':[(0,1),(0,1),(0,3),(0,5),(-0.5,0.5)],'asym_pow':[(0,3),(0,3),(0,3),(0,5),(-0.5,0.5)],'asym_frac':[(0,1),(0,1),(0,3),(0,1)]}
for n in ['pulse_tri','saw_tri']:
    a,r,c=load(n)
    for f,b in B.items():
        res=differential_evolution(err,b,args=(a,r,c,f),seed=3,maxiter=400,popsize=50,tol=0,polish=False)
        print(n,f,int(res.fun),np.round(res.x,4),flush=True)
