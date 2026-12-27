# PROTOTYPE (issue 114): level-aware joint fit of GATE_W, VT, N, KP, THETA, FC_VOLTS, FC_2R
# against the level map (LM_QUICK); then the full map, the tone probe, filter loss and guard.
import subprocess, os, re, numpy as np
from scipy.optimize import minimize
B='target/release/build/xtask/3454497bdf2e67a1/out/proto114-3454497bdf2e67a1'
base=dict(GATE_W=0.53,VT=0.5260871958733662,N=0.7040638403426271,KP=7.923791130911488e-5,THETA=0.07855785371354256,FC_VOLTS=6.410370025013526,FC_2R=48.94692371697356)
keys=list(base); best=[1e9,None]; n=[0]
ROW=re.compile(r'^\s*(\w+)\s+(\d+)\s+(\d+)\s+(\d+) \|\s+(\S+)\s+(\S+)\s+(\S+) \|\s+(\S+)\s+(\S+)\s+(\S+) \|\s+(\S+)',re.M)
def run(vals,test,extra={}):
    e=dict(os.environ); e.update({k:repr(float(v)) for k,v in vals.items()}); e.update(extra)
    return subprocess.run([B,'--ignored','--nocapture',test],env=e,capture_output=True,text=True).stdout
def score(out):
    rows=ROW.findall(out)
    if not rows: return 99,99
    return np.mean([abs(float(r[10])) for r in rows]),np.mean([abs(float(r[8])-float(r[5])) for r in rows])
def vals(x):
    v={k:base[k]*float(np.exp(s)) for k,s in zip(keys,x)}; v['GATE_W']=base['GATE_W']+0.2*x[0]; return v
def f(x):
    v=vals(x); o,g=score(run(v,'proto114_level_map',{'LM_QUICK':'1'})); n[0]+=1; obj=o+0.05*g
    if obj<best[0]: best[:]=[obj,x.copy()]; print(n[0],'%.3f oct %.3f dgain %.2f'%(obj,o,g),{k:'%.4g'%vv for k,vv in v.items()},flush=True)
    return obj
print('baseline', score(run(base,'proto114_level_map',{'LM_QUICK':'1'})),flush=True)
S=np.vstack([np.zeros(7)]+[s*np.eye(7)[i] for i,s in enumerate([0.1,0.15,0.15,0.2,0.3,0.05,0.1])])
minimize(f,np.zeros(7),method='Nelder-Mead',options=dict(maxfev=300,initial_simplex=S))
v=vals(best[1]); print('BEST',v,flush=True)
open('prototype/114-lp-res15/levelmap-best.log','w').write(run(v,'proto114_level_map'))
print('FULL MAP', score(open('prototype/114-lp-res15/levelmap-best.log').read()))
for s in (4,15):
    out=run(v,'proto114_lp_res15',{'SUSTAIN':str(s),**({'NOISE':'1'} if s==15 else {})})
    print('SUSTAIN',s,[l for l in out.splitlines() if 'SUMMARY' in l or l.startswith(' 15  384')],flush=True)
