import numpy as np, sys
for g in ["dc","dac"]:
    d=np.fromfile(f".cache/diag87/{g}.f64").reshape(-1,2); o,s=d[:,0],d[:,1]
    segs=[l.split()[:2] for l in open(f".cache/diag87/{g}.segs")]
    print("==",g, "len",len(o))
    for a,n in segs:
        a,n=int(a),int(n); oo,ss=o[a:a+n],s[a:a+n]
        q=lambda x: " ".join(f"{v:9.4g}" for v in [x[0],x[n//4],x[n//2],x[3*n//4],x[-1]])
        print(f"{a:8d} {n:7d} oracle {q(oo)} | sidra {q(ss)}")
