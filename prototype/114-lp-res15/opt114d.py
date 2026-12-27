# PROTOTYPE (issue 114) H2: integrator amp (INT_CENTRE, INT_GAIN, INT_SWING factors) + FC_VOLTS, KP, VT, at sustain 4 and F.
import subprocess, os, re, math, numpy as np
from scipy.optimize import minimize
B='target/release/build/xtask/3454497bdf2e67a1/out/proto114-3454497bdf2e67a1'
base=dict(INT_CENTRE=1.0,INT_GAIN=1.0,INT_SWING=1.0,FC_VOLTS=6.410370025013526,KP=7.923791130911488e-5,VT=0.5260871958733662)
keys=list(base); best=[1e9,None]; n=[0]
ORACLE_RISE=math.log2(2530/990)
def ev(vals,sus,noise=False):
    e=dict(os.environ); e.update({k:repr(float(v)) for k,v in vals.items()}); e['SUSTAIN']=str(sus)
    if noise: e['NOISE']='1'
    out=subprocess.run([B,'--ignored','--nocapture'],env=e,capture_output=True,text=True).stdout
    m=re.search(r'oct\| ([\d.]+)\s+mean\|dgain\| ([\d.]+)\s+mean rms_db ([\d.]+)\s+res0 rms_db ([\d.]+)',out)
    pk=re.search(r'^ 15  384 \|\s+\S+\s+\S+ \|\s+(\S+)',out,re.M)
    return out,([float(g) for g in m.groups()] if m else [9,99,99,99]),(float(pk.group(1)) if pk else 1.0)
def vals(x):
    v={k:base[k]*float(np.exp(s)) for k,s in zip(keys,x)}; return v
def f(x):
    v=vals(x); r4=ev(v,4); rF=ev(v,15); n[0]+=1
    rise=math.log2(rF[2]/r4[2]); o=sum(a[1][2]+a[1][3]+2*a[1][0] for a in (r4,rF))+2*abs(rise-ORACLE_RISE)
    if o<best[0]: best[:]=[o,x.copy()]; print(n[0],'%.3f'%o,r4[1],rF[1],'rise %.2f'%rise,{k:'%.4g'%vv for k,vv in v.items()},flush=True)
    return o
S=np.vstack([np.zeros(6)]+[s*np.eye(6)[i] for i,s in enumerate([0.02,0.3,0.3,0.05,0.1,0.1])])
minimize(f,np.zeros(6),method='Nelder-Mead',options=dict(maxfev=200,initial_simplex=S))
v=vals(best[1]); print('BEST',v)
for s in (4,8,15):
    out,_,_=ev(v,s,noise=(s==15)); print('SUSTAIN',s,[l for l in out.splitlines() if 'SUMMARY' in l or l.startswith(' 15  384') or l.startswith(' 15  640')],flush=True)
