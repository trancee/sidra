#!/bin/sh
# Builds all benchmark artifacts in place. Expects toolchains in ../../.tools (see research/language-wasm.md).
set -e
cd "$(dirname "$0")"
T=${TOOLS:-$(cd ../../.tools && pwd)}
export RUSTUP_HOME=$T/rustup CARGO_HOME=$T/cargo MOON_HOME=$T/moon
export PATH=$T/cargo/bin:$T/moon/bin:$PATH
LLD=$(ls "$RUSTUP_HOME"/toolchains/*/lib/rustlib/*/bin/rust-lld | head -1)

(cd rust && cargo build -q --release && cargo build -q --release --target wasm32-unknown-unknown --lib)
/opt/homebrew/opt/llvm/bin/clang --target=wasm32 -O3 -nostdlib -c c/bench.c -o c/bench.o
"$LLD" -flavor wasm --no-entry --export=run -O3 c/bench.o -o c/bench.wasm
(cd mbt && for t in native wasm wasm-gc js; do moon build -q --release --target $t; done)
(cd go && go build -o bench-native . && GOOS=wasip1 GOARCH=wasm go build -o bench.wasm .)
(cd go && WASMOPT=${WASMOPT:-$T/moon/bin/moon-wasm-opt} "$T"/tinygo/bin/tinygo build -o bench-tinygo.wasm -target=wasip1 -opt=2 -no-debug .)
"$T"/zig-aarch64-macos-0.17.1/zig build-exe zig/main.zig -O ReleaseFast -femit-bin=zig/bench-native
"$T"/zig-aarch64-macos-0.17.1/zig build-exe zig/bench.zig -target wasm32-freestanding -fno-entry -rdynamic -O ReleaseFast -femit-bin=zig/bench.wasm
"$T"/as/node_modules/.bin/asc as/bench.ts -O3 --noAssert --runtime stub --use abort= -o as/bench.wasm
