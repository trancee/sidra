import { run } from './bench.mjs';
const n = Number(process.argv[2] ?? 500e6);
run(1e6);
const t = performance.now(); const r = run(n); const dt = (performance.now() - t) / 1000;
console.log(`js(V8) chk=${r} ${dt.toFixed(3)}s ${(n/dt/1e6).toFixed(1)} Mcyc/s`);
