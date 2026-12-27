# PROTOTYPE (issue 115): filter transfer magnitude per chip = filtered / unfiltered (same writes).
import numpy as np, sys
from scipy import signal
from scipy.ndimage import uniform_filter1d
p=sys.argv[1]; FS,CLK=48000,985248
S,O=np.load(p+'.s48.npy'),np.load(p+'.o48.npy'); Sn,On=np.load(p+'-nf.s48.npy'),np.load(p+'-nf.o48.npy')
segs=[tuple(map(int,l.split())) for l in open(p+'.segs')]
print("res fc | f0 sidra ref ratio | peak dB sidra ref | -3dB..: H(2·f0ref) sidra ref | H(8k) sidra ref")
out=[]
for t,res,fc in segs:
    a=int((t/CLK+0.1)*FS); b=int((t/CLK+0.39)*FS)
    w=lambda x: signal.welch(x[a:b],FS,nperseg=1024)
    f,ps=w(S); _,po=w(O); _,psn=w(Sn); _,pon=w(On)
    hs=uniform_filter1d(10*np.log10(ps/psn),5); ho=uniform_filter1d(10*np.log10(po/pon),5)
    hs-=hs[(f>60)&(f<150)].mean(); ho-=ho[(f>60)&(f<150)].mean()
    m=(f>150)&(f<16000); ks,ko=np.argmax(np.where(m,hs,-999)),np.argmax(np.where(m,ho,-999))
    i2=np.searchsorted(f,min(2*f[ko],20000)); i8=np.searchsorted(f,8000)
    out.append((res,fc,f[ks],f[ko],hs[ks],ho[ko],hs[i2],ho[i2],hs[i8],ho[i8]))
    print(f"{res:3} {fc:4} | {f[ks]:6.0f} {f[ko]:6.0f} {f[ks]/f[ko]:5.2f} | {hs[ks]:5.1f} {ho[ko]:5.1f} | {hs[i2]:6.1f} {ho[i2]:6.1f} | {hs[i8]:6.1f} {ho[i8]:6.1f}")
np.save(p+'.h.npy',np.array(out))
