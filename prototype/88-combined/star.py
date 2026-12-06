# PROTOTYPE (issue 88): pulse = one node fanned out to all bit selectors. Bit line i: driver
# conductance (gz if its tri bit is 0 -> 0 V, go=1 if 1 -> 1 V) scaled k^i, link gp to the
# common pulse node P; P is pulled to 1 V by the pulse driver gpu. Output bit = V_i > th.
import numpy as np, warnings
from scipy.optimize import differential_evolution
warnings.filterwarnings('ignore')
bits=np.arange(12)
def load(n):
    t=np.loadtxt(f'.cache/diag88/{n}.txt',dtype=np.int64); return t[:,0],t[:,1]<<4,t[:,2]
def model(a,p):
    gz,gp,gpu,k,th,t1=p; A=((a[:,None]>>bits)&1).astype(float); s=k**bits
    gd=np.where(A>0,1.0,gz)*s
    # eliminate bit nodes: V_i=(gd_i*A_i+gp*P)/(gd_i+gp); KCL at P
    w=gp*gd/(gd+gp); P=((w*A).sum(1)+gpu)/(w.sum(1)+gpu)
    V=(gd*A+gp*P[:,None])/(gd+gp)
    return (((A>0)&(V>th+t1*bits)).astype(np.int64)<<bits).sum(1)&0xFF0
def snr(m,r,c):
    e=((m-r).astype(float))**2; s=(r-np.average(r,weights=c))**2
    return 10*np.log10((c*s).sum()/max((c*e).sum(),1e-9))
a,r,c=load('pulse_tri')
res=differential_evolution(lambda p:-snr(model(a,p),r,c),[(0.1,100),(0,20),(0,20),(0.7,1.4),(0,1),(-0.05,0.05)],seed=5,maxiter=500,popsize=60,tol=0,polish=False)
m=model(a,res.x); print('star snr',round(-res.fun,2),'errs',int((c*(m!=r)).sum()),np.round(res.x,4))
