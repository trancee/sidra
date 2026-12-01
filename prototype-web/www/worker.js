// Variant B producer: renders 128-frame chunks into the SAB ring, sleeps with Atomics.wait.
onmessage = async (ev) => {
  const { bytes, ringSab, idxSab, target } = ev.data;
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const e = instance.exports;
  const core = e.core_new(0x1234);
  const buf = e.core_buf(128);
  let view = new Float32Array(e.memory.buffer, buf, 128);
  const ring = new Float32Array(ringSab);
  const idx = new Int32Array(idxSab);
  const cap = ring.length;
  const times = new Float64Array(4096);
  let n = 0, cost = 0, last = performance.now();
  postMessage({ type: 'ready' });
  for (;;) {
    const c = Atomics.load(idx, 2) || 1;
    if (c !== cost) { cost = c; e.core_set_cost(core, cost); }
    let r = Atomics.load(idx, 0);
    let w = Atomics.load(idx, 1);
    while (((w - r) | 0) + 128 <= Math.min(target, cap)) {
      const t0 = performance.now();
      e.core_render(core, buf, 128);
      const dt = performance.now() - t0;
      if (view.byteLength === 0) view = new Float32Array(e.memory.buffer, buf, 128);
      ring.set(view, w % cap);
      w = (w + 128) | 0;
      Atomics.store(idx, 1, w);
      if (n < times.length) times[n++] = dt;
      r = Atomics.load(idx, 0);
      if (performance.now() - last > 500) break; // still post stats when falling behind
    }
    const t = performance.now();
    if (t - last > 500) {
      last = t;
      const s = times.subarray(0, n).sort();
      let sum = 0;
      for (let i = 0; i < n; i++) sum += s[i];
      postMessage({ type: 'stats', who: 'worker', n, mean: sum / Math.max(1, n), p99: s[Math.floor(n * 0.99)] ?? 0, max: s[n - 1] ?? 0 });
      n = 0;
    }
    Atomics.wait(idx, 0, r, 5); // wake when the worklet consumes, or after 5 ms
  }
};
