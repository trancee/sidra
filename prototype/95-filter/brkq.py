# PROTOTYPE (issue 95): brk.py with Q=1 quantising sidra to the oracle's LSB scale.
# PROTOTYPE (issue 92): breaks the filter-stage log_psd_db down by mode/RES/FC/bin.
import numpy as np, sys, glob
S=2048; H=1024; NB=42; FLOOR=1e-10
w=0.5-0.5*np.cos(2*np.pi*np.arange(S)/S)
def psd(x):
    acc=np.zeros(NB); n=0
    for s in range(0,len(x)-S+1,H):
        seg=x[s:s+S]; X=np.fft.fft((seg-seg.mean())*w)[1:NB+1]; acc+=abs(X)**2; n+=1
    return acc/max(n,1)
rows=[]
for tag in sys.argv[1:]:
    d=np.fromfile(f'.cache/diag95/{tag}.f64').reshape(-1,2); o,m=d[:,0],d[:,1]
    import os
    if os.environ.get('Q'):
        mm=m-m.mean(); g=((o-o.mean())*mm).sum()/(mm*mm).sum(); m=np.round(mm*g)
    segs=[l.split() for l in open(f'.cache/diag95/{tag}.segs')]
    P=[];Q=[];meta=[]
    for st,ln,regs in segs:
        st,ln=int(st),int(ln); r=[int(x,16) for x in regs.split(',')]
        P.append(psd(o[st+1024:st+ln])); Q.append(psd(m[st+1024:st+ln]))
        meta.append(((r[0x16]<<3)|(r[0x15]&7), r[0x17]>>4, r[0x18]&0x70, r[0x17]&7, r[4]&0xf0, r[0x18]&15))
    P=np.array(P);Q=np.array(Q)
    D=10*np.log10(P+FLOOR*P.max())-10*np.log10(Q+FLOOR*Q.max()); D-=D.mean()
    for k in range(len(D)): rows.append((tag,)+meta[k]+(D[k],))
tags=np.array([r[0] for r in rows]); fc=np.array([r[1] for r in rows]); res=np.array([r[2] for r in rows])
mode=np.array([r[3] for r in rows]); filt=np.array([r[4] for r in rows]); wave=np.array([r[5] for r in rows]); vol=np.array([r[6] for r in rows])
D=np.array([r[7] for r in rows]); L=D.mean(1); R=D-L[:,None]; tot=np.sqrt((D**2).mean(1))
print("loss",tot.mean(),"n",len(D),"level-only",abs(L).mean(),"shape-only",np.sqrt((R**2).mean(1)).mean())
print("modes",sorted(set(mode)),"filt",sorted(set(filt)),"wave",sorted(set(wave)),"vol",sorted(set(vol)))
print("res",sorted(set(res))); print("fc",sorted(set(fc)))
f=np.arange(1,NB+1)*985248/2048
def tab(name,key,vals):
    for v in vals:
        k=key==v
        if k.sum()==0: continue
        print(f"  {name}={v:#x} n={k.sum():3d} loss {tot[k].mean():.3f} level {L[k].mean():+.2f}/{abs(L[k]).mean():.2f} shape {np.sqrt((R[k]**2).mean(1)).mean():.3f}  share {tot[k].sum()/tot.sum()*100:.1f}%")
for mv in sorted(set(mode)):
    km=mode==mv
    print(f"MODE {mv:#x} n={km.sum()} loss {tot[km].mean():.3f} share {tot[km].sum()/tot.sum()*100:.1f}%")
    print(" by RES"); 
    for v in sorted(set(res)):
        k=km&(res==v); print(f"  res {v:2d} loss {tot[k].mean():.3f} level {L[k].mean():+.2f} shape {np.sqrt((R[k]**2).mean(1)).mean():.3f}")
    print(" by FC")
    for v in sorted(set(fc)):
        k=km&(fc==v); print(f"  fc {v:4d} loss {tot[k].mean():.3f} level {L[k].mean():+.2f} shape {np.sqrt((R[k]**2).mean(1)).mean():.3f}")
    print(" residual per bin (oracle-model dB), every 3rd bin; f kHz:"," ".join(f"{x/1000:5.1f}" for x in f[::3]))
    for v in sorted(set(fc)):
        k=km&(fc==v); print(f"  fc {v:4d}"," ".join(f"{x:+5.1f}" for x in R[k].mean(0)[::3]))
    for v in sorted(set(res)):
        k=km&(res==v); print(f"  res{v:3d}"," ".join(f"{x:+5.1f}" for x in R[k].mean(0)[::3]))
