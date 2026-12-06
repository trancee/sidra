import subprocess, numpy as np, scipy.optimize as so, sys, math
p=subprocess.Popen(['../../target/release/examples/filtgrid'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
def ev(vt,kp,n,fv,rfb,rfx,b):
    p.stdin.write(f'{vt} {kp} {n} {fv} {rfb} {rfx} {b}\n'); p.stdin.flush()
    return float(p.stdout.readline().split()[0])
variant=sys.argv[1]
best=[1e9,None]
def f(x):
    vt,lkp,n,rfb=x[0],x[1],x[2],x[3]
    rfx=math.exp(x[4]) if variant.endswith('fx') else float('inf')
    b=1 if variant.startswith('bin') else 0
    if n<=0.1 or rfb<=1: return 99
    l=ev(vt,math.exp(lkp),n,12,rfb,rfx,b)
    if l<best[0]: best[0]=l; best[1]=x.copy(); print(f'{l:.4f}',np.round(x,4),flush=True)
    return l
x0=[0.333,math.log(2.74e-5),1.0,38.667,math.log(40)]
so.minimize(f,x0,method='Nelder-Mead',options={'maxfev':int(sys.argv[2]),'initial_simplex':None,'xatol':1e-4,'fatol':1e-4})
print('BEST',best)
