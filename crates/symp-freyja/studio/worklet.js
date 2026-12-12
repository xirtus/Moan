// SPDX-License-Identifier: GPL-3.0-or-later
// SYMP Freyja AudioWorklet: runs the Rust engine (freyja_rt.wasm, faithful Odin 2 port) on the audio thread.
class FreyjaProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.ex = null;
    this.queue = [];
    this.tick = 0;
    this.peak = 0;
    this.enc = null;
    this.port.onmessage = (e) => this.handle(e.data);
  }
  str(s) {
    const e = this.ex;
    const n = s.length;
    const p = e.fr_io(n);
    const b = new Uint8Array(e.memory.buffer, p, n);
    for (let i = 0; i < n; i++) b[i] = s.charCodeAt(i) & 0x7f;
  }
  handle(m) {
    if (m.t === 'init') {
      WebAssembly.instantiate(m.wasm, {}).then((r) => {
        this.ex = r.instance.exports;
        this.ex.fr_init(sampleRate);
        for (const q of this.queue) this.handle(q);
        this.queue = [];
        this.port.postMessage({ t: 'ready' });
      });
      return;
    }
    if (!this.ex) { this.queue.push(m); return; }
    const e = this.ex;
    switch (m.t) {
      case 'on': e.fr_note_on(m.n, m.v); break;
      case 'off': e.fr_note_off(m.n); break;
      case 'p': this.str(m.id); e.fr_set(m.v); break;
      case 'pre': e.fr_load_preset(m.i); break;
      case 'odin': {
        const p = e.fr_io(m.bytes.length);
        new Uint8Array(e.memory.buffer, p, m.bytes.length).set(m.bytes);
        e.fr_load_odin();
        break;
      }
      case 'mw': e.fr_modwheel(m.v); break;
      case 'bend': e.fr_bend(m.v); break;
      case 'at': e.fr_aftertouch(m.v); break;
      case 'sus': e.fr_sustain(m.v); break;
      case 'panic': e.fr_panic(); break;
    }
  }
  process(_in, outputs) {
    const out = outputs[0];
    const l = out[0], r = out[1] || out[0];
    if (!this.ex) { l.fill(0); r.fill(0); return true; }
    const e = this.ex;
    const n = l.length;
    e.fr_render(n);
    l.set(new Float32Array(e.memory.buffer, e.fr_out_l(), n));
    if (out[1]) r.set(new Float32Array(e.memory.buffer, e.fr_out_r(), n));
    for (let i = 0; i < n; i++) { const a = Math.abs(l[i]); if (a > this.peak) this.peak = a; }
    if (++this.tick % 8 === 0) {
      this.port.postMessage({ t: 'st', peak: this.peak, voices: e.fr_active_voices(), arp: e.fr_arp_step() });
      this.peak = 0;
    }
    return true;
  }
}
registerProcessor('freyja', FreyjaProcessor);
