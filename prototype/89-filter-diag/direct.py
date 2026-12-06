import numpy as np
d=np.fromfile('direct.f32',dtype=np.float32).reshape(-1,2).astype(float)
o,s=d[20000:,0],d[20000:,1]
o-=o.mean(); s-=s.mean()
N=2048; w=np.hanning(N)
Pxx=Pyy=Pxy=0
for i in range(0,len(o)-N,1024):
    X=np.fft.rfft(w*o[i:i+N]);Y=np.fft.rfft(w*s[i:i+N])
    Pxx=Pxx+abs(X)**2;Pyy=Pyy+abs(Y)**2;Pxy=Pxy+X*np.conj(Y)
f=np.arange(N//2+1)*985248/N
r=10*np.log10(Pyy/Pxx); coh=abs(Pxy)**2/(Pxx*Pyy)
off=np.mean(r[1:43])
for k in range(1,43,2): print(f"{f[k]:7.0f} {r[k]-off:+.2f} coh {coh[k]:.3f}")
print("rms",np.sqrt(np.mean((r[1:43]-off)**2)))
