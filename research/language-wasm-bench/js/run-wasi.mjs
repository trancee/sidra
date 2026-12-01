import { WASI } from 'node:wasi';
import { readFileSync } from 'node:fs';
const [file, ...args] = process.argv.slice(2);
const wasi = new WASI({ version: 'preview1', args: [file, ...args], env: {} });
const m = await WebAssembly.compile(readFileSync(file));
const inst = await WebAssembly.instantiate(m, wasi.getImportObject());
wasi.start(inst);
