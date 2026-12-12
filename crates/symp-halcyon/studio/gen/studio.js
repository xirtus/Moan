"use strict";
// SYMP Halcyon Studio: interactive faceplate driving the Rust engine (WebAssembly) in an AudioWorklet.
const $ = (s) => document.querySelector(s);
const $$ = (s) => Array.from(document.querySelectorAll(s));
const wasmBytes = Uint8Array.from(atob(WASM_B64), (c) => c.charCodeAt(0));
const wasmMod = new WebAssembly.Module(wasmBytes);
const M = new WebAssembly.Instance(wasmMod, {}).exports; // UI-side twin (params, presets, meta)
M.hc_init(48000);
const N = M.hc_num_params();
const dec = new TextDecoder();
let meta = null;
function readMeta() {
  const p = M.hc_meta(), n = M.hc_text_len();
  meta = JSON.parse(dec.decode(new Uint8Array(M.memory.buffer, p, n)));
}
readMeta();
const P = new Float32Array(N);
function pullParams() { P.set(new Float32Array(M.memory.buffer, M.hc_params(), N)); }
pullParams();

// ---------------------------------------------------------------- audio
let ctx = null, node = null, levels = new Float32Array(6);
const WORKLET = `
class HalcyonProc extends AudioWorkletProcessor {
  constructor(o) {
    super();
    this.x = new WebAssembly.Instance(new WebAssembly.Module(o.processorOptions.wasm), {}).exports;
    this.x.hc_init(sampleRate);
    this.k = 0;
    this.port.onmessage = (e) => this.msg(e.data);
  }
  msg(d) {
    const x = this.x;
    switch (d.t) {
      case 'on': x.hc_note_on(d.n, d.v); break;
      case 'off': x.hc_note_off(d.n); break;
      case 'p': x.hc_set_param(d.id, d.v); break;
      case 'all': for (let i = 0; i < d.v.length; i++) x.hc_set_param(i, d.v[i]); break;
      case 'preset': x.hc_load_preset(d.i); break;
      case 'bend': x.hc_bend(d.v); break;
      case 'cc': x.hc_cc(d.cc, d.v); break;
      case 'press': x.hc_pressure(d.v); break;
      case 'import': { const b = new Uint8Array(d.bytes); const p = x.hc_in_buf(b.length); new Uint8Array(x.memory.buffer, p, b.length).set(b); x.hc_import(); break; }
    }
  }
  process(_i, outs) {
    const o = outs[0], n = o[0].length, x = this.x;
    x.hc_process(n);
    o[0].set(new Float32Array(x.memory.buffer, x.hc_out_l(), n));
    if (o[1]) o[1].set(new Float32Array(x.memory.buffer, x.hc_out_r(), n));
    if (++this.k % 8 === 0) this.port.postMessage(new Float32Array(x.memory.buffer, x.hc_levels(), 6).slice());
    return true;
  }
}
registerProcessor('halcyon', HalcyonProc);`;
const pendingImports = [];
async function startAudio() {
  if (ctx) { if (ctx.state !== 'running') ctx.resume(); return; }
  ctx = new AudioContext({ latencyHint: 'interactive' });
  // blob: URLs are refused from file:// pages, data: URLs work everywhere
  try {
    await ctx.audioWorklet.addModule(URL.createObjectURL(new Blob([WORKLET], { type: 'application/javascript' })));
  } catch (_) {
    await ctx.audioWorklet.addModule('data:application/javascript;base64,' + btoa(WORKLET));
  }
  node = new AudioWorkletNode(ctx, 'halcyon', { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { wasm: wasmBytes.buffer.slice(0) } });
  node.port.onmessage = (e) => { levels = e.data; };
  node.connect(ctx.destination);
  for (const b of pendingImports) node.port.postMessage({ t: 'import', bytes: b });
  node.port.postMessage({ t: 'all', v: Array.from(P) });
  $('#start').style.display = 'none';
}
function send(m) { if (node) node.port.postMessage(m); }
window.addEventListener('pointerdown', startAudio, { capture: true });
window.addEventListener('keydown', startAudio, { capture: true });

// ---------------------------------------------------------------- params & formatting
const spec = (id) => meta.params[id];
const norm = (id, v) => (v - spec(id).min) / (spec(id).max - spec(id).min);
const denorm = (id, n) => { const s = spec(id); let v = s.min + n * (s.max - s.min); return s.stepped ? Math.round(v) : v; };
const MODES = ['−ENV 2', 'ENV 2', '−ENV 1', 'ENV 1'];
function fmt(id, v) {
  switch (id) {
    case 2: case 8: return (v > 0 ? '+' : '') + Math.round(v) + ' st';
    case 9: return (v > 0 ? '+' : '') + Math.round(v) + ' ct';
    case 13: case 18: case 26: return MODES[Math.round(v)];
    case 20: { const hz = 20 * Math.pow(2, v / 127 * 10); return hz >= 1000 ? (hz / 1000).toFixed(1) + ' kHz' : Math.round(hz) + ' Hz'; }
    case 21: return Math.round(v / 1.27) + '%';
    default: return String(Math.round(v));
  }
}
function setParam(id, v, fromUser = true) {
  const s = spec(id);
  v = Math.min(s.max, Math.max(s.min, v));
  if (s.stepped) v = Math.round(v);
  M.hc_set_param(id, v);
  P[id] = v;
  if (fromUser) send({ t: 'p', id, v });
  render(id);
}

// ---------------------------------------------------------------- render controls
function render(id) {
  const v = P[id], n = norm(id, v);
  for (const k of $$(`.knob[data-p="${id}"]`)) {
    const cx = k.dataset.cx, cy = k.dataset.cy, ang = -135 + 270 * n;
    for (const r of k.querySelectorAll('.rot')) r.setAttribute('transform', `rotate(${ang.toFixed(1)} ${cx} ${cy})`);
  }
  for (const t of $$(`.kv[data-p="${id}"]`)) t.textContent = fmt(id, v);
  for (const f of $$(`.fader[data-p="${id}"]`)) {
    const h = +f.dataset.h;
    f.querySelector('.cap').setAttribute('transform', `translate(0 ${(-n * h).toFixed(1)})`);
  }
  for (const b of $$(`.btn[data-p="${id}"]`)) {
    const on = Math.round(v) === +b.dataset.v, led = b.querySelector('.led');
    led.setAttribute('fill', on ? led.dataset.on : led.dataset.off);
    led.setAttribute('filter', on ? 'url(#glow)' : '');
    b.querySelector('.face').setAttribute('fill', on ? 'url(#btnon)' : 'url(#btn)');
  }
  if (id === 44) $('#vmode').textContent = ['POLY', 'UNISON', 'SOLO'][Math.round(v)];
  if (id === 30) $('#chlbl').textContent = ['CHORUS  OFF', 'CHORUS  I', 'CHORUS  II'][Math.round(v)];
  if (id === 7) $('#d2lbl').textContent = ['DCO 2', 'DCO 2 · SYNC', 'DCO 2 · SYNC 2', 'DCO 2 · X-MOD'][Math.round(v)];
  if (id >= 34 && id <= 43) drawEnvs();
}
function renderAll() { for (let i = 0; i < N; i++) render(i); }

// envelope outline above the faders
function envPath(a, d, s, r, x0, x1, ytop, ybot) {
  const W = x1 - x0, ta = 0.06 + a / 127 * 0.3, td = 0.06 + d / 127 * 0.3, tr = 0.06 + r / 127 * 0.3, hold = 0.2;
  const tot = ta + td + hold + tr, k = W / tot, ys = ybot - (ybot - ytop) * s / 127;
  let x = x0, out = `M${x},${ybot}`;
  x += ta * k; out += ` L${x.toFixed(1)},${ytop}`;
  x += td * k; out += ` Q${(x - td * k * 0.7).toFixed(1)},${ys.toFixed(1)} ${x.toFixed(1)},${ys.toFixed(1)}`;
  x += hold * k; out += ` L${x.toFixed(1)},${ys.toFixed(1)}`;
  x += tr * k; out += ` Q${(x - tr * k * 0.7).toFixed(1)},${ybot} ${x.toFixed(1)},${ybot}`;
  return out;
}
function drawEnvs() {
  const SY = 346;
  $('#env1shape').setAttribute('d', envPath(P[34], P[35], P[36], P[37], 1128, 1290, SY + 62, SY + 88));
  $('#env2shape').setAttribute('d', envPath(P[39], P[40], P[41], P[42], 1334, 1496, SY + 62, SY + 88));
}

// ---------------------------------------------------------------- interaction
const svg = $('#panel');
function svgPt(e) { const p = svg.createSVGPoint(); p.x = e.clientX; p.y = e.clientY; return p.matrixTransform(svg.getScreenCTM().inverse()); }
let drag = null;
for (const k of $$('.knob')) {
  const id = +k.dataset.p;
  k.addEventListener('pointerdown', (e) => { e.preventDefault(); k.setPointerCapture(e.pointerId); drag = { id, y: e.clientY, n: norm(id, P[id]), fine: e.shiftKey }; });
  k.addEventListener('pointermove', (e) => {
    if (!drag || drag.id !== id) return;
    const sens = (e.shiftKey ? 0.0012 : 0.005) * (spec(id).stepped ? 0.6 : 1);
    const n = Math.min(1, Math.max(0, drag.n + (drag.y - e.clientY) * sens));
    setParam(id, denorm(id, n));
  });
  k.addEventListener('pointerup', () => { drag = null; });
  k.addEventListener('dblclick', () => setParam(id, spec(id).def));
  k.addEventListener('wheel', (e) => { e.preventDefault(); const s = spec(id); const step = s.stepped ? 1 : (s.max - s.min) / 127; setParam(id, P[id] - Math.sign(e.deltaY) * step); }, { passive: false });
}
for (const f of $$('.fader')) {
  const id = +f.dataset.p, top = +f.dataset.top, h = +f.dataset.h;
  const set = (e) => { const y = svgPt(e).y; setParam(id, denorm(id, Math.min(1, Math.max(0, (top + h - y) / h)))); };
  f.addEventListener('pointerdown', (e) => { e.preventDefault(); f.setPointerCapture(e.pointerId); f._d = true; set(e); });
  f.addEventListener('pointermove', (e) => { if (f._d) set(e); });
  f.addEventListener('pointerup', () => { f._d = false; });
  f.addEventListener('dblclick', () => setParam(id, spec(id).def));
}
for (const b of $$('.btn[data-p]')) b.addEventListener('click', () => setParam(+b.dataset.p, +b.dataset.v));

// presets
let preset = 0, statusTimer = 0;
function status(t) { $('#status').textContent = t; clearTimeout(statusTimer); statusTimer = setTimeout(() => { $('#status').textContent = ''; }, 2500); }
function loadPreset(i) {
  const n = meta.presets.length;
  preset = ((i % n) + n) % n;
  M.hc_load_preset(preset);
  pullParams();
  send({ t: 'preset', i: preset });
  const bank = preset < 16 ? 'A' : 'U';
  const num = preset < 16 ? preset + 1 : preset - 15;
  $('#pnum').textContent = `${bank}-${String(num).padStart(2, '0')}`;
  $('#pname').textContent = (meta.presets[preset] || '').toUpperCase();
  renderAll();
}
$('#pprev').addEventListener('click', () => loadPreset(preset - 1));
$('#pnext').addEventListener('click', () => loadPreset(preset + 1));
$('#pdisp').addEventListener('wheel', (e) => { e.preventDefault(); loadPreset(preset + Math.sign(e.deltaY)); }, { passive: false });

// SysEx import
$('#load').addEventListener('click', () => $('#file').click());
$('#file').addEventListener('change', async (e) => {
  const before = meta.presets.length;
  for (const f of e.target.files) {
    const bytes = new Uint8Array(await f.arrayBuffer());
    const p = M.hc_in_buf(bytes.length);
    new Uint8Array(M.memory.buffer, p, bytes.length).set(bytes);
    M.hc_import();
    if (node) node.port.postMessage({ t: 'import', bytes: bytes.buffer.slice(0) }); else pendingImports.push(bytes.buffer.slice(0));
  }
  readMeta();
  const added = meta.presets.length - before;
  status(added ? `${added} TONES LOADED` : 'NO TONES FOUND');
  if (added) loadPreset(before);
  e.target.value = '';
});

// ---------------------------------------------------------------- notes
const held = new Set();
function lit(n, on) {
  const k = document.querySelector(`.key[data-note="${n}"]`);
  if (!k) return;
  k.querySelector('.lit').setAttribute('opacity', on ? 0.16 : 0);
  k.querySelector('.lit2').setAttribute('opacity', on ? 1 : 0);
}
function noteOn(n, v = 0.8) { if (held.has(n)) return; held.add(n); lit(n, true); send({ t: 'on', n, v }); }
function noteOff(n) { if (!held.has(n)) return; held.delete(n); lit(n, false); send({ t: 'off', n }); }
let mouseNote = null;
for (const k of $$('.key')) {
  const n = +k.dataset.note;
  k.addEventListener('pointerdown', (e) => {
    e.preventDefault(); k.releasePointerCapture?.(e.pointerId);
    const r = k.getBoundingClientRect(), vel = 0.35 + 0.65 * Math.min(1, (e.clientY - r.top) / r.height);
    mouseNote = n; noteOn(n, vel);
  });
  k.addEventListener('pointerenter', (e) => { if (mouseNote !== null && e.buttons) { noteOff(mouseNote); mouseNote = n; noteOn(n, 0.75); } });
}
window.addEventListener('pointerup', () => { if (mouseNote !== null) { noteOff(mouseNote); mouseNote = null; } });

const KEYMAP = 'awsedftgyhujkolp;\'';
let octave = 0;
window.addEventListener('keydown', (e) => {
  if (e.repeat || e.metaKey || e.ctrlKey) return;
  const k = e.key.toLowerCase();
  if (k === 'z') { octave = Math.max(-3, octave - 1); status(`OCTAVE ${octave >= 0 ? '+' : ''}${octave}`); return; }
  if (k === 'x') { octave = Math.min(3, octave + 1); status(`OCTAVE ${octave >= 0 ? '+' : ''}${octave}`); return; }
  if (e.key === 'ArrowRight') return loadPreset(preset + 1);
  if (e.key === 'ArrowLeft') return loadPreset(preset - 1);
  const i = KEYMAP.indexOf(k);
  if (i >= 0) noteOn(60 + octave * 12 + i, 0.8);
});
window.addEventListener('keyup', (e) => {
  const i = KEYMAP.indexOf(e.key.toLowerCase());
  if (i >= 0) for (const o of [-3, -2, -1, 0, 1, 2, 3]) noteOff(60 + o * 12 + i);
});

// wheels
const KY = 812, KH = 140;
const wheel = { bend: 0.5, mod: 0 };
function drawWheels() {
  for (const w of ['bend', 'mod']) $(`#${w}ind`).setAttribute('y', (KY + 16 + (KH - 32) * (1 - wheel[w]) - 2).toFixed(1));
}
for (const w of ['bend', 'mod']) {
  const g = $(`#${w}wheel`);
  const set = (e) => {
    const y = svgPt(e).y; wheel[w] = Math.min(1, Math.max(0, (KY + KH - 16 - y) / (KH - 32)));
    if (w === 'bend') send({ t: 'bend', v: (wheel.bend - 0.5) * 4 }); else send({ t: 'cc', cc: 1, v: wheel.mod });
    drawWheels();
  };
  g.addEventListener('pointerdown', (e) => { e.preventDefault(); g.setPointerCapture(e.pointerId); g._d = true; set(e); });
  g.addEventListener('pointermove', (e) => { if (g._d) set(e); });
  g.addEventListener('pointerup', () => { g._d = false; if (w === 'bend') { wheel.bend = 0.5; send({ t: 'bend', v: 0 }); drawWheels(); } });
}

// Web MIDI
if (navigator.requestMIDIAccess) {
  navigator.requestMIDIAccess().then((acc) => {
    const hook = (inp) => { inp.onmidimessage = (m) => {
      const [s, d1, d2] = m.data, t = s & 0xf0;
      startAudio();
      if (t === 0x90 && d2 > 0) noteOn(d1, d2 / 127);
      else if (t === 0x80 || (t === 0x90 && d2 === 0)) noteOff(d1);
      else if (t === 0xe0) { const v = ((d2 << 7) | d1) / 16383; wheel.bend = v; drawWheels(); send({ t: 'bend', v: (v - 0.5) * 4 }); }
      else if (t === 0xb0) { if (d1 === 1) { wheel.mod = d2 / 127; drawWheels(); } send({ t: 'cc', cc: d1, v: d2 / 127 }); }
      else if (t === 0xd0) send({ t: 'press', v: d1 / 127 });
    }; };
    acc.inputs.forEach(hook);
    acc.onstatechange = () => acc.inputs.forEach(hook);
  }).catch(() => {});
}

// ---------------------------------------------------------------- VFD display
const X0 = 112, X1 = 1228, NPTS = 560;
let rng = 12345;
const rnd = () => ((rng = (rng * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff) * 2 - 1;
function osc(wave, ph) {
  ph -= Math.floor(ph);
  switch (wave) {
    case 0: return rnd() * 0.8;
    case 1: return ph < 0.5 ? 0.8 : -0.8;
    case 2: return ph < 0.22 ? 0.8 : -0.8;
    default: return 0.8 - 1.6 * ph;
  }
}
function drawWaves(t) {
  const lvl = Math.max(...levels);
  const playing = lvl > 0.01;
  const cyc1base = [2, 4, 8, 16][Math.round(P[0])] * Math.pow(2, P[2] / 12) * 1.1;
  const cyc2base = [2, 4, 8, 16][Math.round(P[5])] * Math.pow(2, (P[8] + P[9] / 100) / 12) * 1.1;
  const lfoAmt = (P[3] + P[10]) / 254 * 0.04 * Math.sin(t * 0.001 * (0.3 + P[33] / 20));
  const xmod = Math.round(P[7]);
  // simple visual low-pass to echo the cutoff knob
  const cut = Math.min(0.95, 0.05 + Math.pow(P[20] / 127, 1.6));
  const amp = (0.38 + 0.62 * Math.min(1, lvl * 1.4));
  const drift = t * 0.00004 * (playing ? 1 : 0.25);
  const chorus = Math.round(P[30]);
  const build = (k, ghost) => {
    let s = '', y = 0, ph1 = drift, ph2 = drift * 1.003 + (ghost ? 0.012 * Math.sin(t * 0.0013 * (chorus === 2 ? 1.8 : 1)) : 0);
    const d1 = cyc1base * (1 + lfoAmt) / NPTS, d2 = cyc2base * (1 + lfoAmt) / NPTS;
    const yc = k === 1 ? 186 : 264, A = (k === 1 ? 50 : 36) * amp * (k === 1 ? 0.4 + 0.6 * P[14] / 127 : 0.4 + 0.6 * P[15] / 127);
    rng = 777 + k;
    for (let i = 0; i <= NPTS; i++) {
      const o1 = osc(Math.round(P[1]), ph1);
      let o2;
      if (k === 2) {
        o2 = osc(Math.round(P[6]), ph2);
      }
      let v = k === 1 ? o1 : o2;
      y += (v - y) * cut;
      const x = X0 + (X1 - X0) * i / NPTS;
      s += (i ? 'L' : 'M') + x.toFixed(1) + ',' + (yc - A * y).toFixed(1);
      const prev1 = ph1 - Math.floor(ph1);
      ph1 += d1;
      if (xmod === 1 && (ph1 - Math.floor(ph1)) < prev1) ph2 = Math.floor(ph2);
      ph2 += d2 * (xmod === 3 ? 1 + o1 * 1.2 : 1);
      if (xmod === 2) { const p2 = ph2 - Math.floor(ph2); if (p2 < d2 * 1.01) ph1 = Math.floor(ph1); }
    }
    return s;
  };
  for (const k of [1, 2]) {
    const p = build(k, false);
    $(`#w${k}`).setAttribute('d', p); $(`#w${k}b`).setAttribute('d', p); $(`#w${k}c`).setAttribute('d', p);
    $(`#w${k}g`).setAttribute('d', chorus ? build(k, true) : '');
  }
  // voice meter
  for (let v = 0; v < 6; v++) {
    const n = Math.round(Math.min(1, levels[v] * 1.1) * 10);
    for (let s = 0; s < 10; s++) {
      const el = document.getElementById(`m${v}_${s}`);
      const on = s < n;
      if (el._on !== on) { el._on = on; el.setAttribute('opacity', on ? 1 : 0.1); el.setAttribute('filter', on ? 'url(#vfdglow)' : ''); }
    }
  }
}
let lastDraw = 0;
function frame(t) {
  if (t - lastDraw > 33) { drawWaves(t); lastDraw = t; }
  requestAnimationFrame(frame);
}

loadPreset(0);
drawWheels();
requestAnimationFrame(frame);
window.__halcyon = { M, P, get meta() { return meta; }, levels: () => Array.from(levels), setParam, loadPreset, noteOn, noteOff, get ctxState() { return ctx && ctx.state; } };
