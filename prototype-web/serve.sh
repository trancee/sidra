#!/usr/bin/env bash
# Build the dummy core to wasm and serve the spike page with COOP/COEP headers.
set -euo pipefail
cd "$(dirname "$0")"
TC=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
rustup toolchain install "$TC" --profile minimal --target wasm32-unknown-unknown >/dev/null 2>&1 || true
# Homebrew's cargo ignores rust-toolchain.toml, so put the rustup toolchain first explicitly.
export PATH="$(dirname "$(rustup which --toolchain "$TC" rustc)"):$PATH"
(cd core && cargo rustc --quiet --release --target wasm32-unknown-unknown --lib --crate-type cdylib)
cp core/target/wasm32-unknown-unknown/release/dummy_core.wasm www/core.wasm
echo "core.wasm: $(wc -c < www/core.wasm) bytes"
exec node server.mjs
