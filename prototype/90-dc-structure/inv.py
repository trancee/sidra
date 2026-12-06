import numpy as np
d=np.fromfile('probe.f64').reshape(-1,2); o,s=d[:,0].copy(),d[:,1].copy()
fs=985248; fc=1.2372116458937017
a=1/(1+2*np.pi*fc/fs)
def inv(y):
    x=np.empty_like(y); x[0]=y[0]
    # x[n]=x[n-1]+y[n]/a-y[n-1]
    x[1:]=y[1:]/a-y[:-1]
    return np.cumsum(np.concatenate([[y[0]],x[1:]]))
O=inv(o); Sx=inv(s)
np.save('O.npy',O); np.save('S.npy',Sx)
segs=[l.split(' ',2) for l in open('probe.segs')]
S=[(int(a_),int(n),[int(x,16) for x in r.strip('[]\n').split(',')]) for a_,n,r in segs]
for i in [0,1,2]+list(range(56,63)):
    a_,n,r=S[i]
    print(i, f"filt {r[23]:x} vol {r[24]:02x}: O {O[a_+n-5000:a_+n].mean():9.0f} (drift {O[a_+n-1000:a_+n].mean()-O[a_+n//2:a_+n//2+1000].mean():7.0f})  S {Sx[a_+n-5000:a_+n].mean():9.4f}")
