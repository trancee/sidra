#!/bin/zsh
# PROTOTYPE (issue 95): vsweep.sh <name> <sed-expr on fitted.rs>: sidra-only rerun of probe-lvl, reusing the oracle run.
cd /Users/grosswilerp/Projects/sidra
export HTTPS_PROXY= HTTP_PROXY= https_proxy= http_proxy=
F=${FILE:-crates/sidra-sid/src/params/fitted.rs}; cp $F /tmp/p95/fitted.bak
[ -n "$2" ] && sed -i '' "$2" $F
P=/tmp/p95/$1
DUMP=/tmp/p115/probe-lvl.dump OUT=$P CYCLES=28000000 cargo test -q --release -p xtask --test proto115 -- --ignored >/dev/null 2>&1 || echo fail
cp /tmp/p95/fitted.bak $F
.tools/venv/bin/python3 - $P <<'PY'
import sys, numpy as np
from scipy import signal
from scipy.ndimage import uniform_filter1d
p=sys.argv[1]; FS,CLK=48000,985248; b='/tmp/p115/probe-lvl'
S=signal.resample_poly(np.fromfile(p+'.sidra.f32','<f4').astype(float),500,10263)
O,Sn,On=np.load(b+'.o48.npy'),np.load(b+'-nf.s48.npy'),np.load(b+'-nf.o48.npy')
out=[]
for l in open(b+'.segs'):
    t,res,fc,sus=map(int,l.split())
    if res!=15 or fc==384: continue
    a=int((t/CLK+0.15)*FS); e=int((t/CLK+0.98)*FS)
    w=lambda x: signal.welch(x[a:e],FS,nperseg=4096)
    f,ps=w(S); _,po=w(O); _,psn=w(Sn); _,pon=w(On)
    hs=uniform_filter1d(10*np.log10(ps/psn),9); ho=uniform_filter1d(10*np.log10(po/pon),9)
    m=(f>60)&(f<150); hs-=hs[m].mean(); ho-=ho[m].mean()
    c=lambda h: f[np.argmax((f>150)&(h<-3))]
    k=(f>200)&(f<16000); err=np.sqrt(((hs-ho)[k]**2).mean())
    out.append(f"{sus:x}/{fc}:{c(hs):.0f}/{c(ho):.0f} e{err:.1f}")
print(p.split('/')[-1].ljust(12), "  ".join(out))
PY
rm -f $P.sidra.f32 $P.stim
