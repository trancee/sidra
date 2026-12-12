# PROTOTYPE (issue 95): coherent transfer ratio |H_oracle/H_sidra| in dB per bin, by mode and FC
# (RES 0..3 averaged), from the cross spectrum of the same-input segments.
import numpy as np, os
S=2048; H=1024; NB=42; w=0.5-0.5*np.cos(2*np.pi*np.arange(S)/S)
TAG=os.environ.get('TAG','0_3'); RMAX=int(os.environ.get('RMAX','3'))
d=np.fromfile(f'.cache/diag95/{TAG}.f64').reshape(-1,2)
acc={}
for l in open(f'.cache/diag95/{TAG}.segs'):
    st,ln,regs=l.split(); st,ln=int(st),int(ln); r=[int(x,16) for x in regs.split(',')]
    fc=(r[0x16]<<3)|(r[0x15]&7); mode=r[0x18]&0x70; rs=r[0x17]>>4
    if rs>RMAX: continue
    o=d[st+1024:st+ln,0]; m=d[st+1024:st+ln,1]
    C=np.zeros(NB,complex); Sm=np.zeros(NB)
    for s in range(0,len(o)-S+1,H):
        a=np.fft.fft((o[s:s+S]-o[s:s+S].mean())*w)[1:NB+1]; b=np.fft.fft((m[s:s+S]-m[s:s+S].mean())*w)[1:NB+1]
        C+=a*np.conj(b); Sm+=abs(b)**2
    k=(mode,fc); acc.setdefault(k,[np.zeros(NB,complex),np.zeros(NB)]); acc[k][0]+=C; acc[k][1]+=Sm
f=np.arange(1,NB+1)*985248/2048
print("kHz        ", " ".join(f"{x/1000:5.1f}" for x in f[::3]))
for (mode,fc),(C,Sm) in sorted(acc.items()):
    T=C/Sm; db=20*np.log10(abs(T)); ph=np.degrees(np.angle(T))
    print(f"{ {16:'LP',32:'BP',64:'HP'}[mode]} {fc:4d} dB", " ".join(f"{x:+5.1f}" for x in db[::3]))
