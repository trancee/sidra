import numpy as np
for g in ["dc","dac"]:
    d=np.fromfile(f".cache/diag87/{g}.f64").reshape(-1,2); o,s=d[:,0],d[:,1]
    a0=985248; o,s=o[a0:],s[a0:]
    gain=(o@s)/(s@s); r=o-gain*s
    print(g,"global gain",gain,"snr",10*np.log10((o@o)/(r@r)))
    segs=[tuple(map(int,l.split()[:2])) for l in open(f".cache/diag87/{g}.segs")][1:]
    for a,n in segs:
        a-=a0; oo,ss=o[a:a+n],s[a:a+n]; gg=(oo@ss)/(ss@ss); rr=oo-gg*ss
        print(f"  seg {a:7d} n {n:6d} gain {gg:10.1f} snr {10*np.log10((oo@oo)/(rr@rr)):6.2f} globres {10*np.log10((oo@oo)/((oo-gain*ss)@(oo-gain*ss))):6.2f}")
# saw: chunked shape
d=np.fromfile(".cache/diag87/dac.f64").reshape(-1,2); o,s=d[:,0],d[:,1]
a,n=985248,266016; oo,ss=o[a:a+n],s[a:a+n]
gg=(oo@ss)/(ss@ss)
for k in range(0,n,n//24):
    print(f"{k:7d} oracle {oo[k]:8.0f} sidra*g {gg*ss[k]:8.0f}")
