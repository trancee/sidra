#!/bin/zsh
# PROTOTYPE (issue 95): vsweep2.sh <probe> <name> <sed-expr>: sidra-only rerun of /tmp/p95/<probe> with a param edit; corner.py vs the cached oracle.
cd /Users/grosswilerp/Projects/sidra
export HTTPS_PROXY= HTTP_PROXY= https_proxy= http_proxy=
F=${FILE:-crates/sidra-sid/src/params/fitted.rs}; cp $F /tmp/p95/edit.bak
[ -n "$3" ] && sed -i '' "$3" $F
B=/tmp/p95/$1; P=/tmp/p95/$1-$2
DUMP=$B.dump OUT=$P CYCLES=${CYCLES:-42000000} cargo test -q --release -p xtask --test proto115 -- --ignored >/dev/null 2>&1 || echo fail
cp /tmp/p95/edit.bak $F
.tools/venv/bin/python3 -c "import numpy as np; from scipy import signal; np.save('$P.v.npy', signal.resample_poly(np.fromfile('$P.sidra.f32','<f4').astype(float),500,10263))"
rm -f $P.sidra.f32 $P.stim
echo "== $2"; .tools/venv/bin/python3 /tmp/p95/corner.py $B $P.v.npy | awk 'NR==1 || $1=="f" || $1=="1"' | cut -d'|' -f1-2
