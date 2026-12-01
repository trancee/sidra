#!/usr/bin/env bash
# Headroom numbers: native bench, node-wasm, and (if Chrome exists) headless Chrome for both variants.
set -euo pipefail
cd "$(dirname "$0")"
TC=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
export PATH="$(dirname "$(rustup which --toolchain "$TC" rustc)"):$PATH"
(cd core && cargo run --quiet --release --example bench -- 20)
(cd core && cargo rustc --quiet --release --target wasm32-unknown-unknown --lib --crate-type cdylib)
cp core/target/wasm32-unknown-unknown/release/dummy_core.wasm www/core.wasm
node bench-node.mjs 20
CHROME="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
[ -x "$CHROME" ] || { echo "no Chrome; open serve.sh URLs manually"; exit 0; }
rm -rf results; node server.mjs & SRV=$!; trap 'kill $SRV 2>/dev/null' EXIT; sleep 1
for V in A B; do
  "$CHROME" --headless=new --autoplay-policy=no-user-gesture-required --no-first-run \
    --user-data-dir="$PWD/target/chrome-profile" "http://localhost:8064/?variant=$V&auto=1&secs=${SECS:-4}&sweep=${SWEEP:-1,4,8,16,32,48,64,96}" \
    >/dev/null 2>&1 & CH=$!
  for _ in $(seq 120); do [ -f results/report-$V.json ] && break; sleep 1; done
  kill $CH 2>/dev/null || true; wait $CH 2>/dev/null || true
done
node -e '
for (const v of ["A","B"]) { try { const r=require("./results/report-"+v+".json"); console.log("chrome "+v, r.error||"", r.clock||"", JSON.stringify(r.playbackStats));
  for (const x of r.results||[]) console.log(`  cost=${x.cost}: mean ${x.mean?.toFixed(4)} ms p99 ${x.p99?.toFixed(4)} max ${x.max?.toFixed(4)} headroom ${x.headroom?.toFixed(1)}x underruns ${x.underruns} overBudget ${x.overBudget}`);
} catch (e) { console.log("chrome "+v+": no report") } }'
