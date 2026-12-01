// ?mode=worklet|main&codes=1,3,...&secs=4&tag=name&auto=1 → POST /report (results/report-<tag>.json)
const q = new URLSearchParams(location.search);
const mode = q.get('mode') || 'worklet';
const tag = q.get('tag') || mode;
const codes = (q.get('codes') || '1,5,3,7,513,515').split(',').map(Number);
const secs = Number(q.get('secs') || 4);
const repsList = (q.get('reps') || '1').split(',').map(Number);
const BUDGET = 128 / 48000 * 1e3;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const log = (s) => { document.getElementById('log').textContent += s + '\n'; console.log(s); };
const report = (r) => fetch('/report', { method: 'POST', body: JSON.stringify({ variant: tag, mode, ua: navigator.userAgent, ...r }) });

async function runWorklet(bytes) {
  const ctx = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
  await ctx.audioWorklet.addModule('worklet.js');
  const node = new AudioWorkletNode(ctx, 'perf-core', { numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [2] });
  let stats = [], buildMs, clock;
  const ready = new Promise((res, rej) => {
    node.port.onmessage = (e) => {
      const m = e.data;
      if (m.type === 'stats') stats.push({ ...m, t: ctx.currentTime });
      else if (m.type === 'ready') { buildMs = m.buildMs; res(); }
      else if (m.type === 'hello') clock = m.clock;
      else if (m.type === 'error') rej(new Error(m.msg));
    };
  });
  node.port.postMessage({ type: 'wasm', bytes, code: codes[0] }, [bytes]);
  const g = new GainNode(ctx, { gain: 0.05 });
  node.connect(g).connect(ctx.destination);
  await ctx.resume();
  await ready;
  await sleep(1000);
  const ps = () => { const p = ctx.playbackStats || ctx.playoutStats; return p ? (p.toJSON ? p.toJSON() : p) : null; };
  const results = [];
  for (const code of codes) {
    for (const reps of repsList) {
      node.port.postMessage({ type: 'code', code, reps });
      await sleep(700);
      const t0 = ctx.currentTime, p0 = ps(), w0 = performance.now();
      const ob0 = stats.length ? stats[stats.length - 1].overBudget : 0;
      await sleep(secs * 1000);
      const w = stats.filter((x) => x.t > t0 + 0.05);
      const n = w.reduce((a, x) => a + x.n, 0), sum = w.reduce((a, x) => a + x.sum, 0);
      const mean = sum / Math.max(1, n) / reps;
      const p1 = ps();
      const audioSecs = ctx.currentTime - t0, wallSecs = (performance.now() - w0) / 1e3;
      const r = { code, reps, mean, headroom: BUDGET / mean, quanta: n, audioVsWall: audioSecs / wallSecs,
        underrunDelta: p0 && p1 && p1.underrunEvents != null ? p1.underrunEvents - p0.underrunEvents : null,
        overBudget: w.length ? w[w.length - 1].overBudget - ob0 : null };
      results.push(r);
      log(JSON.stringify(r));
      if (r.underrunDelta > 2 || r.overBudget > n / 100) break; // saturated: stop raising reps for this code
    }
  }
  return { clock, buildMs, playbackStats: ps(), results };
}

async function runMain(bytes) {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const e = instance.exports;
  let t0 = performance.now();
  const core = e.core_new(0x1234);
  const buildMs = performance.now() - t0;
  const buf = e.core_buf(128);
  const results = [];
  for (const code of codes) {
    e.core_set_cost(core, code);
    for (let i = 0; i < 187; i++) e.core_render(core, buf, 128);
    const n = Math.floor(secs * 48000 / 128);
    t0 = performance.now();
    for (let i = 0; i < n; i++) e.core_render(core, buf, 128);
    const wall = (performance.now() - t0) / 1e3;
    const mean = wall * 1e3 / n;
    results.push({ code, mean, headroom: BUDGET / mean });
    log(JSON.stringify(results.at(-1)));
    await sleep(50);
  }
  return { clock: 'performance.now (main thread)', buildMs, results };
}

async function start() {
  const bytes = await (await fetch('core.wasm')).arrayBuffer();
  try {
    await report(mode === 'main' ? await runMain(bytes) : await runWorklet(bytes));
  } catch (err) {
    await report({ error: String(err) });
  }
  log('report sent');
}
document.getElementById('start').onclick = start;
if (q.get('auto')) start();
