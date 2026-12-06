import numpy as np, scipy.signal as sg, scipy.optimize as so, sys, warnings
warnings.filterwarnings('ignore')
d=np.fromfile('filter.f32',dtype=np.float32).reshape(-1,3).astype(float)
segs=[l.split(' ',2) for l in open('filter.segs')]
fs=985248
def H(f,f0,Q,mode):
    s=1j*f/f0; den=1+s/Q+s*s
    return {0x10:1,0x20:s/Q,0x40:s*s}[mode]/den
out=[];tfs={}
for st,ln,regs in segs[1:]:
    st,ln=int(st),int(ln); r=[int(x,16) for x in regs.strip('[]\n').split(',')]
    fc=(r[0x16]<<3)|(r[0x15]&7); res=r[0x17]>>4; mode=r[0x18]&0x70
    a=st+1024; o,m,x=(d[a:st+ln,i] for i in range(3))
    f,pxx=sg.welch(x,fs,nperseg=2048)
    k=(f>300)&(f<20000); f=f[k]
    row=[mode,res,fc]
    for y in (o,m):
        _,pxy=sg.csd(x,y,fs,nperseg=2048); h=pxy[k]/pxx[k]
        tfs[(mode,res,fc,len(row))]=h
        lh=20*np.log10(np.abs(h))
        def err(p):
            return 20*np.log10(np.abs(H(f,np.exp(p[0]),np.exp(p[1]),mode)))+p[2]-lh
        best=None
        for f0 in (300,1500,5000,15000):
            for q in (0.6,2):
                s=so.least_squares(err,[np.log(f0),np.log(q),lh.max()])
                if best is None or s.cost<best.cost: best=s
        row+= [np.exp(best.x[0]),np.exp(best.x[1]),best.x[2],np.sqrt(2*best.cost/len(f))]
    out.append(row)
out=np.array(out); np.save('tf.npy',out)
import pickle; pickle.dump((f,tfs),open('tfs.pkl','wb'))
for mode in (0x10,0x20,0x40):
  for res in (0,4,8,12,15):
    print(f'mode {mode:02x} res {res}: fc f0O f0M ratio | QO QM | gO gM | rmsO rmsM')
    for o in out:
      if o[0]==mode and o[1]==res:
        print(f'  {int(o[2]):5d} {o[3]:7.0f} {o[7]:7.0f} {o[7]/o[3]:5.2f} | {o[4]:5.2f} {o[8]:5.2f} | {o[5]:6.1f} {o[9]:6.1f} | {o[6]:4.2f} {o[10]:4.2f}')
