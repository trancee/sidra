// One processor for both variants.
// A: wasm instantiated here, render 128 frames per process() call.
// B: only copies from the SharedArrayBuffer ring filled by worker.js.
const BUDGET_MS = 128 / sampleRate * 1e3;

// AudioWorkletGlobalScope has no `performance` in most engines; fall back to Date.now() (1 ms resolution!).
const hasPerf = typeof performance !== 'undefined' && typeof performance.now === 'function';
const now = hasPerf ? () => performance.now() : () => Date.now();

class DummyProcessor extends AudioWorkletProcessor {
  constructor(opts) {
    super();
    const o = opts.processorOptions;
    this.mode = o.mode;
    this.times = new Float64Array(2048);
    this.n = 0;
    this.quanta = 0;
    this.underruns = 0;
    this.overBudget = 0;
    this.lastPost = currentFrame;
    if (this.mode === 'B') {
      this.ring = new Float32Array(o.ringSab);
      this.idx = new Int32Array(o.idxSab); // [0]=read frames, [1]=write frames, [2]=cost
      this.cap = this.ring.length;
    }
    this.port.onmessage = (ev) => this.onMessage(ev.data);
    this.port.postMessage({ type: 'hello', clock: (hasPerf ? 'performance.now' : 'Date.now (1 ms!)') + ` TextDecoder=${typeof TextDecoder} fetch=${typeof fetch}` });
  }

  async onMessage(m) {
    if (m.type === 'wasm') {
      try {
        // Async instantiate is allowed here; sync `new WebAssembly.Module` would also work in a worklet.
        const { instance } = await WebAssembly.instantiate(m.bytes, {});
        const e = instance.exports;
        this.core = e.core_new(0x1234);
        this.buf = e.core_buf(128);
        e.core_set_cost(this.core, m.cost | 0 || 1);
        this.ex = e;
        this.view = new Float32Array(e.memory.buffer, this.buf, 128);
        this.port.postMessage({ type: 'ready' });
      } catch (err) {
        this.port.postMessage({ type: 'error', msg: String(err) });
      }
    } else if (m.type === 'cost' && this.ex) {
      this.ex.core_set_cost(this.core, m.cost);
    }
  }

  process(_inputs, outputs) {
    const out = outputs[0];
    const ch0 = out[0];
    if (this.mode === 'A') {
      if (!this.ex) return true;
      const t0 = now();
      this.ex.core_render(this.core, this.buf, ch0.length);
      const dt = now() - t0;
      if (this.view.byteLength === 0) this.view = new Float32Array(this.ex.memory.buffer, this.buf, 128); // memory grew
      ch0.set(this.view);
      this.record(dt);
      if (dt > BUDGET_MS) this.overBudget++;
    } else {
      const t0 = now();
      const r = Atomics.load(this.idx, 0);
      const w = Atomics.load(this.idx, 1);
      if (((w - r) | 0) < ch0.length) {
        this.underruns++;
      } else {
        const off = r % this.cap; // cap is a multiple of 128, so a quantum never wraps
        ch0.set(this.ring.subarray(off, off + ch0.length));
        Atomics.store(this.idx, 0, (r + ch0.length) | 0);
        Atomics.notify(this.idx, 0);
      }
      this.record(now() - t0);
    }
    for (let c = 1; c < out.length; c++) out[c].set(ch0);
    this.quanta++;
    if (currentFrame - this.lastPost >= sampleRate / 2) this.post();
    return true;
  }

  record(dt) {
    if (this.n < this.times.length) this.times[this.n++] = dt;
  }

  post() {
    this.lastPost = currentFrame;
    const t = this.times.subarray(0, this.n).sort();
    let s = 0;
    for (let i = 0; i < t.length; i++) s += t[i];
    const r = this.mode === 'B' ? Atomics.load(this.idx, 0) : 0;
    const w = this.mode === 'B' ? Atomics.load(this.idx, 1) : 0;
    this.port.postMessage({
      type: 'stats', who: 'worklet', n: t.length,
      mean: s / Math.max(1, t.length), p99: t[Math.floor(t.length * 0.99)] ?? 0, max: t[t.length - 1] ?? 0,
      quanta: this.quanta, underruns: this.underruns, overBudget: this.overBudget, fill: (w - r) | 0,
    });
    this.n = 0;
  }
}
registerProcessor('dummy-core', DummyProcessor);
