# PROTOTYPE (issue 95): oracle/sidra coherence and transfer ratio per bin for one mode, by FC.
import numpy as np, os
exec(open('prototype/95-filter/brk.py').read().split("rows=[]")[0])
MODE=int(os.environ.get('MODE','16')); RES=int(os.environ.get('RES','0'))
f=np.arange(1,NB+1)*985248/2048
print("kHz        ", " ".join(f"{x/1000:5.1f}" for x in f[::3]))
for tag in ['0_3']:
    d=np.fromfile(f'.cache/diag95/{tag}.f64').reshape(-1,2)
    for l in open(f'.cache/diag95/{tag}.segs'):
        st,ln,regs=l.split(); st,ln=int(st),int(ln); r=[int(x,16) for x in regs.split(',')]
        fc=(r[0x16]<<3)|(r[0x15]&7); mode=r[0x18]&0x70; rs=r[0x17]>>4
        if mode!=MODE or rs!=RES: continue
        o=d[st+1024:st+ln,0]; m=d[st+1024:st+ln,1]
        So=np.zeros(NB); Sm=np.zeros(NB); C=np.zeros(NB,complex)
        for s in range(0,len(o)-S+1,H):
            a=np.fft.fft((o[s:s+S]-o[s:s+S].mean())*w)[1:NB+1]; b=np.fft.fft((m[s:s+S]-m[s:s+S].mean())*w)[1:NB+1]
            So+=abs(a)**2; Sm+=abs(b)**2; C+=a*np.conj(b)
        coh=abs(C)**2/(So*Sm)
        print(f"fc{fc:4d} coh", " ".join(f"{x:5.2f}" for x in coh[::3]))
