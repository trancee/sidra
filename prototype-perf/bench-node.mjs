// Headless wasm timing in Node/V8 (same .wasm the browser loads). Codes: see core/examples/bench.rs `describe`.
import { readFileSync } from 'node:fs';
const bytes = readFileSync(new URL('./www/core.wasm', import.meta.url));
const { instance } = await WebAssembly.instantiate(bytes, {});
const e = instance.exports;
const secs = Number(process.argv[2] ?? 20);
const codes = (process.argv[3] ?? '1,5,3,7,259,513,515,129,65,97,9,25,121,131,67,99,11,27,123').split(',').map(Number);
const budget = 128 / 48000 * 1e3;
const names = ['cpu', 'vic/cia', 'sid-dig', 'sid-analog', 'resampler'];
const describe = (c) => `${Math.max(1, c & 3)}SID fir${c & 4 ? 64 : 32}` + names.filter((_, i) => (c >> 3) & (1 << i)).map((n) => ' -' + n).join('') + (c & 256 ? ' shared-tables' : '') + (c & 512 ? ' FAST' : '');
let t0 = performance.now();
const core = e.core_new(0x1234);
console.log(`node-wasm construction: ${(performance.now() - t0).toFixed(1)} ms`);
const buf = e.core_buf(128);
for (const code of codes) {
  e.core_set_cost(core, code);
  for (let i = 0; i < 375; i++) e.core_render(core, buf, 128);
  const n = Math.floor(secs * 48000 / 128);
  const t = new Float64Array(n);
  t0 = performance.now();
  for (let i = 0; i < n; i++) { const q = performance.now(); e.core_render(core, buf, 128); t[i] = performance.now() - q; }
  const total = (performance.now() - t0) / 1e3;
  t.sort();
  const mean = t.reduce((a, b) => a + b, 0) / n;
  const rt = secs / total;
  console.log(`node-wasm code=${String(code).padEnd(4)} ${describe(code).padEnd(40)} x${rt.toFixed(1).padStart(6)} RT ${(1e9 / (rt * 985248)).toFixed(2).padStart(6)} ns/cyc  quantum mean ${mean.toFixed(4)} p99 ${t[Math.floor(n * .99)].toFixed(4)} max ${t[n - 1].toFixed(4)} ms headroom ${(budget / mean).toFixed(1)}x`);
}
