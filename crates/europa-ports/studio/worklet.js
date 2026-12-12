// SPDX-License-Identifier: GPL-3.0-or-later
// Loop Rack studio audio thread: owns the Rust engine (europa_web.wasm) and talks to the page.
class EuropaRack extends AudioWorkletProcessor {
  constructor(opts) {
    super();
    this.ex = null;
    this.tick = 0;
    this.port.onmessage = (e) => { try { this.onMsg(e.data); } catch (err) { this.port.postMessage({ op: 'error', op2: e.data && e.data.op, msg: String(err && err.stack || err) }); } };
  }
  mem() { return this.ex.memory.buffer; }
  json() {
    const n = this.ex.ep_result_len();
    const p = this.ex.ep_result_ptr();
    // No TextDecoder in the audio thread: hand raw UTF-8 bytes to the page, which parses them.
    return new Uint8Array(this.mem(), p, n).slice();
  }
  bytes(u8) {
    const p = this.ex.ep_alloc(u8.length);
    new Uint8Array(this.mem(), p, u8.length).set(u8);
    return p;
  }
  str(s) { const u = Uint8Array.from(s, (c) => c.charCodeAt(0) & 0x7f); return [this.bytes(u), u.length]; }
  onMsg(m) {
    const ex = this.ex;
    switch (m.op) {
      case 'init': {
        this.ex = new WebAssembly.Instance(m.module, {}).exports;
        this.ex.ep_init(sampleRate);
        this.port.postMessage({ op: 'ready', sampleRate });
        break;
      }
      case 'load': {
        const u8 = new Uint8Array(m.bytes);
        const p = this.bytes(u8);
        ex.ep_load(p, u8.length);
        ex.ep_free(p, u8.length);
        const r = this.json();
        ex.ep_describe();
        this.port.postMessage({ op: 'patch', req: m.req, report: r, patch: this.json() });
        break;
      }
      case 'clear': ex.ep_clear(); ex.ep_describe(); this.port.postMessage({ op: 'patch', req: m.req, report: { ok: true }, patch: this.json() }); break;
      case 'param': ex.ep_set_param(m.slot, m.i, m.v); break;
      case 'macro': ex.ep_host_param(m.i, m.v); break;
      case 'bypass': ex.ep_set_bypass(m.slot, m.b ? 1 : 0); break;
      case 'midi': ex.ep_midi(m.d[0], m.d[1] || 0, m.d[2] || 0); break;
      case 'transport': ex.ep_transport(m.playing ? 1 : 0, m.bpm); break;
      case 'reset': ex.ep_reset_module(m.slot); break;
      case 'move': ex.ep_move_module(m.slot, m.x, m.row); break;
      case 'add': {
        const [p, n] = this.str(m.spec);
        const slot = ex.ep_add_module(p, n, m.x, m.row);
        ex.ep_free(p, n);
        ex.ep_describe();
        this.port.postMessage({ op: 'patch', req: m.req, report: { ok: slot >= 0 }, patch: this.json() });
        break;
      }
      case 'remove': ex.ep_remove_module(m.slot); ex.ep_describe(); this.port.postMessage({ op: 'patch', req: m.req, report: { ok: true }, patch: this.json() }); break;
      case 'cable': {
        const [p, n] = this.str(m.color);
        const id = ex.ep_add_cable(m.out[0], m.out[1], m.in[0], m.in[1], p, n);
        ex.ep_free(p, n);
        ex.ep_describe();
        this.port.postMessage({ op: 'patch', req: m.req, report: { ok: id >= 0 }, patch: this.json() });
        break;
      }
      case 'uncable': ex.ep_remove_cable(m.id); ex.ep_describe(); this.port.postMessage({ op: 'patch', req: m.req, report: { ok: true }, patch: this.json() }); break;
    }
  }
  process(inputs, outputs) {
    const ex = this.ex;
    const out = outputs[0];
    if (!ex) return true;
    const p = ex.ep_process();
    const buf = new Float32Array(this.mem(), p, 256);
    const L = out[0], R = out[1] || out[0];
    for (let k = 0; k < 128; k++) { L[k] = buf[2 * k]; R[k] = buf[2 * k + 1]; }
    // Live state for the panels at ~40 Hz.
    if (++this.tick >= 9) {
      this.tick = 0;
      const sp = ex.ep_snapshot();
      const n = ex.ep_snapshot_len();
      const snap = new Float32Array(this.mem(), sp, n).slice();
      let peak = 0;
      for (let k = 0; k < 256; k++) peak = Math.max(peak, Math.abs(buf[k]));
      this.port.postMessage({ op: 'snap', snap, peak }, [snap.buffer]);
    }
    return true;
  }
}
registerProcessor('europarack', EuropaRack);
