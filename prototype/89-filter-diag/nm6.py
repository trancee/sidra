import subprocess,math,sys,numpy as np
from scipy.optimize import minimize
# params: vt, ln kp, n, res_fb, fc_volts, voice_scale ; amp fixed at dac_dc fit
p=subprocess.Popen(['../../target/release/examples/filtgrid'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
G,S=float(sys.argv[1]),float(sys.argv[2])
def f(x):
    vt,lkp,n,rfb,fv,vs,rr=x
    if n<=0.1 or rfb<=1 or fv<1 or vs<0.1 or rr<1.2: return 99
    p.stdin.write(f'{vt} {math.exp(lkp)} {n} {fv} {rfb} inf 0 {G} {S} {vs} {rr} 0\n'); p.stdin.flush()
    l=float(p.stdout.readline().split()[0]); print(l,np.array2string(np.array(x),precision=4),flush=True); return l
r=minimize(f,[float(v) for v in sys.argv[3].split(',')],method='Nelder-Mead',options=dict(maxfev=int(sys.argv[4]),initial_simplex=None,xatol=1e-3,fatol=1e-3))
print('BEST',r.fun,r.x)
