# PROTOTYPE (issue 95): per-segment -3 dB corner, peak and output DC, both chips (H = full / NOFILT).
import sys, numpy as np
from scipy import signal
from scipy.ndimage import uniform_filter1d
p=sys.argv[1]; FS,CLK=48000,985248; v=sys.argv[2] if len(sys.argv)>2 else None
S,O=(np.load(v) if v else np.load(p+".s48.npy")),np.load(p+".o48.npy"); Sn,On=np.load(p+'-nf.s48.npy'),np.load(p+'-nf.o48.npy')
gs=np.std(Sn); go=np.std(On)
print("sus res fc | corner sidra ref ratio | peak s r | dc(full-nf)/std(nf) s r")
for l in open(p+'.segs'):
    t,res,fc,sus=map(int,l.split())
    a=int((t/CLK+0.15)*FS); e=int((t/CLK+0.98)*FS)
    w=lambda x: signal.welch(x[a:e],FS,nperseg=4096)
    f,ps=w(S); _,po=w(O); _,psn=w(Sn); _,pon=w(On)
    hs=uniform_filter1d(10*np.log10(ps/psn),9); ho=uniform_filter1d(10*np.log10(po/pon),9)
    m=(f>60)&(f<150); hs-=hs[m].mean(); ho-=ho[m].mean(); k=(f>100)&(f<20000)
    c=lambda h: f[np.argmax((f>150)&(h<-3))]
    ds=(S[a:e].mean()-Sn[a:e].mean())/gs; do=(O[a:e].mean()-On[a:e].mean())/go
    print(f"{sus:3x} {res:3} {fc:4} | {c(hs):6.0f} {c(ho):6.0f} {c(hs)/max(c(ho),1):5.2f} | {hs[k].max():4.1f} {ho[k].max():4.1f} | {ds:+6.3f} {do:+6.3f}")
