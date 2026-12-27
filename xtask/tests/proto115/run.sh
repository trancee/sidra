#!/bin/zsh
# PROTOTYPE (issue 115): run.sh <dump> <outprefix> [env...]
cd /Users/grosswilerp/Projects/sidra
export HTTPS_PROXY= HTTP_PROXY= https_proxy= http_proxy=
DUMP=$1 OUT=$2 cargo test -q --release -p xtask --test proto115 -- --ignored >/dev/null 2>&1 || { echo fail; exit 1; }
.tools/fit-oracle/fit-oracle 6581 985248 < $2.stim > $2.oracle.bin
.tools/venv/bin/python3 /tmp/p115/cmp.py $2
rm -f $2.sidra.f32 $2.oracle.bin
