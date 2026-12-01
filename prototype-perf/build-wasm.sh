#!/usr/bin/env bash
# Build core.wasm with the pinned rustup toolchain (Homebrew cargo ignores rust-toolchain.toml).
set -euo pipefail
cd "$(dirname "$0")"
TC=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
rustup toolchain install "$TC" --profile minimal --target wasm32-unknown-unknown >/dev/null 2>&1 || true
export PATH="$(dirname "$(rustup which --toolchain "$TC" rustc)"):$PATH"
(cd core && cargo rustc --quiet --release --target wasm32-unknown-unknown --lib --crate-type cdylib)
cp core/target/wasm32-unknown-unknown/release/perf_core.wasm www/core.wasm
echo "core.wasm: $(wc -c < www/core.wasm) bytes"
