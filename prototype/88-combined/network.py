# PROTOTYPE (issue 88): resistive bit-line network. Node i: conductance gz to 0 V when its AND
# bit is 0, go to 1 V when 1; adjacent nodes coupled by gl (optionally gl_up != gl_dn via a
# per-bit drive gradient k^i). Output bit = V_i > th.
import numpy as np
from scipy.optimize import differential_evolution
def load(n):
    t=np.loadtxt(f'.cache/diag88/{n}.txt',dtype=np.int64); return t[:,0],t[:,1]<<4,t[:,2]
bits=np.arange(12)
def volts(a,gz,go,gl,k):
    A=((a[:,None]>>bits)&1).astype(float); s=k**bits
    G=np.zeros((len(a),12,12)); diag=np.where(A>0,go,gz)*s
    idx=np.arange(11)
    G[:,idx,idx+1]-=gl; G[:,idx+1,idx]-=gl
    G[:,bits,bits]=diag+np.where(bits>0,gl,0)+np.where(bits<11,gl,0)
    return np.linalg.solve(G,(A*go*s)[...,None])[...,0],A
def model(a,p):
    gz,gl,k,th=p; V,A=volts(a,gz,1.0,gl,k)
    return (((A>0)&(V>th)).astype(np.int64)<<bits).sum(1)&0xFF0
def err(p,a,r,c): return (c*(model(a,p)!=r)).sum()
for n in ['saw_tri','pulse_tri']:
    a,r,c=load(n)
    res=differential_evolution(err,[(0.01,100),(0,50),(0.5,2),(0,1)],args=(a,r,c),seed=2,maxiter=200,popsize=40,tol=0,polish=False)
    print(n,'network',int(res.fun),'/',c.sum(),np.round(res.x,4),flush=True)
