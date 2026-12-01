// usage: node run-export.mjs file.wasm label n  (expects export run(i64)->i64)
import { readFileSync } from 'node:fs';
const [file, label, nStr] = process.argv.slice(2);
const n = BigInt(nStr ?? 500000000);
const bytes = readFileSync(file);
const imports = new Proxy({}, { get: () => new Proxy({}, { get: () => () => {} }) });
const { instance } = await WebAssembly.instantiate(bytes, imports, { builtins: ['js-string'], importedStringConstants: '_' });
const run = instance.exports.run;
run(1000000n);
const t = performance.now(); const r = run(n); const dt = (performance.now() - t) / 1000;
console.log(`${label} chk=${r} ${dt.toFixed(3)}s ${(Number(n)/dt/1e6).toFixed(1)} Mcyc/s size=${bytes.length}B`);
