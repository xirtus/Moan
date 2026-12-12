// SPDX-License-Identifier: GPL-3.0-or-later
// SYMP Riptide Studio: AudioWorklet that runs the Riptide engine (riptide_rt.wasm, no imports).
// The page sends engine calls as {fn, args}; the worklet answers with telemetry for the scope
// and meters roughly 60 times a second.

const SCOPE_LEN = 1024;

class RiptideProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const bytes = options.processorOptions.wasm;
    const mod = new WebAssembly.Module(bytes);
    this.e = new WebAssembly.Instance(mod, {}).exports;
    this.e.rt_init(sampleRate);
    this.scope = new Float32Array(SCOPE_LEN);
    this.scopePos = 0;
    this.blocks = 0;
    this.port.onmessage = (ev) => {
      const m = ev.data;
      if (Array.isArray(m)) {
        for (const c of m) this.call(c);
      } else {
        this.call(m);
      }
    };
  }

  call(c) {
    const f = this.e[c.fn];
    if (typeof f === 'function') f(...(c.args || []));
  }

  process(_inputs, outputs) {
    const out = outputs[0];
    const n = out[0].length;
    this.e.rt_process(n);
    const mem = this.e.memory.buffer;
    const l = new Float32Array(mem, this.e.rt_out_l(), n);
    const r = new Float32Array(mem, this.e.rt_out_r(), n);
    out[0].set(l);
    if (out[1]) out[1].set(r);
    for (let i = 0; i < n; i++) {
      this.scope[this.scopePos] = 0.5 * (l[i] + r[i]);
      this.scopePos = (this.scopePos + 1) % SCOPE_LEN;
    }
    if (++this.blocks % 6 === 0) {
      const t = new Float32Array(mem, this.e.rt_telemetry(), 16).slice();
      const s = new Float32Array(SCOPE_LEN);
      s.set(this.scope.subarray(this.scopePos));
      s.set(this.scope.subarray(0, this.scopePos), SCOPE_LEN - this.scopePos);
      this.port.postMessage({ telem: t, scope: s }, [t.buffer, s.buffer]);
    }
    return true;
  }
}

registerProcessor('riptide-processor', RiptideProcessor);
