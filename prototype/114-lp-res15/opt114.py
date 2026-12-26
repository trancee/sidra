import subprocess, os, re, numpy as np, sys
from scipy.optimize import minimize
B='target/release/build/xtask/3454497bdf2e67a1/out/proto114-3454497bdf2e67a1'
base=dict(FC_VOLTS=6.410370025013526,VT=0.5260871958733662,KP=7.923791130911488e-5,N=0.7040638403426271,THETA=0.07855785371354256,AMP_GAIN=5.188287520736795,VOICE_R=339.84154903935047,BP_LEAK=1022.7683060799974,LP_LEAK=775.2371219694552,TAU=1.5e-6,RES_SLOPE=0.8)
keys=list(base); best=[1e9,None,None]; n=[0]
def ev(x,noise=False):
    e=dict(os.environ); e.update({k:repr(base[k]*float(np.exp(v))) for k,v in zip(keys,x)})
    if noise: e['NOISE']='1'
    out=subprocess.run([B,'--ignored','--nocapture'],env=e,capture_output=True,text=True).stdout
    m=re.search(r'oct\| ([\d.]+)\s+mean\|dgain\| ([\d.]+)\s+mean rms_db ([\d.]+)\s+res0 rms_db ([\d.]+)',out)
    return out,[float(g) for g in m.groups()] if m else None
def f(x):
    _,r=ev(x); n[0]+=1
    if r is None: return 1e6
    o=r[2]+r[3]+2*r[0]
    if o<best[0]:
        best[:]=[o,x.copy(),r]; print(n[0],'%.3f'%o,r,{k:'%.3g'%np.exp(v) for k,v in zip(keys,x)},flush=True)
    return o
S=np.vstack([np.zeros(len(keys))]+[0.3*np.eye(len(keys))[i] for i in range(len(keys))]); res=minimize(f,np.zeros(len(keys)),method='Nelder-Mead',options=dict(maxfev=450,initial_simplex=S,xatol=1e-3,fatol=1e-3,adaptive=True))
print('DONE',res.fun)
out,r=ev(best[1],noise=True); print([l for l in out.splitlines() if 'SUMMARY' in l or 'override' in l])
print('mult',{k:float(np.exp(v)) for k,v in zip(keys,best[1])})
