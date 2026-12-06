import subprocess, sys, numpy as np, os
from scipy.optimize import minimize
seed=int(sys.argv[1]); rng=np.random.default_rng(seed)
env=dict(os.environ)
p=subprocess.Popen(['target/release/examples/fitdc90'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1,env=dict(env,SKIP0='1'))
lo=np.array([2,2,2,0,2,0.3,0.5,0.3,0.5,0.3,0.25,0.25]); hi=np.array([11,11,11,12,11,8,40,6,40,6,4,4])
best=[-1e9,None]
def ev(x):
    x=np.clip(x,lo,hi)
    p.stdin.write(' '.join(f'{v:.9g}' for v in x)+'\n'); p.stdin.flush()
    r=[float(v) for v in p.stdout.readline().split()]
    return r
def f(x):
    r=ev(x); s=r[2]+0.5*r[1]+r[3]
    if s>best[0]:
        best[0]=s; best[1]=(np.clip(x,lo,hi).tolist(),r)
        print('BEST',round(s,4),r,[round(v,4) for v in best[1][0]],flush=True)
    return -s
P=[[6.0650,8.6959,5.8048,4.9747,6.2813,1.5809,13.5726,4.348,9.4626,5.9989],
[6.0416,4.1394,7.3958,9.6176,7.914,1.7895,2.5058,4.9192,8.527,6.0],
[4.9645,4.6741,4.959,6.5283,5.496,2.0441,9.4656,6.0,9.3958,6.0],
[5.8129,7.2438,5.6207,5.8715,6.1957,2.1305,7.8253,6.0,9.8198,5.8265]]
x0=np.array(P[seed%4]+[1,1])
if seed>=4: x0=np.clip(x0*(1+0.15*rng.standard_normal(12)),lo,hi)
for k in range(3):
    r=minimize(f,x0 if k==0 else np.array(best[1][0]),method='Nelder-Mead',options=dict(maxfev=500,xatol=1e-4,fatol=1e-3,adaptive=True))
print('DONE',best,flush=True)
