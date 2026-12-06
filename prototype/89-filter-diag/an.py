import numpy as np, scipy.signal as sg, sys
d=np.fromfile('filter.f32',dtype=np.float32).reshape(-1,2).astype(float)
segs=[l.split(' ',2) for l in open('filter.segs')]
fs=985248
rows=[]
for st,ln,regs in segs[1:]:
    st,ln=int(st),int(ln); r=[int(x,16) for x in regs.strip('[]\n').split(',')]
    fc=(r[0x16]<<3)|(r[0x15]&7); res=r[0x17]>>4; mode=r[0x18]&0x70
    a=st+2048; o=d[a:st+ln,0]; m=d[a:st+ln,1]
    f,po=sg.welch(o,fs,nperseg=2048); _,pm=sg.welch(m,fs,nperseg=2048)
    k=f<=20500
    rows.append((mode,res,fc,f[k],po[k],pm[k]))
# global gain
lo=np.concatenate([10*np.log10(r[4]+1e-30) for r in rows]); lm=np.concatenate([10*np.log10(r[5]+1e-30) for r in rows])
off=np.median(lo-lm); print('offset',off)
def cen(f,p): return (f*p).sum()/p.sum()
def peak(f,p): return f[np.argmax(p[1:])+1]
def lvl(p): return 10*np.log10(p.sum())
sel=sys.argv[1] if len(sys.argv)>1 else 'all'
for mode in (0x10,0x20,0x40):
  for res in (0,8,15):
    print(f'mode {mode:02x} res {res}: fc  dLevel  cenO cenM  pkO pkM')
    for (md,rs,fc,f,po,pm) in rows:
        if md==mode and rs==res:
            print(f'  {fc:5d} {lvl(po)-lvl(pm)-off:6.1f} {cen(f,po):6.0f} {cen(f,pm):6.0f} {peak(f,po):6.0f} {peak(f,pm):6.0f}')
