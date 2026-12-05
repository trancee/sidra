import subprocess, re, sys
from scipy.optimize import minimize
p=subprocess.Popen(["target/release/examples/dacgrid"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
def ev(z,r,g,sw,dc=0x380):
    p.stdin.write(f"{z} {r} {dc} {g} {sw}\n"); p.stdin.flush()
    l=p.stdout.readline(); return [float(v) for v in re.findall(r"(-?[\d.]+) dB",l)],l
cost=lambda x: 1e9 if min(x[1:])<=0 else -sum(ev(*x)[0])/2
r=minimize(cost,[6.8,1.6,8.3,5],method="Nelder-Mead",options=dict(maxiter=200))
print(r.x,-r.fun,ev(*r.x)[1].strip())
