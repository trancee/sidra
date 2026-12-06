# PROTOTYPE (issue 88): chain (neighbour coupling gl) + star (common pulse node gp, pulled up gpu)
# + per-bit drive gradient k^i. 13-node linear solve. Output bit = V_i > th + t1*i.
import numpy as np, warnings, sys
from scipy.optimize import differential_evolution
warnings.filterwarnings('ignore')
bits=np.arange(12)
def load(n):
    t=np.loadtxt(f'.cache/diag88/{n}.txt',dtype=np.int64); return t[:,0],t[:,1]<<4,t[:,2]
def model(a,p,star=True):
    gz,gl,gp,gpu,k,th,t1=p
    if not star: gp=gpu=0
    A=((a[:,None]>>bits)&1).astype(float); gd=np.where(A>0,1.0,gz)*k**bits
    n=len(a); G=np.zeros((n,13,13)); b=np.zeros((n,13))
    i=np.arange(11); G[:,i,i+1]-=gl; G[:,i+1,i]-=gl
    G[:,bits,bits]+=gd+gp+np.where(bits>0,gl,0)+np.where(bits<11,gl,0)
    G[:,bits,12]-=gp; G[:,12,bits]-=gp; G[:,12,12]=12*gp+gpu+1e-12
    b[:,:12]=gd*A; b[:,12]=gpu
    V=np.linalg.solve(G,b[...,None])[...,0][:,:12]
    return (((A>0)&(V>th+t1*bits)).astype(np.int64)<<bits).sum(1)&0xFF0
def snr(m,r,c):
    e=((m-r).astype(float))**2; s=(r-np.average(r,weights=c))**2
    return 10*np.log10((c*s).sum()/max((c*e).sum(),1e-9))
def loss(p,a,r,c): return -snr(model(a,p),r,c)
if __name__=='__main__':
  for n in sys.argv[1:]:
    a,r,c=load(n)
    res=differential_evolution(loss,[(0.01,100),(0,50),(0,20),(0,20),(0.7,1.4),(0,1),(-0.05,0.05)],seed=6,maxiter=300,popsize=40,tol=0,polish=False,workers=8,updating='deferred',args=(a,r,c))
    m=model(a,res.x); print(n,'chain+star snr',round(-res.fun,2),'errs',int((c*(m!=r)).sum()),np.round(res.x,4),flush=True)
