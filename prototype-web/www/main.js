const q = new URLSearchParams(location.search);
const variant = (q.get('variant') || 'A').toUpperCase() === 'B' ? 'B' : 'A';
const $ = (id) => document.getElementById(id);
$('variant').textContent = variant === 'A' ? 'A (wasm in AudioWorklet)' : 'B (Worker + SAB ring)';
$('coi').textContent = String(self.crossOriginIsolated);

let ctx, node, worker, idx, cost = Number(q.get('cost') || 1);
let gain;
const totals = { underruns: 0, overBudget: 0, quanta: 0 };
const windows = []; // {t, who, mean, p99, max, cost}

function setCost(c) {
  cost = c;
  $('cost').value = c;
  $('costv').textContent = c;
  if (variant === 'A' && node) node.port.postMessage({ type: 'cost', cost: c });
  if (variant === 'B' && idx) Atomics.store(idx, 2, c);
}
$('cost').oninput = (e) => setCost(Number(e.target.value));
$('vol').oninput = (e) => gain && (gain.gain.value = Number(e.target.value));
setCost(cost);

const fmt = (x) => x.toFixed(4);
function onStats(m) {
  const budget = 128 / ctx.sampleRate * 1e3;
  windows.push({ ...m, t: ctx.currentTime, cost });
  const renderWho = variant === 'A' ? 'worklet' : 'worker';
  if (m.who === renderWho) {
    $('renderwho').textContent = renderWho;
    $('r-mean').textContent = fmt(m.mean); $('r-p99').textContent = fmt(m.p99); $('r-max').textContent = fmt(m.max);
    const hm = budget / m.mean, hp = budget / m.p99;
    $('r-hm').textContent = hm.toFixed(1) + '×'; $('r-hp').textContent = hp.toFixed(1) + '×';
    $('r-hm').className = hm < 2 ? 'bad' : 'ok'; $('r-hp').className = hp < 1.5 ? 'bad' : 'ok';
  }
  if (m.who === 'worklet') {
    $('w-mean').textContent = fmt(m.mean); $('w-p99').textContent = fmt(m.p99); $('w-max').textContent = fmt(m.max);
    Object.assign(totals, { underruns: m.underruns, overBudget: m.overBudget, quanta: m.quanta });
    $('quanta').textContent = m.quanta; $('under').textContent = m.underruns; $('over').textContent = m.overBudget;
    $('under').className = m.underruns ? 'bad' : ''; $('over').className = m.overBudget ? 'bad' : '';
    if (variant === 'B') $('fill').textContent = `${m.fill} frames (${(m.fill / ctx.sampleRate * 1e3).toFixed(1)} ms)`;
    const ps = ctx.playbackStats || ctx.playoutStats; // Chrome-only, newer versions
    if (ps) $('pstats').textContent = JSON.stringify(ps.toJSON ? ps.toJSON() : ps);
  }
}

async function start() {
  $('start').disabled = true;
  ctx = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
  $('sr').textContent = ctx.sampleRate;
  $('budget').textContent = (128 / ctx.sampleRate * 1e3).toFixed(3);
  await ctx.audioWorklet.addModule('worklet.js');
  const bytes = await (await fetch('core.wasm')).arrayBuffer();
  gain = new GainNode(ctx, { gain: Number($('vol').value) });
  gain.connect(ctx.destination);
  const opts = { numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [2], processorOptions: { mode: variant } };
  if (variant === 'B') {
    if (!self.crossOriginIsolated) throw new Error('variant B needs COOP/COEP (crossOriginIsolated=false)');
    const cap = Number(q.get('ring') || 8192);
    const target = Number(q.get('target') || 1024);
    const ringSab = new SharedArrayBuffer(cap * 4);
    const idxSab = new SharedArrayBuffer(16);
    idx = new Int32Array(idxSab);
    Atomics.store(idx, 2, cost);
    Object.assign(opts.processorOptions, { ringSab, idxSab });
    worker = new Worker('worker.js');
    worker.onmessage = (e) => e.data.type === 'stats' ? onStats(e.data) : status(`worker ${e.data.type}`);
    worker.postMessage({ bytes, ringSab, idxSab, target });
    status(`B: ring ${cap} frames, target fill ${target} frames (${(target / ctx.sampleRate * 1e3).toFixed(1)} ms extra latency)`);
  }
  node = new AudioWorkletNode(ctx, 'dummy-core', opts);
  node.port.onmessage = (e) => {
    const m = e.data;
    if (m.type === 'stats') onStats(m);
    else if (m.type === 'hello') $('clock').textContent = m.clock;
    else status(`worklet ${m.type} ${m.msg || ''}`);
  };
  if (variant === 'A') node.port.postMessage({ type: 'wasm', bytes, cost }, [bytes]);
  node.connect(gain);
  await ctx.resume();
  status(`running, ctx.state=${ctx.state}, baseLatency=${(ctx.baseLatency * 1e3).toFixed(1)} ms, outputLatency=${((ctx.outputLatency || 0) * 1e3).toFixed(1)} ms`);
  if (q.get('auto')) autoSweep();
}
function status(s) { $('status').textContent = s; console.log(s); }
$('start').onclick = () => start().catch((e) => status('error: ' + e));

// Headless measurement: ?auto=1&sweep=1,4,8,16&secs=4 → POST /report
async function autoSweep() {
  const sweep = (q.get('sweep') || '1,2,4,8,16,32').split(',').map(Number);
  const secs = Number(q.get('secs') || 4);
  const res = [];
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  await sleep(1000);
  for (const c of sweep) {
    setCost(c);
    await sleep(500);
    const u0 = { ...totals }, t0 = ctx.currentTime;
    await sleep(secs * 1000);
    const who = variant === 'A' ? 'worklet' : 'worker';
    const w = windows.filter((x) => x.t >= t0 && x.who === who && x.cost === c);
    const mean = w.reduce((a, x) => a + x.mean * x.n, 0) / Math.max(1, w.reduce((a, x) => a + x.n, 0));
    res.push({ cost: c, mean, p99: Math.max(...w.map((x) => x.p99)), max: Math.max(...w.map((x) => x.max)),
      headroom: 128 / ctx.sampleRate * 1e3 / mean,
      underruns: totals.underruns - u0.underruns, overBudget: totals.overBudget - u0.overBudget, quanta: totals.quanta - u0.quanta });
  }
  const ps = ctx.playbackStats || ctx.playoutStats;
  const report = { variant, playbackStats: ps ? (ps.toJSON ? ps.toJSON() : String(ps)) : null, ua: navigator.userAgent, coi: self.crossOriginIsolated, clock: $('clock').textContent, results: res };
  await fetch('/report', { method: 'POST', body: JSON.stringify(report) });
  status('report sent');
}
if (q.get('auto')) start().catch((e) => fetch('/report', { method: 'POST', body: JSON.stringify({ variant, error: String(e) }) }));

// ---- SID loading path ----
function showSid(bytes, src) {
  const b = new Uint8Array(bytes);
  const magic = String.fromCharCode(...b.subarray(0, 4));
  const dv = new DataView(b.buffer, b.byteOffset);
  const str = (o) => new TextDecoder('latin1').decode(b.subarray(o, o + 32)).replace(/\0.*$/s, '');
  const ok = magic === 'PSID' || magic === 'RSID';
  $('sidinfo').textContent = `${src}: ${b.length} bytes, magic ${JSON.stringify(magic)} ${ok ? '✓' : '✗ not a SID file'}` +
    (ok && b.length >= 0x76 ? `\nversion ${dv.getUint16(4)}, dataOffset $${dv.getUint16(6).toString(16)}, songs ${dv.getUint16(14)}, start ${dv.getUint16(16)}` +
      `\nname "${str(0x16)}" author "${str(0x36)}" released "${str(0x56)}"` : '');
  // Next step in the real player: post bytes to the worklet/worker → SidFile::parse → Player::load.
}
$('sidfile').onchange = async (e) => e.target.files[0] && showSid(await e.target.files[0].arrayBuffer(), e.target.files[0].name);
$('sidfetch').onclick = async () => {
  try {
    const r = await fetch($('sidurl').value, { mode: 'cors' });
    showSid(await r.arrayBuffer(), $('sidurl').value);
  } catch (err) { $('sidinfo').textContent = `fetch failed (CORS/COEP?): ${err}`; }
};
addEventListener('dragover', (e) => { e.preventDefault(); document.body.classList.add('dragging'); });
addEventListener('dragleave', () => document.body.classList.remove('dragging'));
addEventListener('drop', async (e) => {
  e.preventDefault();
  document.body.classList.remove('dragging');
  const f = e.dataTransfer.files[0];
  if (f) showSid(await f.arrayBuffer(), f.name);
});

// ---- ROM cache (IndexedDB) ----
function db() {
  return new Promise((res, rej) => {
    const r = indexedDB.open('sidra-proto', 1);
    r.onupgradeneeded = () => r.result.createObjectStore('roms');
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
}
async function romOp(mode, fn) {
  const d = await db();
  return new Promise((res, rej) => {
    const tx = d.transaction('roms', mode);
    const out = fn(tx.objectStore('roms'));
    tx.oncomplete = () => res(out.result);
    tx.onerror = () => rej(tx.error);
  });
}
function classify(f, size) {
  const n = f.name.toLowerCase();
  if (size === 4096 || /char/.test(n)) return 'chargen';
  if (/kern/.test(n)) return 'kernal';
  if (/basic/.test(n)) return 'basic';
  return null;
}
async function listRoms() {
  const keys = await romOp('readonly', (s) => s.getAllKeys());
  const lines = [];
  for (const k of keys) {
    const v = await romOp('readonly', (s) => s.get(k));
    lines.push(`${k}: ${v.byteLength} bytes cached`);
  }
  $('rominfo').textContent = lines.join('\n') || 'no ROMs cached (real player would ask for KERNAL/BASIC/chargen here once)';
}
$('roms').onchange = async (e) => {
  for (const f of e.target.files) {
    const buf = await f.arrayBuffer();
    const kind = classify(f, buf.byteLength);
    if (kind) await romOp('readwrite', (s) => s.put(buf, kind));
  }
  listRoms();
};
$('romclear').onclick = async () => { await romOp('readwrite', (s) => s.clear()); listRoms(); };
listRoms();
