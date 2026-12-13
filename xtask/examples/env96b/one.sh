#!/bin/zsh
ALL=(env_test_ra_0000.prg env_test_ra_0100.prg env_test_ra_ff00.prg env_test_adra_1.prg env_test_adra_2.prg env_test_ar_1.prg env_test_ar_2.prg env_test_ar_3.prg)
KN=$1 BRIEF=1 ./target/release/examples/envdump $ALL | awk -v k=$1 '{c=c" "$NF} END{print k c}'
