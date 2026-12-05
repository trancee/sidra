#!/usr/bin/env bash
# Builds the fit oracle harness into .tools/fit-oracle/ against the pinned libsidplayfp
# build tree (`cargo xtask oracles`). Only the public reSIDfp headers are included
# (ADR 0001; enforced by `cargo xtask check-structure`).
set -euo pipefail
cd "$(dirname "$0")/../.."
src=.tools/src/libsidplayfp-2.16.1
residfp=$src/src/builders/residfp-builder/residfp
lib=$residfp/.libs/libresidfp.a
if [ ! -f "$lib" ]; then
    echo "fit-oracle: $lib missing; run \`cargo xtask oracles\` first" >&2
    exit 1
fi
mkdir -p .tools/fit-oracle
c++ -std=c++17 -O2 -Wall -Wextra -DHAVE_CONFIG_H -I"$residfp" -I"$src/src" scripts/fit-oracle/fit-oracle.cpp "$lib" \
    -o .tools/fit-oracle/fit-oracle
echo .tools/fit-oracle/fit-oracle
