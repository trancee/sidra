# PROTOTYPE (issue 92): raw LP PSDs at low FC, dB relative to each series' peak.
import numpy as np
exec(open('prototype/92-filter-shape/brk.py').read().split("rows=[]")[0])
for tag in ['0_3']:
    d=np.fromfile(f'.cache/diag92s/{tag}.f64').reshape(-1,2)
    acc={}
    for l in open(f'.cache/diag92s/{tag}.segs'):
        st,ln,regs=l.split(); st,ln=int(st),int(ln); r=[int(x,16) for x in regs.split(',')]
        fc=(r[0x16]<<3)|(r[0x15]&7); rs=r[0x17]>>4; mode=r[0x18]&0x70
        if mode!=0x10 or fc>512 or rs!=0: continue
        acc[fc]=(psd(d[st+1024:st+ln,0]),psd(d[st+1024:st+ln,1]))
    f=np.arange(1,NB+1)*985248/2048
    print("kHz   "+" ".join(f"{x/1000:5.1f}" for x in f[::2]))
    for fc,(o,m) in sorted(acc.items()):
        print(f"fc{fc:4d} O"," ".join(f"{x:5.0f}" for x in (10*np.log10(o/o.max()))[::2]))
        print(f"       M"," ".join(f"{x:5.0f}" for x in (10*np.log10(m/m.max()))[::2]))
