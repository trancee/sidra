import subprocess,math,sys,numpy as np
from scipy.optimize import minimize
# vt, ln kp, n, res_fb, fc_volts, voice_scale, fc 2R/R ratio, ln filter-amp gain, filter-amp swing
p=subprocess.Popen(['../../target/release/examples/filtgrid'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
def f(x):
    vt,lkp,n,rfb,fv,vs,rr,lg,sw=x
    if n<=0.1 or rfb<=1 or fv<1 or vs<0.1 or rr<1.2 or sw<0.3 or sw>6: return 99
    p.stdin.write(f'{vt} {math.exp(lkp)} {n} {fv} {rfb} inf 0 {math.exp(lg)} {sw} {vs} {rr} 0\n'); p.stdin.flush()
    l=float(p.stdout.readline().split()[0]); print(l,np.array2string(np.array(x),precision=4),flush=True); return l
r=minimize(f,[float(v) for v in sys.argv[1].split(',')],method='Nelder-Mead',options=dict(maxfev=int(sys.argv[2]),xatol=1e-3,fatol=1e-3))
print('BEST',r.fun,r.x)
