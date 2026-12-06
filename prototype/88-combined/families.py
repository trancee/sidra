# PROTOTYPE (issue 88): fit pull-down families to the exact AND->OSC3 tables.
import numpy as np, sys
from scipy.optimize import differential_evolution
def load(n):
    t=np.loadtxt(f'.cache/diag88/{n}.txt',dtype=np.int64); return t[:,0],t[:,1]<<4,t[:,2]
bits=np.arange(12)
def model(a,p,fam):
    A=((a[:,None]>>bits)&1).astype(float)   # n x 12
    d=bits[None,:]-bits[:,None]            # j - i
    if fam=='sym':   s,f,th=p; W=np.where(d!=0,s*f**(abs(d)-1),0)
    if fam=='asym':  s,fu,fd,r,th=p; W=np.where(d>0,s*fu**(d-1),np.where(d<0,s*r*fd**(-d-1),0))
    if fam=='asym_pos':  # asymmetric + per-bit sensitivity growing with bit index
        s,fu,fd,r,g,th=p; W=np.where(d>0,s*fu**(d-1),np.where(d<0,s*r*fd**(-d-1),0))*(g**bits)[:,None]
    pull=(1-A)@W.T          # pull[n,i]=sum_j zero_j*W[i,j]
    keep=(A>0)&(pull<th)
    return (keep.astype(np.int64)<<bits).sum(1)&0xFF0
def err(p,a,r,c,fam): return (c*(model(a,p,fam)!=r)).sum()
fams={'sym':[(0,2),(0,1),(0,3)],'asym':[(0,2),(0,1),(0,1),(0,3),(0,3)],'asym_pos':[(0,2),(0,1),(0,1),(0,3),(0.5,2),(0,3)]}
for n in sys.argv[1:]:
    a,r,c=load(n)
    for fam,b in fams.items():
        res=differential_evolution(err,b,args=(a,r,c,fam),seed=1,maxiter=300,popsize=40,tol=0,polish=False)
        print(n,fam,int(res.fun),'/',c.sum(),np.round(res.x,4),flush=True)
if __name__=='__main__' and len(sys.argv)==1:
    pass
