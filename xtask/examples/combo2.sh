#!/bin/sh
cd /Users/grosswilerp/Projects/sidra
r=$(KN=$1 BRIEF=1 ./target/release/examples/envdump env_test_ra_0000.prg env_test_ra_0100.prg env_test_ra_ff00.prg env_test_adra_1.prg env_test_adra_2.prg env_test_ar_1.prg env_test_ar_2.prg env_test_ar_3.prg | awk '{s+=$NF; printf "%s ", $NF} END{print s}')
echo "$r $1"
