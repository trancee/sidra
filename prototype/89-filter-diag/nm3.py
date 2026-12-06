import subprocess, numpy as np, scipy.optimize as so, sys, math
p=subprocess.Popen(['../../target/release/examples/filtgrid'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
variant=sys.argv[1]; best=[1e9,None]
# x: vt, log kp, n, res_fb, log res_fixed, fc_volts, log gain, swing
def f(x):
    vt,lkp,n,rfb,lfx,fv,lg,sw,vs=x
    if n<=0.1 or rfb<=1 or sw<=0.3 or sw>6 or fv<1 or vs<0.1: return 99
    rfx=math.exp(lfx) if 'fx' in variant else float('inf')
    b=1 if variant.startswith('bin') else 0
    p.stdin.write(f'{vt} {math.exp(lkp)} {n} {fv} {rfb} {rfx} {b} {math.exp(lg)} {sw} {vs}\n'); p.stdin.flush()
    l=float(p.stdout.readline().split()[0])
    if l<best[0]: best[0]=l; best[1]=x.copy(); print(f'{l:.4f}',np.round(x,4),flush=True)
    return l
x0=np.array([float(v) for v in sys.argv[3].split(',')]) if len(sys.argv)>3 else np.array([0.333,math.log(2.74e-5),1.0,38.667,math.log(400),12,math.log(9.49),3.0,1.0])
for rnd in range(3):
    r=so.minimize(f,best[1] if best[1] is not None else x0,method='Nelder-Mead',options={'maxfev':int(sys.argv[2]),'adaptive':True})
print('BEST',best)
