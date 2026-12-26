#!/bin/zsh
export HTTPS_PROXY= HTTP_PROXY= https_proxy= http_proxy=
cargo test -q --release -p xtask --test proto114 --no-run 2>/dev/null
run() { env "$@" cargo test -q --release -p xtask --test proto114 -- --ignored --nocapture 2>&1 | grep SUMMARY | tr '\n' ' '; echo; }
echo "base $(run X=1)"
typeset -A base
base=(FC_VOLTS 6.410370025013526 VT 0.5260871958733662 KP 7.923791130911488e-5 N 0.7040638403426271 THETA 0.07855785371354256 AMP_GAIN 5.188287520736795 RES_FB 22.44775482122814 VOICE_R 339.84154903935047 BP_LEAK 1022.7683060799974 LP_LEAK 775.2371219694552)
for k v in ${(kv)base}; do for m in 0.5 2; do echo "$k x$m $(run $k=$(( v * m )))"; done; done
for m in 0.5 2; do echo "RES_SCALE x$m $(run RES_SCALE=$m)"; done
