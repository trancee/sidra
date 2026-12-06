# PROTOTYPE (issue 88): fit pulse+tri on squared error (what the SNR loss sees).
import numpy as np
from scipy.optimize import differential_evolution
exec(open('prototype/88-combined/asym2.py').read().split('def err')[0])
def model6(a,p):
    pu,pd,r,th,t1,g=p; A=((a[:,None]>>bits)&1).astype(float)
    with np.errstate(divide='ignore'):
        W=np.where(d>0,np.abs(d)**-pu,np.where(d<0,r*np.abs(d)**-pd,0))*(g**bits)[:,None]
    T=th+t1*bits; pull=(1-A)@W.T
    return (((A>0)&(pull<T)).astype(np.int64)<<bits).sum(1)&0xFF0
def snr(m,r,c):
    e=((m-r).astype(float))**2; s=(r-np.average(r,weights=c))**2
    return 10*np.log10((c*s).sum()/max((c*e).sum(),1e-9))
a,r,c=load('pulse_tri')
import warnings; warnings.filterwarnings('ignore')
for name,fn,b in [('asym_pow',lambda p:model(a,p,'asym_pow'),[(0,3),(0,3),(0,3),(0,5),(-0.5,0.5)]),
                  ('asym_th',lambda p:model(a,p,'asym_th'),[(0,1),(0,1),(0,3),(0,5),(-0.5,0.5)]),
                  ('pow6',lambda p:model6(a,p),[(0,3),(0,3),(0,3),(0,8),(-0.5,0.5),(0.8,1.25)])]:
    res=differential_evolution(lambda p:-snr(fn(p),r,c),b,seed=4,maxiter=500,popsize=60,tol=0,polish=False)
    m=fn(res.x); print(name,'snr',round(-res.fun,2),'errs',int((c*(m!=r)).sum()),np.round(res.x,4),flush=True)
