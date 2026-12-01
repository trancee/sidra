import subprocess, time, statistics, re, os, sys
# run from a dir containing the built artifacts; optional argv[1] = substring filter on case names
FILTER = sys.argv[1] if len(sys.argv) > 1 else ""
N = 2_000_000_000
WT = os.environ.get("WASMTIME", "../../.tools/wasmtime-v51.0.0-aarch64-macos/wasmtime")
M = "mbt/_build"
cases = [
 ("Rust native (LLVM, aarch64)", ["rust/target/release/bench6502", str(N)], "self"),
 ("Rust wasm32-unknown-unknown / V8", ["node","js/run-export.mjs","rust/target/wasm32-unknown-unknown/release/bench6502.wasm","x",str(N)], "self"),
 ("Rust wasm / wasmtime", [WT,"run","--invoke","run","rust/target/wasm32-unknown-unknown/release/bench6502.wasm",str(N)], "wall"),
 ("C (clang -O3) wasm32 / V8", ["node","js/run-export.mjs","c/bench.wasm","x",str(N)], "self"),
 ("C (clang -O3) wasm32 / wasmtime", [WT,"run","--invoke","run","c/bench.wasm",str(N)], "wall"),
 ("MoonBit native (C backend)", [M+"/native/release/build/main/main.exe"], "wall"),
 ("MoonBit wasm (linear) / V8", ["node","js/run-export.mjs",M+"/wasm/release/build/lib/lib.wasm","x",str(N)], "self"),
 ("MoonBit wasm (linear) / wasmtime", [WT,"run","--invoke","run",M+"/wasm/release/build/lib/lib.wasm",str(N)], "wall"),
 ("MoonBit wasm-gc / V8", ["node","js/run-export.mjs",M+"/wasm-gc/release/build/lib/lib.wasm","x",str(N)], "self"),
 ("MoonBit JS backend / node", ["node",M+"/js/release/build/main/main.js"], "wall"),
 ("Go native", ["go/bench-native",str(N)], "self"),
 ("Go wasip1 / node WASI", ["node","--no-warnings","js/run-wasi.mjs","go/bench.wasm",str(N)], "self"),
 ("Go wasip1 / wasmtime", [WT,"run","go/bench.wasm",str(N)], "self"),
 ("TinyGo wasip1 / wasmtime", [WT,"run","go/bench-tinygo.wasm",str(N)], "self"),
 ("TinyGo wasip1 / node WASI", ["node","--no-warnings","js/run-wasi.mjs","go/bench-tinygo.wasm",str(N)], "self"),
 ("Zig native (ReleaseFast)", ["zig/bench-native"], "wall"),
 ("Zig wasm32-freestanding / V8", ["node","js/run-export.mjs","zig/bench.wasm","x",str(N)], "self"),
 ("Zig wasm / wasmtime", [WT,"run","--invoke","run","zig/bench.wasm",str(N)], "wall"),
 ("AssemblyScript -O3 / V8", ["node","js/run-export.mjs","as/bench.wasm","x",str(N)], "self"),
 ("AssemblyScript / wasmtime", [WT,"run","--invoke","run","as/bench.wasm",str(N)], "wall"),
 ("Hand-written JS / V8", ["node","js/run-js.mjs",str(N)], "self"),
]
for name, cmd, mode in cases:
    if FILTER not in name: continue
    ts = []
    out = ""
    for _ in range(5):
        t = time.perf_counter(); p = subprocess.run(cmd, capture_output=True, text=True); out = p.stdout + p.stderr; dt = time.perf_counter() - t
        if mode == "self":
            m = re.search(r"([\d.]+)s ", out); dt = float(m.group(1))
        ts.append(dt)
    chk = "1996647117" in out
    med = statistics.median(ts)
    print(f"| {name} | {med:.3f} | {N/med/1e6:.0f} | {min(ts):.3f}-{max(ts):.3f} | {'ok' if chk else 'BAD:'+out.strip()[:40]} |", flush=True)
