import subprocess, re, sys
from scipy.optimize import minimize
p=subprocess.Popen(["target/release/examples/dacgrid"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
def ev(x):
    z,r,dc,g,sw=x
    if r<=0 or g<=0.1 or sw<=0.1: return 1e9,None
    p.stdin.write(f"{z} {r} {int(round(dc))%4096} {g} {sw}\n"); p.stdin.flush()
    l=p.stdout.readline(); d=[float(v) for v in re.findall(r"(-?[\d.]+) dB",l)]
    return d,l
def cost(x):
    d,_=ev(x); 
    return 1e9 if d==1e9 else -sum(d)/2
best=None
for x0 in [[6.77,1.57,1553,8.4,7.2],[7,2.5,896,20,4.5]]:
    r=minimize(cost,x0,method="Nelder-Mead",options=dict(maxiter=250,xatol=1e-3,fatol=1e-3,initial_simplex=None))
    print(r.x, -r.fun, ev(r.x)[1].strip()); sys.stdout.flush()
