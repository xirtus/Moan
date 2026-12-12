// SPDX-License-Identifier: GPL-3.0-or-later
// SYMP HexaFM AudioWorklet: runs the Rust engine (hexafm_rt.wasm) on the audio thread.
class HexaFmProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.ex = null;
    this.queue = [];
    this.tick = 0;
    this.port.onmessage = (e) => this.handle(e.data);
  }
  handle(m) {
    if (m.t === 'init') {
      WebAssembly.instantiate(m.wasm, {}).then((r) => {
        this.ex = r.instance.exports;
        this.ex.hx_init(sampleRate);
        for (const q of this.queue) this.handle(q);
        this.queue = [];
        this.port.postMessage({ t: 'ready' });
      });
      return;
    }
    if (!this.ex) { this.queue.push(m); return; }
    const e = this.ex;
    switch (m.t) {
      case 'on': e.hx_note_on(m.n, m.v); break;
      case 'off': e.hx_note_off(m.n); break;
      case 'p': e.hx_set_param(m.id, m.v); break;
      case 'pre': e.hx_load_preset(m.i); break;
      case 'cc': e.hx_cc(m.c, m.v); break;
      case 'bend': e.hx_bend(m.v); break;
      case 'at': e.hx_aftertouch(m.v); break;
      case 'panic': e.hx_panic(); break;
      case 'syx': {
        const p = e.hx_io(m.bytes.length);
        new Uint8Array(e.memory.buffer, p, m.bytes.length).set(m.bytes);
        e.hx_load_syx();
        break;
      }
      case 'uv': e.hx_user_voice(m.i); break;
      case 'name': {
        const p = e.hx_io(10);
        new Uint8Array(e.memory.buffer, p, 10).set(m.bytes);
        e.hx_set_name();
        break;
      }
    }
  }
  process(_in, outputs) {
    const out = outputs[0];
    const l = out[0];
    if (!this.ex) { l.fill(0); if (out[1]) out[1].fill(0); return true; }
    const e = this.ex;
    e.hx_render(l.length);
    l.set(new Float32Array(e.memory.buffer, e.hx_out(), l.length));
    if (out[1]) out[1].set(l);
    if (++this.tick % 8 === 0) {
      const s = new Int32Array(e.memory.buffer, e.hx_status(), 14);
      this.port.postMessage({ t: 'st', s: Array.from(s), peak: e.hx_peak() });
    }
    return true;
  }
}
registerProcessor('hexafm', HexaFmProcessor);
