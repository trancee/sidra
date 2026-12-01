// Variant A (issue 15 decision): wasm instantiated inside the AudioWorkletProcessor, 128-frame quanta.
const BUDGET_MS = 128 / sampleRate * 1e3;
const hasPerf = typeof performance !== 'undefined' && typeof performance.now === 'function';
const now = hasPerf ? () => performance.now() : () => Date.now(); // Date.now: 1 ms resolution, mean is still unbiased

class PerfProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.times = new Float64Array(4096);
    this.n = 0;
    this.quanta = 0;
    this.overBudget = 0;
    this.reps = 1;
    this.lastPost = currentFrame;
    this.port.onmessage = (ev) => this.onMessage(ev.data);
    this.port.postMessage({ type: 'hello', clock: hasPerf ? 'performance.now' : 'Date.now (1 ms)' });
  }
  async onMessage(m) {
    if (m.type === 'wasm') {
      try {
        const { instance } = await WebAssembly.instantiate(m.bytes, {});
        const e = instance.exports;
        const t0 = Date.now();
        this.core = e.core_new(0x1234);
        const buildMs = Date.now() - t0;
        this.buf = e.core_buf(128);
        e.core_set_cost(this.core, m.code | 0 || 1);
        this.ex = e;
        this.view = new Float32Array(e.memory.buffer, this.buf, 128);
        this.port.postMessage({ type: 'ready', buildMs });
      } catch (err) {
        this.port.postMessage({ type: 'error', msg: String(err) });
      }
    } else if (m.type === 'code' && this.ex) {
      this.ex.core_set_cost(this.core, m.code);
      this.reps = m.reps || 1;
      this.n = 0;
    }
  }
  process(_inputs, outputs) {
    const out = outputs[0];
    const ch0 = out[0];
    if (!this.ex) return true;
    const t0 = now();
    // reps > 1: extra renders load the thread to find the saturation point (headroom ≈ max reps without underruns)
    for (let r = 0; r < this.reps; r++) this.ex.core_render(this.core, this.buf, ch0.length);
    const dt = now() - t0;
    if (this.view.byteLength === 0) this.view = new Float32Array(this.ex.memory.buffer, this.buf, 128);
    ch0.set(this.view);
    for (let c = 1; c < out.length; c++) out[c].set(ch0);
    if (this.n < this.times.length) this.times[this.n++] = dt;
    if (dt > BUDGET_MS) this.overBudget++;
    this.quanta++;
    if (currentFrame - this.lastPost >= sampleRate / 2) this.post();
    return true;
  }
  post() {
    this.lastPost = currentFrame;
    const t = this.times.subarray(0, this.n);
    let s = 0;
    for (let i = 0; i < t.length; i++) s += t[i];
    this.port.postMessage({ type: 'stats', n: t.length, sum: s, quanta: this.quanta, overBudget: this.overBudget });
    this.n = 0;
  }
}
registerProcessor('perf-core', PerfProcessor);
