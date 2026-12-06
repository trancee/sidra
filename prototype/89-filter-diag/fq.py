import numpy as np, scipy.signal as sg, scipy.optimize as so, sys
d=np.fromfile('filter.f32',dtype=np.float32).reshape(-1,2).astype(float)
segs=[l.split(' ',2) for l in open('filter.segs')]
fs=985248
def H2(f,f0,Q,mode):
    s=1j*f/f0; den=1+s/Q+s*s
    num={0x10:1,0x20:s/Q,0x40:s*s}[mode]
    return np.abs(num/den)**2
out=[]
for st,ln,regs in segs[1:]:
    st,ln=int(st),int(ln); r=[int(x,16) for x in regs.strip('[]\n').split(',')]
    fc=(r[0x16]<<3)|(r[0x15]&7); res=r[0x17]>>4; mode=r[0x18]&0x70
    a=st+1024
    f,po=sg.welch(d[a:st+ln,0],fs,nperseg=4096); _,pm=sg.welch(d[a:st+ln,1],fs,nperseg=4096)
    k=(f>100)&(f<40000); f=f[k]
    res_=[]
    for p in (po[k],pm[k]):
        lp=10*np.log10(p)
        def err(x):
            m=10*np.log10(H2(f,np.exp(x[0]),np.exp(x[1]),mode)*np.sinc(f/61579)**2)+x[2]
            return m-lp
        best=None
        for f0 in (200,1000,4000,12000):
            for q in (0.5,1.5,4):
                x0=[np.log(f0),np.log(q),np.mean(lp)]
                s=so.least_squares(err,x0)
                if best is None or s.cost<best.cost: best=s
        res_.append((np.exp(best.x[0]),np.exp(best.x[1]),np.sqrt(2*best.cost/len(f))))
    out.append((mode,res,fc,*res_[0],*res_[1]))
np.save('fq.npy',np.array(out))
for mode in (0x10,0x20,0x40):
  for res in (0,4,8,12,15):
    print(f'mode {mode:02x} res {res}: fc f0O f0M ratio QO QM rmsO rmsM')
    for o in out:
      if o[0]==mode and o[1]==res:
        print(f'  {int(o[2]):5d} {o[3]:7.0f} {o[6]:7.0f} {o[6]/o[3]:5.2f} {o[4]:5.2f} {o[7]:5.2f} {o[5]:4.1f} {o[8]:4.1f}')
