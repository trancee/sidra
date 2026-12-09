# PROTOTYPE (issue 92): BP peak frequency per FC/RES, oracle vs sidra.
import numpy as np, sys
N=8192
w=np.hanning(N)
def peak(x):
    acc=0
    for s in range(0,len(x)-N+1,N//2):
        seg=x[s:s+N]; acc=acc+abs(np.fft.rfft((seg-seg.mean())*w))**2
    if np.isscalar(acc): return np.nan
    k=np.convolve(acc,np.ones(5)/5,'same'); lo=int(100*N/985248); hi=int(20000*N/985248)
    i=lo+np.argmax(k[lo:hi]); return i*985248/N
tag=sys.argv[1]; res_sel=[int(x) for x in sys.argv[2].split(',')]
d=np.fromfile(f'.cache/diag92s/{tag}.f64').reshape(-1,2)
res={}
for l in open(f'.cache/diag92s/{tag}.segs'):
    st,ln,regs=l.split(); st,ln=int(st),int(ln); r=[int(x,16) for x in regs.split(',')]
    fc=(r[0x16]<<3)|(r[0x15]&7); rs=r[0x17]>>4; mode=r[0x18]&0x70
    if mode!=0x20 or rs not in res_sel: continue
    po=peak(d[st+1024:st+ln,0]); pm=peak(d[st+1024:st+ln,1])
    res.setdefault((rs,fc),[]).append((po,pm))
print("seg len sample", ln)
for (rs,fc),v in sorted(res.items()):
    v=np.array(v).mean(0); print(f"res {rs:2d} fc {fc:4d} oracle {v[0]:7.0f} Hz sidra {v[1]:7.0f} Hz ratio {v[1]/v[0]:.3f}")
