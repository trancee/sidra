import numpy as np
d=np.fromfile('filter_best.f32',dtype=np.float32).reshape(-1,3).astype(float)
segs=[l.split(' ',2) for l in open('filter.segs')]
S=2048;H=1024;w=0.5-0.5*np.cos(2*np.pi*np.arange(S)/S)
def psd(x):
    acc=np.zeros(42);n=0
    for s in range(0,len(x)-S+1,H):
        seg=x[s:s+S]; seg=(seg-seg.mean())*w
        acc+=np.abs(np.fft.fft(seg)[1:43])**2; n+=1
    return acc/n
meta=[];PO=[];PM=[]
for st,ln,regs in segs[1:]:
    st,ln=int(st),int(ln); r=[int(x,16) for x in regs.strip('[]\n').split(',')]
    fc=(r[0x16]<<3)|(r[0x15]&7); res=r[0x17]>>4; mode=r[0x18]&0x70
    PO.append(psd(d[st+1024:st+ln,0]));PM.append(psd(d[st+1024:st+ln,1]));meta.append((mode,res,fc))
PO=np.array(PO);PM=np.array(PM)
lo=10*np.log10(PO+1e-10*PO.max()); lm=10*np.log10(PM+1e-10*PM.max())
D=lo-lm; D-=D.mean()
rms=np.sqrt((D**2).mean(1)); print('total',rms.mean())
meta=np.array(meta)
for mode in (0x10,0x20,0x40):
    k=meta[:,0]==mode; print(f'mode {mode:02x}: {rms[k].mean():.3f}')
    print('  by res:',' '.join(f'{rms[k&(meta[:,1]==r)].mean():.2f}' for r in range(16)))
    print('  by fc :',' '.join(f'{rms[k&(meta[:,2]==f)].mean():.2f}' for f in sorted(set(meta[:,2]))))
# per-bin mean residual (bias) by mode
for mode in (0x10,0x20,0x40):
    k=meta[:,0]==mode
    print(f'bias by bin mode {mode:02x}:',' '.join(f'{x:.1f}' for x in D[k].mean(0)[:42:3]))
# noise floor: residual after removing per-segment smooth (mean over bins) 
print()
fcs=sorted(set(meta[:,2]))
for mode in (0x10,0x40):
    print(f'mode {mode:02x} res0 bias per bin (cols bins 1..42 step2), rows fc')
    for f in fcs[::2]:
        k=(meta[:,0]==mode)&(meta[:,2]==f)&(meta[:,1]<=3)
        print(f'{f:5d}',' '.join(f'{x:5.1f}' for x in D[k].mean(0)[::2]))
