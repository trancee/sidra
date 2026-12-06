import numpy as np
o=np.fromfile('filter.f32',dtype=np.float32).reshape(-1,3)[:,0].astype(float)
m=np.fromfile('best.f32',dtype=np.float32).astype(float)
segs=[l.split(' ',2) for l in open('filter.segs')]
S=2048;H=1024;w=np.hanning(S+1)[:-1]
def spec(x,y):
    a=b=0;c=0
    for s in range(0,len(x)-S+1,H):
        X=np.fft.fft((x[s:s+S]-x[s:s+S].mean())*w)[1:43];Y=np.fft.fft((y[s:s+S]-y[s:s+S].mean())*w)[1:43]
        a=a+abs(X)**2;b=b+abs(Y)**2;c=c+X*np.conj(Y)
    return a,b,abs(c)**2/(a*b)
meta=[];D=[];C=[]
for st,ln,regs in segs[1:]:
    st,ln=int(st),int(ln); r=[int(x,16) for x in regs.strip('[]\n').split(',')]
    fc=(r[0x16]<<3)|(r[0x15]&7); res=r[0x17]>>4; mode=r[0x18]&0x70
    a,b,c=spec(o[st+1024:st+ln],m[st+1024:st+ln])
    D.append(10*np.log10(a/b));C.append(c);meta.append((mode,res,fc))
D=np.array(D);D-=D.mean();C=np.array(C);meta=np.array(meta)
f=np.arange(1,43)*985248/2048
print("rms",np.sqrt((D**2).mean(1)).mean())
for mode in (0x10,0x20,0x40):
    k=meta[:,0]==mode
    print(f"mode {mode:02x} bias:"," ".join(f"{x:+.1f}" for x in D[k].mean(0)))
    print(f"        coh :"," ".join(f"{x:.2f}" for x in C[k].mean(0)))
print("bins 30-33 (14.4-16 kHz) bias by FC per mode:")
fcs=sorted(set(meta[:,2]))
for mode in (0x10,0x20,0x40):
    k=meta[:,0]==mode
    print(f"{mode:02x}"," ".join(f"{D[k&(meta[:,2]==q)][:,29:33].mean():+.1f}" for q in fcs))
L=D.mean(1); R=D-L[:,None]
print("level rms",np.sqrt((L**2).mean()),"shape rms mean",np.sqrt((R**2).mean(1)).mean())
print("loss without level errs", np.sqrt((R**2).mean(1)).mean())
res_=sorted(set(meta[:,1]))
for mode in (0x10,0x20,0x40):
    k=meta[:,0]==mode
    print(f"{mode:02x} level by FC :"," ".join(f"{L[k&(meta[:,2]==q)].mean():+.1f}" for q in fcs))
    print(f"{mode:02x} level by RES:"," ".join(f"{L[k&(meta[:,1]==q)].mean():+.1f}" for q in res_))
    print(f"{mode:02x} shape by FC :"," ".join(f"{np.sqrt((R[k&(meta[:,2]==q)]**2).mean(1)).mean():.2f}" for q in fcs))
    print(f"{mode:02x} shape by RES:"," ".join(f"{np.sqrt((R[k&(meta[:,1]==q)]**2).mean(1)).mean():.2f}" for q in res_))
print("LP residual per bin (every 2nd), oracle-model dB")
for q in fcs[:5]:
    k=(meta[:,0]==0x10)&(meta[:,2]==q)
    print(f"fc{q:5d}"," ".join(f"{x:+.1f}" for x in D[k].mean(0)[::2]))
# absolute oracle PSD (dB rel. passband) for LP fc0
