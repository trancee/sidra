#!/bin/zsh
# PROTOTYPE (issue 95): tunes.sh <name> <sed-expr on $FILE>: sidra-only rerun of the 40 filtered subtunes vs cached oracle renders.
cd /Users/grosswilerp/Projects/sidra
export HTTPS_PROXY= HTTP_PROXY= https_proxy= http_proxy=
F=${FILE:-crates/sidra-sid/src/params/fitted.rs}; cp $F /tmp/p95/edit.bak
[ -n "$2" ] && sed -i '' "$2" $F
cargo test -q --release -p xtask --test proto115 --no-run >/dev/null 2>&1
mkdir -p /tmp/p95/$1
while read t s; do
  DUMP=/tmp/p115/$t-$s.dump OUT=/tmp/p95/$1/$t-$s cargo test -q --release -p xtask --test proto115 -- --ignored >/dev/null 2>&1
done < /tmp/p115/f40.txt
cp /tmp/p95/edit.bak $F
.tools/venv/bin/python3 - /tmp/p95/$1 <<'PY'
import sys, numpy as np
from scipy import signal
sys.path.insert(0, "scripts/t2-calibrate"); import metrics as m
d=sys.argv[1]; rows=[]
for l in open('/tmp/p115/f40.txt'):
    t,s=l.split(); b=f'/tmp/p115/{t}-{s}'
    O=np.load(b+'.o48.npy'); S0=np.load(b+'.s48.npy')
    S=signal.resample_poly(np.fromfile(f'{d}/{t}-{s}.sidra.f32','<f4').astype(float),500,10263)
    k=min(len(O),len(S)); a=48000  # skip the unsettled first second
    def sc(X):
        o,x=O[a:k],X[a:k]; g=m.ls_gain(o,x); return m.snr_db(o,g*x), m.lsd_db(o,g*x)
    b0,b1=sc(S0),sc(S); rows.append((b0[1],b1[1])); print(f"{t:14} {s:>2} lsd {b0[1]:.3f} -> {b1[1]:.3f}  snr {b0[0]:.2f} -> {b1[0]:.2f}")
r=np.array(rows); print(f"mean lsd {r[:,0].mean():.3f} -> {r[:,1].mean():.3f}; better {(r[:,1]<r[:,0]-0.05).sum()}, worse {(r[:,1]>r[:,0]+0.05).sum()}")
PY
rm -f /tmp/p95/$1/*.f32 /tmp/p95/$1/*.stim
