import numpy as np,sys
d=np.fromfile(sys.argv[1]).reshape(-1,2)
fs=985248; fc=1.2372116458937017; a=1/(1+2*np.pi*fc/fs)
def inv(y):
    x=np.empty_like(y); x[0]=y[0]; x[1:]=y[1:]/a-y[:-1]; return np.cumsum(x)
O=inv(d[:,0]); Sx=inv(d[:,1])
segs=[l.split(' ',2) for l in open(sys.argv[1].replace('.f64','.segs'))]
S=[(int(a_),int(n),[int(x,16) for x in r.strip('[]\n').split(',')]) for a_,n,r in segs]
lv=lambda X,a_,n: X[a_+n-20000:a_+n].mean()
idx=list(range(63,len(S)))
o=np.array([lv(O,*S[i][:2]) for i in idx]); s=np.array([lv(Sx,*S[i][:2]) for i in idx])
A=np.vstack([s,np.ones_like(s)]).T; k,b=np.linalg.lstsq(A,o,rcond=None)[0]
print('affine gain',k,'resid rms',np.sqrt(np.mean((A@[k,b]-o)**2)))
names={(0,0x1f):'direct',(7,0x1f):'LP',(7,0x0f):'none',(0,0x9f):'3OFF',(1,0x0f):'v1mute',(0,0x17):'dir v7',(7,0x17):'LP v7'}
for full in range(4):
    blk=S[63+full*9:63+full*9+9]; L={}
    for a_,n,r in blk: L[(r[23],r[24])]=(lv(O,a_,n),k*lv(Sx,a_,n))
    base=L[(7,0x0f)]
    print(f"full={full}: "+" ".join(f"{names[q]} {(v[0]-base[0])/1000:5.1f}/{(v[1]-base[1])/1000:5.1f}" for q,v in L.items() if q!=(7,0x0f)))
for j in range(4):
    blk=S[63+36+j*6:63+36+j*6+6]
    r=[(lv(O,a_,n),k*lv(Sx,a_,n)) for a_,n,_ in blk]
    print(f"filt {blk[0][2][23]:02x}: vol 0->15 {(r[1][0]-r[0][0])/1000:6.1f}/{(r[1][1]-r[0][1])/1000:6.1f}  0->8 {(r[3][0]-r[2][0])/1000:6.1f}/{(r[3][1]-r[2][1])/1000:6.1f}")
