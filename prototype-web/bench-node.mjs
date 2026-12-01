// Headless wasm timing in Node (same .wasm the browser loads).
import { readFileSync } from 'node:fs';
const bytes = readFileSync(new URL('./www/core.wasm', import.meta.url));
const { instance } = await WebAssembly.instantiate(bytes, {});
const e = instance.exports;
const secs = Number(process.argv[2] ?? 30);
const budget = 128 / 48000 * 1e3;
for (const cost of [1, 2, 4, 8]) {
  const core = e.core_new(0x1234);
  e.core_set_cost(core, cost);
  const buf = e.core_buf(128);
  const n = Math.floor(secs * 48000 / 128);
  const t = new Float64Array(n);
  const t0 = performance.now();
  for (let i = 0; i < n; i++) { const q = performance.now(); e.core_render(core, buf, 128); t[i] = performance.now() - q; }
  const total = (performance.now() - t0) / 1e3;
  t.sort();
  const mean = t.reduce((a, b) => a + b, 0) / n;
  const cps = n * 128 / 48000 * 985248 * cost / total;
  console.log(`node-wasm cost=${cost}: ${(cps / 1e6).toFixed(1)} Mcyc/s (x${(cps / 985248).toFixed(1)} real-time), quantum mean ${mean.toFixed(4)} ms p99 ${t[Math.floor(n * .99)].toFixed(4)} max ${t[n - 1].toFixed(4)}, headroom ${(budget / mean).toFixed(1)}x`);
}
