import subprocess, re, sys
from scipy.optimize import minimize
p=subprocess.Popen(["target/release/examples/dacgrid"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
def ev(z,r,dc,g=20,sw=4.5):
    p.stdin.write(f"{z} {r} {int(round(dc))%4096} {g} {sw}\n"); p.stdin.flush()
    l=p.stdout.readline(); return [float(v) for v in re.findall(r"(-?[\d.]+) dB",l)],l
cost=lambda x: 1e9 if x[1]<=0 else -sum(ev(*x)[0])/2
for x0 in [[7,2.5,1500],[6.8,1.6,896]]:
    r=minimize(cost,x0,method="Nelder-Mead",options=dict(maxiter=150))
    print(r.x,-r.fun,ev(*r.x)[1].strip()); sys.stdout.flush()
