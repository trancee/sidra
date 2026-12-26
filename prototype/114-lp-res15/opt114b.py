import subprocess, os, re, numpy as np
from scipy.optimize import minimize
B='target/release/build/xtask/3454497bdf2e67a1/out/proto114-3454497bdf2e67a1'
base=dict(GATE_W=0.53,FC_VOLTS=6.410370025013526,KP=7.923791130911488e-5,VT=0.5260871958733662)
keys=list(base); best=[1e9]; n=[0]
def ev(vals,sus,noise=False):
    e=dict(os.environ); e.update({k:repr(float(v)) for k,v in vals.items()}); e['SUSTAIN']=str(sus)
    if noise: e['NOISE']='1'
    out=subprocess.run([B,'--ignored','--nocapture'],env=e,capture_output=True,text=True).stdout
    m=re.search(r'oct\| ([\d.]+)\s+mean\|dgain\| ([\d.]+)\s+mean rms_db ([\d.]+)\s+res0 rms_db ([\d.]+)',out)
    return out,([float(g) for g in m.groups()] if m else [9,99,99,99])
def vals(x):
    v={k:base[k]*float(np.exp(s)) for k,s in zip(keys,x)}; v['GATE_W']=base['GATE_W']+x[0]*0.2; return v
def f(x):
    v=vals(x); r=[ev(v,s)[1] for s in (4,15)]; n[0]+=1
    o=sum(a[2]+a[3]+2*a[0] for a in r)
    if o<best[0]: best[:]=[o,x.copy()]; print(n[0],'%.3f'%o,r,{k:'%.4g'%vv for k,vv in v.items()},flush=True)
    return o
S=np.vstack([np.zeros(4)]+[0.05*np.eye(4)[i] for i in range(4)])
minimize(f,np.zeros(4),method='Nelder-Mead',options=dict(maxfev=160,initial_simplex=S))
v=vals(best[1]); print('BEST',v)
for s in (4,8,15):
    out,_=ev(v,s,noise=(s==15)); print('SUSTAIN',s,[l for l in out.splitlines() if 'SUMMARY' in l or l.startswith(' 15  384') or l.startswith(' 15  640')])
