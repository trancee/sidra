#!/usr/bin/env bash
# Full measurement: native bench, node-wasm, headless Chrome (AudioWorklet variant A + main thread), CDP CPU throttling.
set -euo pipefail
cd "$(dirname "$0")"
SECS=${SECS:-10}
TC=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
export PATH="$(dirname "$(rustup which --toolchain "$TC" rustc)"):$PATH"
echo "CPU: $(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m)  rustc: $(rustc --version)  node: $(node --version)"
(cd core && cargo run --quiet --release --example bench -- "$SECS")
./build-wasm.sh
node bench-node.mjs "$SECS"
CHROME="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
[ -x "$CHROME" ] || { echo "no Chrome"; exit 0; }
mkdir -p results; node server.mjs >/dev/null & SRV=$!; trap 'kill $SRV 2>/dev/null' EXIT; sleep 1
CODES=${CODES:-1,5,3,7,259,513,515}
rm -f results/*.json
# AudioWorklet (variant A) at real load, then saturation sweep (extra renders per quantum until over budget).
node cdp-run.mjs "worklet-x1" 1 "mode=worklet&secs=${CSECS:-4}&codes=$CODES"
node cdp-run.mjs "worklet-sat" 1 "mode=worklet&secs=2&codes=1,3,513,515&reps=1,2,3,4,6,8,10,12,16,20,24,32"
# CDP CPU throttling: applies to the page main thread only (not the AudioWorklet thread, see worklet-x4),
# so the phone proxy is the same render loop on the throttled main thread.
for RATE in 1 4 6; do node cdp-run.mjs "main-x$RATE" "$RATE" "mode=main&secs=${CSECS:-4}&codes=$CODES"; done
node cdp-run.mjs "worklet-x4" 4 "mode=worklet&secs=${CSECS:-4}&codes=1,3"
node report.mjs
