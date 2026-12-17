// SPDX-License-Identifier: GPL-3.0-or-later
// SYMP Freyja studio: walnut-and-graphite panel driving the faithful Odin 2 port (freyja_rt.wasm).
'use strict';
const W = 1440, H = 1040, NS = 'http://www.w3.org/2000/svg';
const RB = ['#f43f5e', '#fb923c', '#facc15', '#34d399', '#22d3ee', '#60a5fa', '#a78bfa', '#e879f9'];
const OSC_C = ['#f43f5e', '#facc15', '#22d3ee'];
const FIL_C = ['#fb923c', '#a78bfa'];
const AMP_C = '#34d399', LFO_C = '#60a5fa', VFD_C = '#f5b8ff';

const OSC_TYPES = [[2, 'ANALOG'], [3, 'WAVETABLE'], [4, 'MULTI'], [5, 'VECTOR'], [6, 'CHIPTUNE'], [7, 'FM'], [8, 'PM'], [15, 'NOISE'], [20, 'WAVE DRAW'], [21, 'CHIP DRAW'], [22, 'SPECTRAL'], [1, 'OFF']];
const FIL_TYPES = [[2, 'LP 24'], [3, 'LP 12'], [4, 'BP 24'], [5, 'BP 12'], [6, 'HP 24'], [7, 'HP 12'], [15, 'SEM'], [19, 'DIODE'], [24, 'SK LP'], [25, 'SK HP'], [30, 'COMB'], [35, 'FORMANT'], [40, 'RING'], [1, 'OFF']];
const SRC = { 100: 'OSC 1', 101: 'OSC 2', 102: 'OSC 3', 110: 'FIL 1', 111: 'FIL 2', 200: 'AMP ENV', 201: 'FIL ENV', 202: 'MOD ENV', 203: 'GLB ENV', 300: 'LFO 1', 301: 'LFO 2', 302: 'LFO 3', 303: 'GLB LFO', 400: 'X', 401: 'Y', 402: 'MOD WHL', 403: 'BEND', 404: 'KEY', 405: 'VELO', 406: 'TOUCH', 407: 'BREATH', 409: 'PRESS', 420: 'UNI PAN', 430: 'ARP 1', 435: 'ARP 2', 440: 'SUSTAIN', 450: 'SOFT', 999: 'RANDOM', 1000: 'CONST' };
const DST = (() => {
  const d = {};
  [0, 1, 2].forEach((o) => {
    const b = o * 100, n = `O${o + 1}`;
    Object.assign(d, { [b + 2]: `${n} PITCH`, [b + 3]: `${n} LIN`, [b + 4]: `${n} VOL`, [b + 10]: `${n} PW`, [b + 20]: `${n} POS`, [b + 21]: `${n} DET`, [b + 22]: `${n} SPRD`, [b + 30]: `${n} X`, [b + 31]: `${n} Y`, [b + 40]: `${n} ARP`, [b + 50]: `${n} FM`, [b + 51]: `${n} CAR`, [b + 52]: `${n} MOD`, [b + 60]: `${n} LP`, [b + 61]: `${n} HP` });
  });
  [0, 1, 2].forEach((f) => {
    const b = 301 + f * 100, n = `F${f + 1}`;
    Object.assign(d, { [b]: `${n} CUT`, [b + 1]: `${n} RES`, [b + 2]: `${n} GAIN`, [b + 3]: `${n} ENV`, [b + 4]: `${n} VEL`, [b + 5]: `${n} KEY`, [b + 6]: `${n} DRV`, [b + 9]: `${n} SEM`, [b + 19]: `${n} FMT`, [b + 29]: `${n} RING` });
  });
  ['AMP', 'FIL', 'MOD', 'GLB'].forEach((e, i) => { const b = 601 + i * 10; Object.assign(d, { [b]: `${e} A`, [b + 1]: `${e} D`, [b + 2]: `${e} S`, [b + 3]: `${e} R` }); });
  Object.assign(d, { 651: 'LFO1 RATE', 661: 'LFO2 RATE', 671: 'LFO3 RATE', 681: 'GLFO RATE', 701: 'DLY TIME', 702: 'DLY FB', 703: 'DLY HP', 704: 'DLY DRY', 705: 'DLY WET', 751: 'PHS RATE', 752: 'PHS AMT', 753: 'PHS FREQ', 754: 'PHS FB', 755: 'PHS MIX', 801: 'FLG RATE', 802: 'FLG AMT', 803: 'FLG FB', 804: 'FLG MIX', 851: 'CHO RATE', 852: 'CHO AMT', 853: 'CHO FB', 854: 'CHO MIX', 900: 'AMP GAIN', 901: 'PAN', 902: 'AMP VEL', 950: 'DRIVE', 951: 'DRV MIX', 970: 'ARP SPD', 973: 'ARP GATE', 980: 'X', 982: 'Y', 999: 'GLIDE', 1000: 'MASTER' });
  return d;
})();

// ------------------------------------------------------------------ engine bridge + patch model
const S = {};           // flat Odin id -> value of the patch being edited
const P = {};           // param id -> [min,max,def,stepped]
let edited = new Set(); // ids changed since the last patch load (replayed when audio starts)
let curPreset = -1, curOdin = null, curName = '';
const E = {
  ui: null, node: null, ctx: null, analyser: null, meta: null, wasm: null, started: false,
  mem() { return this.ui.memory.buffer; },
  post(m) { if (this.node) this.node.port.postMessage(m); },
  io(n) { return JSON.parse(new TextDecoder().decode(new Uint8Array(this.mem(), this.ui.fr_io_ptr(), n))); },
};
function get(id) { if (id in S) return S[id]; return P[id] ? P[id][2] : 0; }
function set(id, v) { S[id] = v; edited.add(id); E.post({ t: 'p', id, v }); if (id.startsWith('osc')) oscWave[(+id[3] || 1) - 1] = null; }
function applyPatch(js) { for (const k in S) delete S[k]; Object.assign(S, js); edited = new Set(); dirtyAll(); }

function el(tag, attrs, parent) {
  const e = document.createElementNS(NS, tag);
  if (attrs) for (const k in attrs) e.setAttribute(k, attrs[k]);
  if (parent) parent.appendChild(e);
  return e;
}
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
let panelScale = 1;

// ------------------------------------------------------------------ tooltip + menu
const tipEl = () => document.getElementById('tip');
function tip(text, ev) {
  const t = tipEl();
  if (!text) { t.style.display = 'none'; return; }
  t.textContent = text; t.style.display = 'block';
  if (ev) { t.style.left = ev.clientX + 16 + 'px'; t.style.top = ev.clientY - 34 + 'px'; }
}
function menu(items, ev, cur, pick, cols) {
  const m = document.getElementById('menu');
  m.innerHTML = '';
  m.style.display = 'grid';
  m.style.gridTemplateColumns = `repeat(${cols || 1}, auto)`;
  items.forEach(([v, name]) => {
    if (v === null) { const h = document.createElement('div'); h.className = 'mh'; h.textContent = name; h.style.gridColumn = '1 / -1'; m.appendChild(h); return; }
    const b = document.createElement('button');
    b.textContent = name; b.setAttribute('role', 'menuitem');
    if (v === cur) b.className = 'on';
    b.onclick = () => { m.style.display = 'none'; pick(v); };
    m.appendChild(b);
  });
  const r = m.getBoundingClientRect();
  m.style.left = clamp(ev.clientX - 20, 6, innerWidth - r.width - 6) + 'px';
  m.style.top = clamp(ev.clientY + 12, 6, innerHeight - r.height - 6) + 'px';
  const first = m.querySelector('.on') || m.firstChild; first && first.focus();
  setTimeout(() => document.addEventListener('pointerdown', function off(e) { if (!m.contains(e.target)) { m.style.display = 'none'; document.removeEventListener('pointerdown', off); } }), 0);
}

// ------------------------------------------------------------------ drag helper
function draggable(target, { onDelta, onDown, onUp, onDbl }) {
  target.addEventListener('pointerdown', (ev) => {
    if (ev.button !== 0) return;
    ev.preventDefault(); ev.stopPropagation();
    startAudio();
    target.setPointerCapture(ev.pointerId);
    let lx = ev.clientX, ly = ev.clientY;
    onDown && onDown(ev);
    const mv = (e) => { onDelta(e.clientX - lx, e.clientY - ly, e); lx = e.clientX; ly = e.clientY; };
    const up = () => { target.removeEventListener('pointermove', mv); target.removeEventListener('pointerup', up); target.removeEventListener('pointercancel', up); onUp && onUp(); };
    target.addEventListener('pointermove', mv);
    target.addEventListener('pointerup', up);
    target.addEventListener('pointercancel', up);
  });
  if (onDbl) target.addEventListener('dblclick', onDbl);
}
function clickable(g, label, go) {
  g.setAttribute('class', ((g.getAttribute('class') || '') + ' btn').trim());
  g.setAttribute('role', 'button'); g.setAttribute('tabindex', 0); g.setAttribute('aria-label', label);
  g.addEventListener('click', (e) => { startAudio(); go(e); });
  g.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); const r = g.getBoundingClientRect(); go({ clientX: r.left, clientY: r.bottom, shiftKey: e.shiftKey }); } });
}

// ------------------------------------------------------------------ knob (concept style: graphite cap, glowing arc)
const updaters = [];
let owner = 0;            // which rebuildable group the controls being built belong to
function addUpd(fn) { updaters.push({ fn, owner }); }
function dropOwner(o) {
  for (let i = updaters.length - 1; i >= 0; i--) if (updaters[i].owner === o) updaters.splice(i, 1);
}
const lin = (min, max) => ({ toT: (v) => (v - min) / (max - min), fromT: (t) => min + t * (max - min) });
const logm = (min, max) => ({ toT: (v) => Math.log(Math.max(v, min) / min) / Math.log(max / min), fromT: (t) => min * Math.pow(max / min, t) });
function knob(p, cx, cy, s, opt) {
  const g = el('g', { class: 'knob', tabindex: 0, role: 'slider', 'aria-label': opt.aria || opt.label || 'knob' }, p);
  const R = s / 2, ra = R * 1.22;
  el('circle', { cx, cy, r: ra + R * 0.2, fill: 'transparent' }, g);
  const pt = (a, rr) => [cx + rr * Math.cos(a), cy + rr * Math.sin(a)];
  const [x0, y0] = pt(Math.PI * 0.75, ra), [x1, y1] = pt(Math.PI * 2.25, ra);
  el('path', { d: `M${x0} ${y0} A${ra} ${ra} 0 1 1 ${x1} ${y1}`, fill: 'none', stroke: '#05070b', 'stroke-width': Math.max(4, R * 0.2), 'stroke-linecap': 'round' }, g);
  const arc = el('path', { fill: 'none', 'stroke-width': Math.max(3, R * 0.14), 'stroke-linecap': 'round', filter: 'url(#glow)' }, g);
  el('circle', { cx, cy, r: R, fill: 'url(#kskirt)', filter: 'url(#fdrop)' }, g);
  el('circle', { cx, cy, r: R * 0.756, fill: 'url(#kcap)', class: 'cap' }, g);
  el('ellipse', { cx, cy: cy - R * 0.31, rx: R * 0.53, ry: R * 0.34, fill: 'url(#kshine)' }, g);
  const ind = el('line', { 'stroke-width': Math.max(2.5, R * 0.1), 'stroke-linecap': 'round', filter: 'url(#glowS)' }, g);
  let lb = null;
  if (opt.label) { lb = el('text', { x: cx, y: cy + ra + (s > 100 ? 26 : 20), class: s < 60 ? 'lbs' : 'lb' }, p); lb.textContent = opt.label; }
  const map = opt.map || lin(opt.min, opt.max);
  const k = {
    color: opt.color, g, lb, enabled: true,
    setLabel(t) { if (lb && lb.textContent !== t) lb.textContent = t; },
    update() {
      const v = opt.get();
      const t = clamp(map.toT(v), 0, 1);
      const bi = opt.bipolar;
      const a1 = Math.PI * 0.75 + Math.PI * 1.5 * t;
      const am = Math.PI * 1.5;
      const [xv, yv] = pt(a1, ra);
      let d = '';
      if (bi) { const [xm, ym] = pt(am, ra); if (Math.abs(t - 0.5) > 0.004) d = `M${xm} ${ym} A${ra} ${ra} 0 0 ${t > 0.5 ? 1 : 0} ${xv} ${yv}`; }
      else if (t > 0.004) d = `M${x0} ${y0} A${ra} ${ra} 0 ${t > 2 / 3 ? 1 : 0} 1 ${xv} ${yv}`;
      arc.setAttribute('d', d);
      const c = k.enabled ? k.color : '#3a4252';
      arc.setAttribute('stroke', c);
      const [ix, iy] = pt(a1, R * 0.7), [jx, jy] = pt(a1, R * 0.3);
      ind.setAttribute('x1', jx); ind.setAttribute('y1', jy); ind.setAttribute('x2', ix); ind.setAttribute('y2', iy);
      ind.setAttribute('stroke', c);
      g.setAttribute('aria-valuenow', v);
      g.setAttribute('aria-valuetext', opt.fmt ? opt.fmt(v) : String(v));
    },
  };
  let acc = 0;
  const commit = (t) => {
    let v = map.fromT(clamp(t, 0, 1));
    if (opt.step) v = Math.round(v / opt.step) * opt.step;
    v = clamp(v, opt.min, opt.max);
    if (v !== opt.get()) { opt.set(v); k.update(); opt.after && opt.after(); }
    return v;
  };
  const show = (ev) => { if (opt.fmt) tip(`${(lb && lb.textContent) || opt.aria || ''}  ${opt.fmt(opt.get())}`, ev); };
  draggable(g, {
    onDown(ev) { acc = clamp(map.toT(opt.get()), 0, 1); show(ev); },
    onDelta(dx, dy, e) { acc = clamp(acc + (-dy + dx * 0.25) / panelScale / (e.shiftKey ? 900 : 220), 0, 1); commit(acc); show(e); },
    onUp() { tip(null); },
    onDbl() { if (opt.def !== undefined) { opt.set(opt.def); k.update(); opt.after && opt.after(); } },
  });
  g.addEventListener('pointerenter', (e) => show(e));
  g.addEventListener('pointerleave', () => tip(null));
  g.addEventListener('wheel', (e) => { e.preventDefault(); commit(clamp(map.toT(opt.get()), 0, 1) - Math.sign(e.deltaY) * 0.01); show(e); }, { passive: false });
  g.addEventListener('keydown', (e) => {
    const d = e.key === 'ArrowUp' || e.key === 'ArrowRight' ? 1 : e.key === 'ArrowDown' || e.key === 'ArrowLeft' ? -1 : 0;
    if (d) { e.preventDefault(); const st = opt.step ? opt.step / (opt.max - opt.min) : 0.01; commit(clamp(map.toT(opt.get()), 0, 1) + d * Math.max(st, 0.01)); }
  });
  addUpd(k.update);
  return k;
}

// ------------------------------------------------------------------ fader (concept AMP faders)
function fader(p, x, y, h, opt) {
  const g = el('g', { class: 'fader', tabindex: 0, role: 'slider', 'aria-label': opt.aria }, p);
  el('rect', { x: x - 16, y: y - 8, width: 32, height: h + 16, fill: 'transparent' }, g);
  el('rect', { x: x - 3, y, width: 6, height: h, rx: 3, fill: '#05070a', stroke: '#262e3b' }, g);
  for (let i = 0; i <= 8; i++) el('line', { x1: x - 16, x2: x - 11, y1: y + h * i / 8, y2: y + h * i / 8, stroke: '#3a4252' }, g);
  const fill = el('rect', { x: x - 2, width: 4, rx: 2, fill: opt.color, filter: 'url(#glowS)' }, g);
  const cap = el('g', {}, g);
  el('rect', { x: x - 19, y: -14, width: 38, height: 28, rx: 4, fill: '#000', opacity: .5, filter: 'url(#soft)' }, cap);
  el('rect', { x: x - 19, y: -14, width: 38, height: 28, rx: 4, fill: 'url(#fadercap)', stroke: '#05070a' }, cap);
  el('line', { x1: x - 15, x2: x + 15, y1: 0, y2: 0, stroke: opt.color, 'stroke-width': 1.5, filter: 'url(#glowS)' }, cap);
  const lb = el('text', { x, y: y + h + 30, class: 'lb' }, p); lb.textContent = opt.label;
  const map = opt.map;
  const k = {
    update() {
      const t = clamp(map.toT(opt.get()), 0, 1);
      const yy = y + h * (1 - t);
      cap.setAttribute('transform', `translate(0 ${yy})`);
      fill.setAttribute('y', yy); fill.setAttribute('height', y + h - yy);
      g.setAttribute('aria-valuetext', opt.fmt(opt.get()));
    },
  };
  let acc = 0;
  const show = (e) => tip(`${opt.aria}  ${opt.fmt(opt.get())}`, e);
  const commit = (t) => { const v = clamp(map.fromT(clamp(t, 0, 1)), opt.min, opt.max); opt.set(v); k.update(); opt.after && opt.after(); };
  draggable(g, {
    onDown(e) { acc = clamp(map.toT(opt.get()), 0, 1); show(e); },
    onDelta(dx, dy, e) { acc = clamp(acc - dy / panelScale / (e.shiftKey ? h * 4 : h), 0, 1); commit(acc); show(e); },
    onUp() { tip(null); },
  });
  g.addEventListener('pointerenter', show); g.addEventListener('pointerleave', () => tip(null));
  g.addEventListener('wheel', (e) => { e.preventDefault(); commit(clamp(map.toT(opt.get()), 0, 1) - Math.sign(e.deltaY) * 0.02); show(e); }, { passive: false });
  g.addEventListener('keydown', (e) => {
    const d = e.key === 'ArrowUp' ? 1 : e.key === 'ArrowDown' ? -1 : 0;
    if (d) { e.preventDefault(); commit(clamp(map.toT(opt.get()), 0, 1) + d * 0.02); }
  });
  addUpd(k.update);
  return k;
}

// ------------------------------------------------------------------ glass lens and vector waveform
const refreshHooks = [], animHooks = [];
function card(p, x, y, w, h) {
  el('rect', { x, y, width: w, height: h, rx: 14, fill: 'url(#panelA)', stroke: '#262e3b' }, p);
  el('rect', { x, y, width: w, height: h, rx: 14, fill: 'url(#brush)' }, p);
  el('line', { x1: x + 14, y1: y + 1, x2: x + w - 14, y2: y + 1, stroke: '#fff', 'stroke-opacity': .08 }, p);
}
function title(p, x, y, text, color) {
  if (color) el('circle', { cx: x + 5, cy: y - 4, r: 4.5, fill: color, filter: 'url(#glowS)' }, p);
  const t = el('text', { x: x + (color ? 17 : 0), y, class: 'ttl' }, p); t.textContent = text;
  return t;
}
function lens(p, x, y, w, h) {
  el('rect', { x: x - 3, y: y - 3, width: w + 6, height: h + 6, rx: 15, fill: '#05070b', stroke: '#2a3242' }, p);
  el('rect', { x, y, width: w, height: h, rx: 12, fill: 'url(#glass)' }, p);
  const grid = el('g', { opacity: .5 }, p);
  for (let i = 1; i < 8; i++) el('line', { x1: x + w * i / 8, x2: x + w * i / 8, y1: y + 4, y2: y + h - 4, stroke: '#16233a' }, grid);
  for (let i = 1; i < 4; i++) el('line', { x1: x + 4, x2: x + w - 4, y1: y + h * i / 4, y2: y + h * i / 4, stroke: '#16233a' }, grid);
  el('rect', { x, y, width: w, height: h, rx: 12, fill: 'url(#glassHi)', 'pointer-events': 'none' }, p);
  const scope = el('svg', { x, y, width: w, height: h, viewBox: `0 0 ${w} ${h}`, overflow: 'hidden', 'pointer-events': 'none', 'aria-hidden': 'true' }, p);
  const ribbon = el('g', { fill: 'none', 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }, scope);
  const halo = el('polyline', { 'stroke-width': 4.5, filter: 'url(#glowBig)' }, ribbon);
  const strands = [-2.25, -0.75, 0.75, 2.25].map((offset) => el('polyline', { 'stroke-width': 1.1, transform: `translate(0 ${offset})` }, ribbon));
  const core = el('polyline', { stroke: '#fff', 'stroke-width': 0.8 }, ribbon);
  return { w, h, ribbon, halo, strands, core };
}
function laser(L, pts, opt = {}) {
  if (!pts.length) {
    L.ribbon.setAttribute('display', 'none');
    return;
  }
  L.ribbon.removeAttribute('display');
  const pad = opt.pad ?? 7;
  const amp = (L.h / 2 - pad * 2) * (opt.gain ?? 1);
  const mid = opt.base ?? L.h / 2;
  const points = pts.map(([x, y]) => `${(pad * 1.6 + x * (L.w - pad * 3.2)).toFixed(2)},${(mid - y * amp).toFixed(2)}`).join(' ');
  const bright = opt.bright ?? 1;
  L.halo.setAttribute('points', points);
  L.halo.setAttribute('stroke', 'url(#waveRainbow)');
  L.halo.setAttribute('opacity', 0.45 * bright);
  for (const strand of L.strands) {
    strand.setAttribute('points', points);
    strand.setAttribute('stroke', opt.colors ? 'url(#waveLfo)' : 'url(#waveRainbow)');
    strand.setAttribute('opacity', 0.7 * bright);
  }
  L.core.setAttribute('points', points);
  L.core.setAttribute('opacity', 0.75 * bright);
}

// ------------------------------------------------------------------ waveforms for the oscillator lenses
const tableCache = new Map();
function table(i) {
  if (!tableCache.has(i)) tableCache.set(i, new Float32Array(E.mem(), E.ui.fr_table(i), 512).slice());
  return tableCache.get(i);
}
const lfoCache = new Map();
function lfoTable(sel) {
  if (!lfoCache.has(sel)) lfoCache.set(sel, new Float32Array(E.mem(), E.ui.fr_lfo_wave(sel), 512).slice());
  return lfoCache.get(sel);
}
const rd = (t, ph) => { const x = ((ph % 1) + 1) % 1 * 512; const i = Math.floor(x), f = x - i; return t[i] * (1 - f) + t[(i + 1) & 511] * f; };
function drawValues(o, kind, n) { const a = []; for (let i = 0; i < n; i++) a.push(get(`osc${o + 1}_${kind}_values_${i}`)); return a; }
// One cycle of oscillator o as a function of phase 0..1 (approximating what the engine plays).
function oscFn(o) {
  const k = (s) => get(`osc${o + 1}_${s}`);
  const type = k('type');
  switch (type) {
    case 2: {
      const sh = k('analog_wave');
      if (sh === 1) { const d = clamp(k('pulsewidth'), 0.02, 0.98); return (ph) => { const x = ph % 1; const e = 0.012; return x < e ? x / e * 2 - 1 : x < d ? 1 : x < d + e ? 1 - (x - d) / e * 2 : -1; }; }
      const t = table(sh === 2 ? 6 : sh === 3 ? 0 : 7);
      return (ph) => rd(t, ph);
    }
    case 3: case 4: {
      const set = clamp(Math.round(k('wavetable')) - 1, 0, E.meta.wt2d.length - 1);
      const row = E.meta.wt2d[set];
      const pos = clamp(type === 3 ? k('position') : k('multi_position'), 0, 1) * 3;
      const i = Math.min(2, Math.floor(pos)), f = pos - i;
      const a = table(row[i]), b = table(row[i + 1]);
      return (ph) => rd(a, ph) * (1 - f) + rd(b, ph) * f;
    }
    case 5: {
      const ts = ['a', 'b', 'c', 'd'].map((c) => table(E.ui.fr_map(0, k(`vec_${c}`)) % 160));
      const x = clamp(k('vec_x'), 0, 1), y = clamp(k('vec_y'), 0, 1);
      return (ph) => rd(ts[0], ph) * (1 - x) * (1 - y) + rd(ts[1], ph) * x * (1 - y) + rd(ts[2], ph) * x * y + rd(ts[3], ph) * (1 - x) * y;
    }
    case 6: {
      const ti = E.ui.fr_map(2, k('chipwave'));
      const t = ti < 160 ? table(ti) : table(0);
      return (ph) => Math.round(rd(t, ph) * 7.5) / 7.5;
    }
    case 7: case 8: {
      const ct = table(E.ui.fr_map(1, k('carrier_wave')) % 160), mt = table(E.ui.fr_map(1, k('modulator_wave')) % 160);
      const cr = Math.max(1, k('carrier_ratio')), mr = Math.max(1, k('modulator_ratio')), amt = k('fm');
      return (ph) => rd(ct, ph * cr + amt * 0.6 * rd(mt, ph * mr));
    }
    case 15: return (ph) => Math.sin(ph * 977.3 + Math.sin(ph * 4111.7) * 3) * 0.9;
    case 20: { const v = drawValues(o, 'wavedraw', 193); return (ph) => { const x = (ph % 1) * 193; const i = Math.floor(x) % 193, f = x - Math.floor(x); return v[i] * (1 - f) + v[(i + 1) % 193] * f; }; }
    case 21: { const v = drawValues(o, 'chipdraw', 32); return (ph) => v[Math.floor((ph % 1) * 32) % 32]; }
    case 22: {
      const v = drawValues(o, 'specdraw', 49); let norm = 0; v.forEach((a) => (norm += Math.abs(a)));
      norm = norm || 1;
      return (ph) => { let s = 0; for (let h = 0; h < 49; h++) if (v[h]) s += v[h] * Math.sin(2 * Math.PI * (h + 1) * ph); return s / norm * 1.6; };
    }
    default: return null;
  }
}
const oscWave = [null, null, null];
function oscPts(o) {
  if (oscWave[o]) return oscWave[o];
  const f = oscFn(o), pts = [];
  if (!f) { for (let i = 0; i <= 1; i++) pts.push([i, 0]); oscWave[o] = { pts, off: true, f: null }; return oscWave[o]; }
  const N = 360;
  let mx = 1e-6; const ys = [];
  for (let i = 0; i <= N; i++) { const y = f(i / N * 3); ys.push(y); mx = Math.max(mx, Math.abs(y)); }
  const g = 0.92 / mx;
  for (let i = 0; i <= N; i++) pts.push([i / N, ys[i] * g]);
  oscWave[o] = { pts, off: false, f };
  return oscWave[o];
}

// ------------------------------------------------------------------ filter response (display only)
function filterPts(f) {
  const n = f + 1, type = get(`fil${n}_type`), fc = get(`fil${n}_freq`), res = get(`fil${n}_res`);
  const pts = [];
  const Q = 0.55 + res * res * 9;
  for (let i = 0; i <= 200; i++) {
    const t = i / 200, fr = 20 * Math.pow(1000, t), w = fr / fc;
    const lp2 = 1 / Math.sqrt((1 - w * w) ** 2 + (w / Q) ** 2);
    const hp2 = w * w * lp2, bp2 = (w / Q) * lp2;
    let m;
    switch (type) {
      case 2: case 19: m = lp2 * lp2 / Math.max(1, Q * 0.6); break;
      case 3: case 24: case 15: m = lp2; break;
      case 4: m = bp2 * bp2 * Q * 0.6; break;
      case 5: m = bp2; break;
      case 6: m = hp2 * hp2 / Math.max(1, Q * 0.6); break;
      case 7: case 25: m = hp2; break;
      case 30: { const ph = fr / fc; m = 0.55 + 0.45 * Math.cos(2 * Math.PI * ph) * (0.4 + res * 0.6); break; }
      case 35: { const b = (c) => 1 / Math.sqrt(1 + ((fr - c) / (c * 0.12)) ** 2); m = 0.25 + b(fc * 0.7) + 0.7 * b(fc * 1.9); break; }
      case 40: m = 0.7 + 0.3 * Math.cos(t * 30); break;
      default: m = 1;
    }
    const db = 20 * Math.log10(Math.max(m, 1e-4));
    pts.push([t, clamp((db + 6) / 30, -1, 1.1)]);
  }
  return pts;
}

// ------------------------------------------------------------------ panel
const vfd = {}, keysUi = [], ui = {};
const OCT = [];
let envSel = 1, lfoSel = 1;
function dirtyAll() { oscWave.fill(null); }

function buildPanel() {
  const svg = document.getElementById('panel');
  // backdrop + walnut case + brushed graphite face (concept)
  el('rect', { width: W, height: H, fill: '#05070a' }, svg);
  el('ellipse', { cx: 720, cy: 520, rx: 760, ry: 480, fill: '#16233a', opacity: .35, filter: 'url(#glowBig)' }, svg);
  el('rect', { x: 14, y: 12, width: 1412, height: 1016, rx: 26, fill: 'url(#walnut)', filter: 'url(#fdrop)' }, svg);
  el('rect', { x: 14, y: 12, width: 1412, height: 1016, rx: 26, fill: 'url(#wgrain)' }, svg);
  el('rect', { x: 14, y: 12, width: 1412, height: 1016, rx: 26, fill: 'url(#grain)' }, svg);
  el('rect', { x: 54, y: 22, width: 1332, height: 866, rx: 14, fill: 'url(#brushed)', stroke: '#000' }, svg);
  el('rect', { x: 54, y: 22, width: 1332, height: 866, rx: 14, fill: 'url(#brush)' }, svg);
  el('line', { x1: 68, y1: 23, x2: 1372, y2: 23, stroke: '#fff', 'stroke-opacity': .1 }, svg);
  for (const [sx, sy] of [[70, 38], [1370, 38], [70, 872], [1370, 872]]) {
    el('circle', { cx: sx, cy: sy, r: 5, fill: 'url(#jack)' }, svg);
    el('line', { x1: sx - 3, y1: sy, x2: sx + 3, y2: sy, stroke: '#222', 'stroke-width': 1.4 }, svg);
  }

  // ---------------- header: SYMP family nameplate (brand, descriptor, VFD, LED keys)
  el('text', { x: 92, y: 66, class: 'brand' }, svg).textContent = 'FREYJA';
  el('text', { x: 93, y: 88, class: 'tagl' }, svg).textContent = 'POLYPHONIC SYNTHESIZER  ·  FJ-3';
  el('text', { x: 392, y: 64, class: 'symp' }, svg).textContent = 'SYMP';
  OSC_C.forEach((c, i) => el('circle', { cx: 396 + i * 9, cy: 84, r: 2.6, fill: c, filter: 'url(#glowS)' }, svg));
  const vx = 468, vw = 440, vy = 38;
  el('rect', { x: vx, y: vy, width: vw, height: 56, rx: 3, fill: '#121416' }, svg);
  el('rect', { x: vx + 6, y: vy + 5, width: vw - 12, height: 46, rx: 2, fill: 'url(#vfdglass)' }, svg);
  vfd.idx = el('text', { x: vx + 22, y: vy + 36, class: 'vfd' }, svg);
  vfd.name = el('text', { x: vx + 92, y: vy + 36, class: 'vfd n' }, svg);
  vfd.cat = el('text', { x: vx + vw - 20, y: vy + 22, class: 'vfda' }, svg);
  vfd.st = el('text', { x: vx + vw - 20, y: vy + 41, class: 'vfda' }, svg);
  el('rect', { x: vx + 6, y: vy + 5, width: vw - 12, height: 46, rx: 2, fill: 'url(#mesh)', opacity: .5, 'pointer-events': 'none' }, svg);
  el('rect', { x: vx + 6, y: vy + 5, width: vw - 12, height: 46, rx: 2, fill: 'url(#vglare)', 'pointer-events': 'none' }, svg);
  [[vx + 6, 76, -1, 'Previous patch'], [vx + 82, vw - 150, 0, 'Open the patch library'], [vx + vw - 68, 62, 1, 'Next patch']].forEach(([zx, zw, dir, lab]) => {
    const z = el('rect', { x: zx, y: vy + 5, width: zw, height: 46, fill: 'transparent' }, svg);
    clickable(z, lab, () => (dir ? stepPreset(dir) : openLibrary()));
  });
  // play-mode + arp keys with LEDs
  [['POLY', 1], ['LEGATO', 0], ['RETRIG', 2], ['ARP', -1]].forEach(([n, mode], i) => {
    const bx = 930 + i * 70, by = 54, bw = 62, bh = 34;
    const b = el('g', {}, svg);
    const led = el('circle', { cx: bx + bw / 2, cy: by - 7, r: 2.8 }, b);
    el('rect', { x: bx, y: by + 3, width: bw, height: bh, rx: 2, fill: '#000', opacity: .5, filter: 'url(#soft)' }, b);
    el('rect', { x: bx, y: by, width: bw, height: bh, rx: 2, fill: 'url(#keyface)', stroke: '#0e0f10', 'stroke-width': .8 }, b);
    el('rect', { x: bx + 1, y: by + 1, width: bw - 2, height: 1.2, fill: '#fff', opacity: .12 }, b);
    const t = el('text', { x: bx + bw / 2, y: by + bh / 2 + 4, class: 'seg' }, b); t.textContent = n;
    clickable(b, n === 'ARP' ? 'Arpeggiator' : `${n} play mode`, () => {
      if (mode < 0) set('arp_on', get('arp_on') > 0.5 ? 0 : 1); else set('legato', mode);
      refresh();
    });
    keysUi.push({ led, t, on: () => (mode < 0 ? get('arp_on') > 0.5 : Math.round(get('legato')) === mode) });
  });
  knob(svg, 1232, 66, 40, { aria: 'Glide', min: 0, max: 1, def: 0, color: '#22d3ee', get: () => get('glide'), set: (v) => set('glide', v), fmt: (v) => `${Math.round(v * 100)}%` });
  knob(svg, 1316, 66, 52, { aria: 'Master', min: -50, max: 12, def: -7, color: '#e6eefb', get: () => get('master'), set: (v) => set('master', v), fmt: (v) => `${v.toFixed(1)} dB` });
  el('text', { x: 1232, y: 112, class: 'lbs' }, svg).textContent = 'GLIDE';
  el('text', { x: 1316, y: 112, class: 'lbs' }, svg).textContent = 'MASTER';
  RB.forEach((c, i) => el('rect', { x: 86, y: 118 + i * 1.3, width: 1268, height: .8, fill: c, opacity: .75 }, svg));

  buildPages(svg);
  const pg = pages[0].g;
  // ---------------- row 1: oscillators
  ui.osc = [];
  for (let o = 0; o < 3; o++) buildOsc(pg, o, 86 + o * 432, 136);
  // ---------------- row 2: filters + amp
  ui.fil = [];
  for (let f = 0; f < 2; f++) buildFilter(pg, f, 86 + f * 432, 466);
  buildAmp(pg, 950, 466);
  // ---------------- row 3: lfo, mod constellation, fx
  buildLfo(pg, 86, 740);
  buildMod(pg, 400, 740);
  buildFx(pg, 946, 740);
  // the other pages (pages.js)
  for (const page of pages.slice(1)) page.build(page.g);
  // ---------------- keyboard deck
  buildDeck(svg);
}

function buildOsc(svg, o, x, y) {
  const w = 408, h = 312, c = OSC_C[o], n = o + 1, k = (s) => `osc${n}_${s}`;
  card(svg, x, y, w, h);
  linkTo(svg, x + 10, y + 10, 76, 26, 1, title(svg, x + 16, y + 28, `OSC ${n}`, c));
  const typeT = el('text', { x: x + 96, y: y + 28, class: 'typ' }, svg);
  const typeHit = el('rect', { x: x + 90, y: y + 12, width: 120, height: 24, fill: 'transparent' }, svg);
  clickable(typeHit, `Oscillator ${n} type`, (ev) => menu(OSC_TYPES, ev, get(k('type')), (v) => { set(k('type'), v); oscWave[o] = null; refresh(); }));
  // right side: 4 analog wave keys, or a wave-set selector
  const waveG = el('g', {}, svg), selG = el('g', {}, svg);
  const icons = ['M3 16 L15 4 L15 16 L27 4', 'M3 16 V5 H15 V16 H27 V5', 'M3 16 L9 4 L21 16 L27 4', 'M3 10 C7 0 11 0 15 10 C19 20 23 20 27 10'];
  const wbtn = [];
  icons.forEach((d, i) => {
    const bx = x + w - 170 + i * 40, by = y + 12;
    const g = el('g', {}, waveG);
    const r = el('rect', { x: bx, y: by, width: 34, height: 24, rx: 12, fill: '#0b0f16', stroke: '#262e3b' }, g);
    const pth = el('path', { d, transform: `translate(${bx + 2} ${by + 2})`, fill: 'none', stroke: '#8fa0bb', 'stroke-width': 1.6, 'stroke-linejoin': 'round' }, g);
    clickable(g, ['Saw', 'Pulse', 'Triangle', 'Sine'][i], () => { set(k('analog_wave'), i); oscWave[o] = null; refresh(); });
    wbtn.push({ r, pth });
  });
  const selT = el('text', { x: x + w - 86, y: y + 28, class: 'typ', 'text-anchor': 'middle' }, selG);
  [[-1, x + w - 172, 'M8 4 L2 10 L8 16'], [1, x + w - 22, 'M2 4 L8 10 L2 16']].forEach(([dir, bx, d]) => {
    const g = el('g', {}, selG);
    el('rect', { x: bx - 6, y: y + 10, width: 24, height: 26, fill: 'transparent' }, g);
    el('path', { d, transform: `translate(${bx} ${y + 13})`, fill: 'none', stroke: '#c7d0de', 'stroke-width': 2, 'stroke-linecap': 'round' }, g);
    clickable(g, dir < 0 ? 'Previous wave' : 'Next wave', () => stepOscWave(o, dir));
  });
  const L = lens(svg, x + 14, y + 48, w - 28, 128);
  const kn = [];
  const kx = [x + 72, x + 204, x + 336], ky = y + 240;
  kn.push(knob(svg, kx[0], ky, 80, { label: 'PITCH', aria: `Osc ${n} pitch`, min: -48, max: 48, step: 1, def: 0, bipolar: true, color: c,
    get: () => get(k('oct')) * 12 + get(k('semi')),
    set: (v) => { let oc = Math.round(v / 12), se = v - oc * 12; if (Math.abs(oc) > 4) { oc = Math.sign(oc) * 4; se = clamp(v - oc * 12, -12, 12); } set(k('oct'), oc); set(k('semi'), se); },
    fmt: (v) => `${v > 0 ? '+' : ''}${v} st` }));
  const shape = { id: 'pulsewidth', min: 0, max: 1, map: null, fmt: (v) => `${Math.round(v * 100)}%` };
  kn.push(knob(svg, kx[1], ky, 80, { label: 'SHAPE', aria: `Osc ${n} shape`, min: 0, max: 1, def: 0.5, color: c,
    map: { toT: (v) => (shape.map ? shape.map.toT(v) : (v - shape.min) / (shape.max - shape.min)), fromT: (t) => (shape.map ? shape.map.fromT(t) : shape.min + t * (shape.max - shape.min)) },
    get: () => get(k(shape.id)), set: (v) => { set(k(shape.id), clamp(v, shape.min, shape.max)); oscWave[o] = null; }, fmt: (v) => shape.fmt(v) }));
  // let the shape knob's range follow the oscillator type
  const shapeKnob = kn[1];
  shapeKnob._range = shape;
  kn.push(knob(svg, kx[2], ky, 80, { label: 'LEVEL', aria: `Osc ${n} level`, min: -60, max: 12, def: 0, color: c,
    map: { toT: (v) => (v <= -60 ? 0 : Math.pow((v + 60) / 72, 1.6)), fromT: (t) => -60 + 72 * Math.pow(t, 1 / 1.6) },
    get: () => get(k('vol')), set: (v) => set(k('vol'), v), fmt: (v) => (v <= -59.9 ? 'off' : `${v.toFixed(1)} dB`) }));
  ui.osc.push({ typeT, waveG, selG, selT, wbtn, L, kn, shape });
  // dragging across the lens scrubs the shape
  const lensHit = el('rect', { x: x + 14, y: y + 48, width: w - 28, height: 128, rx: 12, fill: 'transparent', class: 'knob', 'aria-hidden': 'true' }, svg);
  draggable(lensHit, { onDelta(dx, dy) { const s = shape; const m = shape.map || lin(s.min, s.max); const t = clamp(m.toT(get(k(s.id))) - dy / panelScale / 300 + dx / panelScale / 600, 0, 1); set(k(s.id), clamp(m.fromT(t), s.min, s.max)); oscWave[o] = null; refresh(); } });
  lensHit.style.cursor = 'grab';
}
function stepOscWave(o, dir) {
  const k = (s) => `osc${o + 1}_${s}`, type = get(k('type'));
  if (type === 3 || type === 4) set(k('wavetable'), ((Math.round(get(k('wavetable'))) - 1 + dir + 35) % 35) + 1);
  else if (type === 6) set(k('chipwave'), ((Math.round(get(k('chipwave'))) - 1 + dir + 12) % 12) + 1);
  else if (type === 7 || type === 8) { const list = [1, 101, 102, 103, 104]; const i = list.indexOf(get(k('carrier_wave'))); set(k('carrier_wave'), list[(Math.max(0, i) + dir + list.length) % list.length]); }
  else if (type === 5) { const list = [101, 102, 103, 104]; const i = list.indexOf(get(k('vec_a'))); set(k('vec_a'), list[(Math.max(0, i) + dir + 4) % 4]); }
  oscWave[o] = null; refresh();
}
function oscShape(o) {
  // [param suffix, min, max, label, map, fmt]
  const pct = (v) => `${Math.round(v * 100)}%`;
  const k = (s) => `osc${o + 1}_${s}`, type = get(k('type'));
  switch (type) {
    case 2: return get(k('analog_wave')) === 1 ? ['pulsewidth', 0, 1, 'WIDTH', null, pct] : ['drift', 0, 1, 'DRIFT', null, pct];
    case 3: return ['position', 0, 1, 'POSITION', null, pct];
    case 4: return ['multi_position', 0, 1, 'MORPH', null, pct];
    case 5: return ['vec_x', 0, 1, 'VECTOR', null, pct];
    case 6: return ['arp_speed', 1, 100, 'SPEED', logm(1, 100), (v) => `${v.toFixed(1)} Hz`];
    case 7: case 8: return ['fm', 0, 1, type === 7 ? 'FM' : 'PM', null, pct];
    case 15: return ['lp', 80, 18000, 'TONE', logm(80, 18000), (v) => `${Math.round(v)} Hz`];
    default: return ['fine', -50, 50, 'FINE', null, (v) => `${v.toFixed(0)} ct`];
  }
}

function buildFilter(svg, f, x, y) {
  const w = 408, h = 254, c = FIL_C[f], n = f + 1, k = (s) => `fil${n}_${s}`;
  card(svg, x, y, w, h);
  linkTo(svg, x + 10, y + 10, 104, 26, 2, title(svg, x + 16, y + 28, `FILTER ${n}`, c));
  const typeT = el('text', { x: x + 182, y: y + 28, class: 'typ', 'text-anchor': 'middle' }, svg);
  const hit = el('rect', { x: x + 120, y: y + 12, width: 124, height: 24, fill: 'transparent' }, svg);
  clickable(hit, `Filter ${n} type`, (ev) => menu(FIL_TYPES, ev, get(k('type')), (v) => { set(k('type'), v); refresh(); }));
  const L = lens(svg, x + 14, y + 44, 230, 112);
  const kn = [];
  kn.push(knob(svg, x + 300 + 26, y + 128, 128, { label: 'CUTOFF', aria: `Filter ${n} cutoff`, min: 20, max: 20000, def: 20000, map: logm(20, 20000), color: c, get: () => get(k('freq')), set: (v) => set(k('freq'), v), fmt: (v) => (v >= 1000 ? `${(v / 1000).toFixed(2)} kHz` : `${Math.round(v)} Hz`) }));
  kn.push(knob(svg, x + 48, y + 200, 44, { label: 'RES', aria: `Filter ${n} resonance`, min: 0, max: 1, def: 0, color: c, get: () => get(k('res')), set: (v) => set(k('res'), v), fmt: (v) => `${Math.round(v * 100)}%` }));
  kn.push(knob(svg, x + 128, y + 200, 44, { label: 'DRIVE', aria: `Filter ${n} drive`, min: 0, max: 1, def: 0, color: c, get: () => get(k('saturation')), set: (v) => set(k('saturation'), v), fmt: (v) => `${Math.round(v * 100)}%` }));
  kn.push(knob(svg, x + 208, y + 200, 44, { label: 'ENV', aria: `Filter ${n} envelope amount`, min: -1, max: 1, def: 0, bipolar: true, color: c, get: () => get(k('env')), set: (v) => set(k('env'), v), fmt: (v) => `${v > 0 ? '+' : ''}${Math.round(v * 100)}%` }));
  ui.fil.push({ typeT, L, kn });
}

const ENV_NAMES = ['AMP ENV', 'FILTER ENV', 'MOD ENV', 'GLOBAL ENV'];
function buildAmp(svg, x, y) {
  const w = 408, h = 254;
  card(svg, x, y, w, h);
  ui.envTitle = title(svg, x + 16, y + 28, 'AMP ENV', AMP_C);
  linkTo(svg, x + 10, y + 10, 140, 26, 4, ui.envTitle);
  const tm = logm(0.001, 10), fmtT = (v) => (v < 1 ? `${Math.round(v * 1000)} ms` : `${v.toFixed(2)} s`);
  const segs = [['attack', 'A', tm, 0.001, 10, fmtT], ['decay', 'D', tm, 0.001, 10, fmtT], ['sustain', 'S', lin(0, 1), 0, 1, (v) => `${Math.round(v * 100)}%`], ['release', 'R', tm, 0.001, 10, fmtT]];
  segs.forEach(([id, lab, map, mn, mx, fmt], i) => {
    fader(svg, x + 44 + i * 44, y + 50, 140, { label: lab, aria: `Envelope ${id}`, color: AMP_C, map, min: mn, max: mx, get: () => get(`env${envSel}_${id}`), set: (v) => set(`env${envSel}_${id}`, v), fmt });
  });
  ui.envL = lens(svg, x + 228, y + 44, 166, 140);
  ui.envTabs = [];
  ['1', '2', '3', 'G'].forEach((t, i) => {
    const bx = x + 236 + i * 40, by = y + 204;
    const g = el('g', {}, svg);
    const r = el('rect', { x: bx, y: by, width: 32, height: 28, rx: 14, fill: '#0b0f16', stroke: '#262e3b' }, g);
    const tx = el('text', { x: bx + 16, y: by + 18, class: 'seg' }, g); tx.textContent = t;
    clickable(g, ENV_NAMES[i], () => { envSel = i + 1; refresh(); });
    ui.envTabs.push({ r, tx });
  });
}

function buildLfo(svg, x, y) {
  const w = 296, h = 140;
  card(svg, x, y, w, h);
  linkTo(svg, x + 10, y + 8, 52, 26, 4, title(svg, x + 16, y + 26, 'LFO', LFO_C));
  ui.lfoTabs = [];
  ['1', '2', '3', 'G'].forEach((t, i) => {
    const bx = x + 70 + i * 34, by = y + 10;
    const g = el('g', {}, svg);
    const r = el('rect', { x: bx, y: by, width: 28, height: 22, rx: 11, fill: '#0b0f16', stroke: '#262e3b' }, g);
    const tx = el('text', { x: bx + 14, y: by + 15, class: 'seg' }, g); tx.textContent = t;
    clickable(g, i < 3 ? `LFO ${t}` : 'Global LFO', () => { lfoSel = i + 1; refresh(); });
    ui.lfoTabs.push({ r, tx });
  });
  ui.lfoL = lens(svg, x + 14, y + 42, 182, 84);
  const hit = el('rect', { x: x + 14, y: y + 42, width: 182, height: 84, rx: 12, fill: 'transparent' }, svg);
  clickable(hit, 'Next LFO wave (shift: previous)', (e) => { const id = `lfo${lfoSel}_wave`; set(id, (Math.round(get(id)) + (e.shiftKey ? -1 : 1) + 23) % 23); refresh(); });
  ui.lfoKnob = knob(svg, x + 248, y + 84, 58, { label: 'RATE', aria: 'LFO rate', min: 0.05, max: 100, def: 1, map: logm(0.05, 100), color: LFO_C, get: () => get(`lfo${lfoSel}_freq`), set: (v) => set(`lfo${lfoSel}_freq`, v), fmt: (v) => `${v < 10 ? v.toFixed(2) : v.toFixed(1)} Hz` });
}

function buildMod(svg, x, y) {
  const w = 528, h = 140;
  card(svg, x, y, w, h);
  linkTo(svg, x + 12, y + 8, 60, 26, 3, el('text', { x: x + 20, y: y + 26, class: 'ttl' }, svg)).textContent = 'MOD';
  ui.modG = el('g', {}, svg);
  ui.modBox = { x, y, w, h };
}
function drawMod() {
  const g = ui.modG, { x, y, w } = ui.modBox;
  g.innerHTML = '';
  const rows = [];
  for (let r = 0; r < 9; r++) {
    const src = get(`source_row_${r}`);
    if (!src) continue;
    for (const d of [1, 2]) {
      const dst = get(`dest_${d}_row_${r}`), amt = get(`amount_${d - 1}_row_${r}`);
      if (dst) rows.push({ r, src, dst, d, amt });
    }
  }
  const srcs = [...new Set(rows.map((q) => q.src))], dsts = [...new Set(rows.map((q) => q.dst))];
  if (!rows.length) {
    for (let i = 0; i < 6; i++) { const jx = x + 70 + i * 78, jy = y + 84 + (i % 2 ? 16 : -10); el('circle', { cx: jx, cy: jy, r: 9, fill: 'url(#jack)', stroke: '#000', opacity: .45 }, g); el('circle', { cx: jx, cy: jy, r: 3.5, fill: '#05070a' }, g); }
    return;
  }
  const pos = {};
  const place = (list, x0, x1, key) => list.forEach((code, i) => {
    const t = list.length === 1 ? 0.5 : i / (list.length - 1);
    pos[key + code] = [x0 + (x1 - x0) * t, y + 62 + (i % 2 ? 26 : 0)];
  });
  place(srcs, x + 50, x + (dsts.length ? 220 : w - 50), 's');
  place(dsts, x + 290, x + w - 46, 'd');
  // cables first (behind the jacks): sagging Freyja cables, coloured per routing
  rows.forEach((q, i) => {
    const [x1, y1] = pos['s' + q.src], [x2, y2] = pos['d' + q.dst];
    const col = RB[(q.r * 3 + q.d) % RB.length];
    const sag = 22 + Math.abs(x2 - x1) * 0.08;
    const d = `M${x1} ${y1} C${x1 + (x2 - x1) * 0.25} ${Math.max(y1, y2) + sag} ${x2 - (x2 - x1) * 0.25} ${Math.max(y1, y2) + sag} ${x2} ${y2}`;
    const cg = el('g', { class: 'cable', tabindex: 0, role: 'slider', 'aria-label': `${SRC[q.src] || q.src} to ${DST[q.dst] || q.dst}` }, g);
    el('path', { d, fill: 'none', stroke: '#000', 'stroke-width': 7, 'stroke-opacity': .55, filter: 'url(#cdrop)' }, cg);
    const body = el('path', { d, fill: 'none', stroke: col, 'stroke-width': 3 + Math.abs(q.amt) * 2.5, 'stroke-linecap': 'round', opacity: 0.45 + Math.abs(q.amt) * 0.55, filter: 'url(#glowS)' }, cg);
    el('path', { d, fill: 'none', stroke: '#fff', 'stroke-width': 1, 'stroke-opacity': .35, transform: 'translate(0 -1)' }, cg);
    el('path', { d, fill: 'none', stroke: 'transparent', 'stroke-width': 16 }, cg);
    const id = `amount_${q.d - 1}_row_${q.r}`;
    const fmt = () => `${SRC[q.src] || q.src} → ${DST[q.dst] || q.dst}  ${get(id) > 0 ? '+' : ''}${Math.round(get(id) * 100)}%`;
    let acc = 0;
    draggable(cg, {
      onDown(e) { acc = get(id); tip(fmt(), e); },
      onDelta(dx, dy, e) { acc = clamp(acc - dy / panelScale / 160, -1, 1); set(id, Math.round(acc * 100) / 100); body.setAttribute('stroke-width', 3 + Math.abs(acc) * 2.5); body.setAttribute('opacity', 0.45 + Math.abs(acc) * 0.55); tip(fmt(), e); },
      onUp() { tip(null); },
      onDbl() { set(`dest_${q.d}_row_${q.r}`, 0); tip(null); drawMod(); },
    });
    cg.addEventListener('pointerenter', (e) => tip(fmt(), e));
    cg.addEventListener('pointerleave', () => tip(null));
  });
  const jack = (code, key, names) => {
    const [jx, jy] = pos[key + code];
    el('circle', { cx: jx, cy: jy, r: 10, fill: 'url(#jack)', stroke: '#000' }, g);
    el('circle', { cx: jx, cy: jy, r: 4, fill: '#05070a' }, g);
    el('text', { x: jx, y: jy - 16, class: 'jl' }, g).textContent = names[code] || code;
  };
  srcs.forEach((s) => jack(s, 's', SRC));
  dsts.forEach((d) => jack(d, 'd', DST));
}

const FX = [
  ['DRIVE', 'dist_on', 'dist_boost', RB[0]],
  ['PHASE', 'phaser_on', 'phaser_drywet', RB[2]],
  ['CHORUS', 'chorus_on', 'chorus_drywet', RB[3]],
  ['DELAY', 'delay_on', 'delay_wet', RB[5]],
  ['PLATE', 'reverb_on', 'rev_drywet', RB[7]],
];
function buildFx(svg, x, y) {
  const w = 412, h = 140;
  card(svg, x, y, w, h);
  linkTo(svg, x + 12, y + 8, 40, 26, 6, el('text', { x: x + 20, y: y + 26, class: 'ttl' }, svg)).textContent = 'FX';
  ui.fx = FX.map(([lab, on, amt, col], i) => {
    const cx = x + 52 + i * 77, cy = y + 74;
    const led = el('circle', { cx: cx + 30, cy: cy - 32, r: 3 }, svg);
    const kk = knob(svg, cx, cy, 52, { label: lab, aria: lab.toLowerCase(), min: 0, max: 1, def: 0, color: col,
      get: () => (get(on) > 0.5 ? get(amt) : 0),
      set: (v) => { if (v <= 0.001) set(on, 0); else { if (get(on) < 0.5) set(on, 1); set(amt, v); } },
      after: () => refresh(),
      fmt: (v) => (v <= 0.001 ? 'off' : `${Math.round(v * 100)}%`) });
    return { led, on, col, kk };
  });
}

// ------------------------------------------------------------------ keyboard deck
const keyEls = {};
function buildDeck(svg) {
  const y0 = 898;
  el('rect', { x: 54, y: y0, width: 1332, height: 118, rx: 10, fill: '#07090d', stroke: '#000' }, svg);
  ui.bend = wheel(svg, 74, y0 + 10, 'BEND', true);
  ui.modWheel = wheel(svg, 128, y0 + 10, 'MOD', false);
  // octave keys
  ui.octLeds = [];
  [['−', -1], ['+', 1]].forEach(([t, d], i) => {
    const bx = 182, by = y0 + 16 + i * 46, b = el('g', {}, svg);
    el('rect', { x: bx, y: by, width: 34, height: 34, rx: 2, fill: 'url(#keyface)', stroke: '#0e0f10' }, b);
    el('text', { x: bx + 17, y: by + 23, class: 'seg', style: 'font-size:18px' }, b).textContent = t;
    clickable(b, d < 0 ? 'Octave down' : 'Octave up', () => { octave = clamp(octave + d, -2, 2); refresh(); });
  });
  for (let i = 0; i < 5; i++) ui.octLeds.push(el('circle', { cx: 228, cy: y0 + 22 + i * 19, r: 3 }, svg));
  keyboard(svg, 244, y0 + 6, 1130, 106);
}
function wheel(p, wx, wy, lab, spring) {
  const g = el('g', { class: 'fader', role: 'slider', 'aria-label': `${lab} wheel`, 'aria-valuemin': spring ? -1 : 0, 'aria-valuemax': spring ? 1 : 127, tabindex: 0 }, p);
  el('rect', { x: wx, y: wy, width: 40, height: 98, rx: 6, fill: '#050608', stroke: '#2a2e35' }, g);
  el('rect', { x: wx + 6, y: wy + 6, width: 28, height: 86, rx: 5, fill: 'url(#wheel)' }, g);
  const ribs = el('g', {}, g);
  const mark = el('rect', { x: wx + 6, width: 28, height: 5, rx: 2, fill: spring ? '#e6eefb' : '#e879f9', filter: 'url(#glowS)' }, g);
  let pos = spring ? 0.5 : 0;
  const draw = () => {
    ribs.innerHTML = '';
    for (let k = 0; k < 12; k++) { const yy = wy + 9 + ((k * 7.4 + pos * 40) % 82); el('line', { x1: wx + 8, x2: wx + 32, y1: yy, y2: yy, stroke: '#000', 'stroke-opacity': .5 }, ribs); }
    mark.setAttribute('y', wy + 6 + 86 * (1 - pos) - 2.5);
  };
  const value = () => spring ? (pos - 0.5) * 2 : Math.round(pos * 127);
  const send = () => E.post({ t: spring ? 'bend' : 'mw', v: value() });
  const move = (next) => {
    pos = clamp(next, 0, 1);
    draw();
    g.setAttribute('aria-valuenow', value().toFixed(spring ? 2 : 0));
    send();
  };
  draggable(g, {
    onDelta(dx, dy) { move(pos - dy / 86 / panelScale); },
    onUp() { if (spring) move(0.5); },
  });
  g.addEventListener('keydown', (e) => {
    const step = e.key === 'ArrowUp' ? 1 : e.key === 'ArrowDown' ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    startAudio();
    move(pos + step * (e.shiftKey ? 1 / 127 : 8 / 127));
  });
  if (spring) {
    g.addEventListener('keyup', (e) => {
      if (e.key === 'ArrowUp' || e.key === 'ArrowDown') move(0.5);
    });
    g.addEventListener('blur', () => move(0.5));
  }
  move(pos);
  return { setValue: (v) => move(spring ? (v + 1) / 2 : v / 127), send };
}
const held = new Set();
function noteOn(n, v = 100) { startAudio(); if (held.has(n)) return; held.add(n); E.post({ t: 'on', n, v }); paintKey(n, true); }
function noteOff(n) { if (!held.has(n)) return; held.delete(n); E.post({ t: 'off', n }); paintKey(n, false); }
function paintKey(n, down) {
  const k = keyEls[n]; if (!k) return;
  k.body.setAttribute('transform', down ? 'translate(0 2)' : '');
  k.led.setAttribute('opacity', down ? 1 : 0); k.led.setAttribute('fill', RB[n % RB.length]);
}
function keyboard(p, kx0, ky0, kw, kh) {
  const nwhite = 29, ww = kw / nwhite, base = 36;
  const g = el('g', { 'aria-label': 'Keyboard' }, p);
  const whiteSemis = [0, 2, 4, 5, 7, 9, 11], blacks = [];
  for (let k = 0; k < nwhite; k++) {
    const n = base + Math.floor(k / 7) * 12 + whiteSemis[k % 7], x = kx0 + k * ww;
    const body = el('g', {}, g);
    el('rect', { x: x + .6, y: ky0, width: ww - 1.2, height: kh, rx: 3, fill: 'url(#white)', stroke: '#6b7080', 'stroke-width': .6 }, body);
    const led = el('rect', { x: x + 5, y: ky0 + kh - 14, width: ww - 10, height: 4, rx: 2, filter: 'url(#glowS)', opacity: 0 }, body);
    body.dataset.note = n; keyEls[n] = { body, led };
    if ([0, 1, 3, 4, 5].includes(k % 7) && k < nwhite - 1) blacks.push([n + 1, kx0 + (k + 1) * ww - ww * 0.3]);
  }
  for (const [n, x] of blacks) {
    const body = el('g', {}, g);
    el('rect', { x, y: ky0, width: ww * 0.6, height: kh * 0.62, rx: 2.5, fill: 'url(#black)', stroke: '#000' }, body);
    el('rect', { x: x + 2, y: ky0 + 2, width: ww * 0.6 - 4, height: kh * 0.62 - 12, rx: 2, fill: '#fff', opacity: .06 }, body);
    const led = el('rect', { x: x + 3, y: ky0 + kh * 0.62 - 7, width: ww * 0.6 - 6, height: 3, rx: 1.5, filter: 'url(#glowS)', opacity: 0 }, body);
    body.dataset.note = n; keyEls[n] = { body, led };
  }
  el('rect', { x: kx0, y: ky0, width: kw, height: 3, fill: '#000', opacity: .6 }, g);
  let ptrNote = null;
  const noteAt = (e) => { const t = document.elementFromPoint(e.clientX, e.clientY); const b = t && t.closest('[data-note]'); return b ? +b.dataset.note : null; };
  g.addEventListener('pointerdown', (e) => {
    g.setPointerCapture(e.pointerId);
    const n = noteAt(e); if (n == null) return;
    ptrNote = n; noteOn(n, 100);
    const mv = (ev) => { const m = noteAt(ev); if (m != null && m !== ptrNote) { noteOff(ptrNote); ptrNote = m; noteOn(m, 100); } };
    const up = () => { if (ptrNote != null) noteOff(ptrNote); ptrNote = null; g.removeEventListener('pointermove', mv); g.removeEventListener('pointerup', up); g.removeEventListener('pointercancel', up); };
    g.addEventListener('pointermove', mv); g.addEventListener('pointerup', up); g.addEventListener('pointercancel', up);
  });
}
const KEYMAP = 'zsxdcvgbhnjm,l.;/'.split(''), KEYMAP2 = 'q2w3er5t6y7ui9o0p'.split('');
let octave = 0;
const keyNote = {};
window.addEventListener('keydown', (e) => {
  if (e.target.tagName === 'INPUT' || e.metaKey || e.ctrlKey || e.altKey) return;
  if (e.key === 'Escape') { closeLibrary(); document.getElementById('menu').style.display = 'none'; return; }
  if (e.repeat) { if (keyNote[e.code] !== undefined) e.preventDefault(); return; }
  const k = e.key.toLowerCase();
  let n = null, i = KEYMAP.indexOf(k);
  if (i >= 0) n = 48 + octave * 12 + i;
  i = KEYMAP2.indexOf(k); if (i >= 0) n = 60 + octave * 12 + i;
  if (n != null && !document.activeElement.closest?.('#lib')) { keyNote[e.code] = n; noteOn(n, 100); e.preventDefault(); }
});
window.addEventListener('keyup', (e) => { const n = keyNote[e.code]; if (n !== undefined) { delete keyNote[e.code]; noteOff(n); } });
window.addEventListener('blur', () => { for (const n of [...held]) noteOff(n); });

// ------------------------------------------------------------------ refresh (model -> panel)
function refresh() {
  const P0 = E.meta.presets;
  vfd.idx.textContent = curPreset >= 0 ? String(curPreset + 1).padStart(3, '0') : 'USR';
  let nm = (curPreset >= 0 ? P0[curPreset][1] : curName).replace(/\s*\[[^\]]*\]\s*$/, '').toUpperCase();
  vfd.name.textContent = nm;
  while (nm.length > 4 && vfd.name.getComputedTextLength() > 228) { nm = nm.slice(0, -1); vfd.name.textContent = nm.trimEnd() + '…'; }
  vfd.cat.textContent = (curPreset >= 0 ? P0[curPreset][0] : 'USER PATCH').toUpperCase();
  keysUi.forEach((k) => { const on = k.on(); k.led.setAttribute('fill', on ? VFD_C : '#2a2030'); k.led.setAttribute('filter', on ? 'url(#glowS)' : ''); k.t.setAttribute('class', on ? 'seg on' : 'seg'); });
  ui.osc.forEach((u, o) => {
    const k = (s) => `osc${o + 1}_${s}`, type = get(k('type'));
    u.typeT.textContent = ((OSC_TYPES.find((t) => t[0] === type) || [0, 'OFF'])[1]) + '  ▾';
    const analog = type === 2;
    u.waveG.style.display = analog ? '' : 'none';
    const sel = [3, 4, 5, 6, 7, 8].includes(type);
    u.selG.style.display = sel ? '' : 'none';
    if (analog) u.wbtn.forEach((b, i) => { const on = get(k('analog_wave')) === i; b.r.setAttribute('stroke', on ? OSC_C[o] : '#262e3b'); b.pth.setAttribute('stroke', on ? OSC_C[o] : '#8fa0bb'); b.r.setAttribute('filter', on ? 'url(#glowS)' : ''); });
    if (sel) {
      let s = '';
      if (type === 3 || type === 4) { const row = E.meta.wt2d[clamp(Math.round(get(k('wavetable'))) - 1, 0, 34)]; s = (E.meta.wtNames[row[0]] || '').replace(/[_]/g, ' ').replace(/\s*\d+$/, ''); }
      else if (type === 6) s = `CHIP ${Math.round(get(k('chipwave')))}`;
      else if (type === 5) s = 'VECTOR';
      else s = `${get(k('carrier_ratio'))} : ${get(k('modulator_ratio'))}`;
      u.selT.textContent = s.toUpperCase().slice(0, 14);
    }
    const [id, mn, mx, lab, map, fmt] = oscShape(o);
    Object.assign(u.shape, { id, min: mn, max: mx, map, fmt });
    u.kn[1].setLabel(lab);
    u.kn.forEach((kk) => (kk.enabled = type !== 1));
  });
  ui.fil.forEach((u, f) => {
    const type = get(`fil${f + 1}_type`);
    u.typeT.textContent = ((FIL_TYPES.find((t) => t[0] === type) || [0, '—'])[1]) + '  ▾';
    u.kn.forEach((kk) => (kk.enabled = type !== 1));
  });
  ui.envTitle.textContent = ENV_NAMES[envSel - 1];
  ui.envTabs.forEach((t, i) => { const on = envSel === i + 1; t.r.setAttribute('stroke', on ? AMP_C : '#262e3b'); t.tx.setAttribute('class', on ? 'seg on' : 'seg'); });
  ui.lfoTabs.forEach((t, i) => { const on = lfoSel === i + 1; t.r.setAttribute('stroke', on ? LFO_C : '#262e3b'); t.tx.setAttribute('class', on ? 'seg on' : 'seg'); });
  ui.fx.forEach((f) => { const on = get(f.on) > 0.5; f.led.setAttribute('fill', on ? f.col : '#1a1f29'); f.led.setAttribute('filter', on ? 'url(#glowS)' : ''); });
  ui.octLeds.forEach((l, i) => { const on = i === octave + 2; l.setAttribute('fill', on ? VFD_C : '#1a1f29'); l.setAttribute('filter', on ? 'url(#glowS)' : ''); });
  updaters.forEach((u) => u.fn());
  for (const h of refreshHooks) h();
  drawMod();
  drawStatic();
}
let staticSig = '';
function drawStatic() {
  // filter curves + envelope shape only change with the patch
  ui.fil.forEach((u, f) => laser(u.L, filterPts(f), { gain: 0.95, base: u.L.h * 0.62, bright: get(`fil${f + 1}_type`) === 1 ? 0.35 : 1 }));
  const a = get(`env${envSel}_attack`), d = get(`env${envSel}_decay`), s = get(`env${envSel}_sustain`), r = get(`env${envSel}_release`);
  const tw = (t) => 0.06 + 0.94 * Math.log10(1 + t * 100) / Math.log10(1001);
  const ta = tw(a), td = tw(d), tr = tw(r), hold = 0.5, tot = ta + td + hold + tr;
  const pts = [], N = 160;
  for (let i = 0; i <= N; i++) {
    const t = i / N * tot;
    let v;
    if (t < ta) v = Math.pow(t / ta, 0.7);
    else if (t < ta + td) v = s + (1 - s) * Math.exp(-4 * (t - ta) / td);
    else if (t < ta + td + hold) v = s + (1 - s) * Math.exp(-4);
    else v = (s + (1 - s) * Math.exp(-4)) * Math.exp(-5 * (t - ta - td - hold) / tr);
    pts.push([i / N, v * 2 - 1]);
  }
  laser(ui.envL, pts, { gain: 0.9 });
}

// ------------------------------------------------------------------ animation
let peak = 0, voices = 0, arpStep = -1, lastT = 0, phase = 0;
function animate(now) {
  const dt = Math.min(0.05, (now - lastT) / 1000 || 0); lastT = now;
  const act = held.size > 0 || voices > 0;
  phase += dt * (act ? 0.35 : 0.06);
  const lvl = clamp(peak * 1.6, 0, 1);
  if (curPage === 0) for (let o = 0; o < 3; o++) {
    const w = oscPts(o), L = ui.osc[o].L;
    if (w.off || !w.f) { laser(L, w.pts, { bright: 0.25 }); continue; }
    const type = get(`osc${o + 1}_type`);
    let pts = w.pts;
    if (type === 15 || act) {
      // live: scroll the wave through the lens, noise re-seeds every frame
      const N = 300, out = [], sh = phase * (o + 1) * 0.7;
      let mx = 1e-6; const ys = [];
      for (let i = 0; i <= N; i++) { const y = type === 15 ? (Math.random() * 2 - 1) * 0.8 : w.f(i / N * 3 + sh); ys.push(y); mx = Math.max(mx, Math.abs(y)); }
      for (let i = 0; i <= N; i++) out.push([i / N, ys[i] * 0.92 / mx]);
      pts = out;
    }
    const vol = get(`osc${o + 1}_vol`);
    laser(L, pts, { bright: vol <= -59.9 ? 0.3 : act ? 0.75 + lvl * 0.25 : 0.8, gain: 0.95 });
  }
  for (const h of animHooks) h(now, act, lvl);
  // LFO lens
  if (curPage === 0) {
  const sel = Math.round(get(`lfo${lfoSel}_wave`)), rate = get(`lfo${lfoSel}_freq`);
  const t = lfoTable(sel), lp = [], sh = (now / 1000) * Math.min(rate, 4) * 0.5;
  if (sel === 7) { let seed = Math.floor(sh * 6); for (let i = 0; i <= 120; i++) { const q = Math.floor(i / 120 * 6 + sh * 6) ; const r = Math.sin(q * 91.7) * 43758.5; lp.push([i / 120, (r - Math.floor(r)) * 1.8 - 0.9]); } void seed; }
  else for (let i = 0; i <= 160; i++) lp.push([i / 160, rd(t, i / 160 * 2 + sh) * 0.9]);
  laser(ui.lfoL, lp, { gain: 0.95 });
  }
  // VFD status line + arp LEDs
  vfd.st.textContent = `${voices ? `${voices} VOICES` : 'READY'}  ·  ${curPreset >= 0 ? curPreset + 1 : '—'} / ${E.meta.presets.length}`;
  requestAnimationFrame(animate);
}

// ------------------------------------------------------------------ presets + library
function loadPreset(i) {
  const n = E.ui.fr_preset_json(i);
  applyPatch(E.io(n));
  curPreset = i; curOdin = null;
  E.post({ t: 'pre', i });
  refresh(); highlightLibrary();
  try { localStorage.setItem('freyja.preset', String(i)); } catch (_) { /* private mode */ }
}
function stepPreset(dir) { const n = E.meta.presets.length; loadPreset(((curPreset < 0 ? 0 : curPreset) + dir + n) % n); }
function loadOdinBytes(bytes, name) {
  const p = E.ui.fr_io(bytes.length);
  new Uint8Array(E.mem(), p, bytes.length).set(bytes);
  const n = E.ui.fr_load_odin();
  if (!n) return false;
  const js = E.io(n);
  applyPatch(js);
  curPreset = -1; curOdin = bytes; curName = js._name || name.replace(/\.odin$/i, '');
  E.post({ t: 'odin', bytes });
  refresh(); highlightLibrary();
  return true;
}
function openLibrary() { document.getElementById('lib').hidden = false; highlightLibrary(true); document.getElementById('libSearch').focus(); }
function closeLibrary() { document.getElementById('lib').hidden = true; }
let libCat = null;
function buildLibrary() {
  const P0 = E.meta.presets, cats = [...new Set(P0.map((p) => p[0]))];
  const catsEl = document.getElementById('libCats'), grid = document.getElementById('libGrid'), search = document.getElementById('libSearch');
  const colorOf = (c) => RB[cats.indexOf(c) % RB.length];
  const show = () => {
    const q = search.value.trim().toLowerCase();
    grid.innerHTML = '';
    P0.forEach(([cat, name], i) => {
      if (q ? !(name.toLowerCase().includes(q) || cat.toLowerCase().includes(q)) : libCat && cat !== libCat) return;
      const b = document.createElement('button');
      b.className = 'cell'; b.dataset.i = i;
      const m = name.match(/\s*\[([^\]]*)\]\s*$/);
      b.innerHTML = '<i></i><span></span><em></em>';
      b.querySelector('i').style.color = colorOf(cat); b.querySelector('i').style.background = colorOf(cat);
      b.querySelector('span').textContent = name.replace(/\s*\[[^\]]*\]\s*$/, '');
      b.querySelector('em').textContent = m ? m[1] : (q || !libCat ? cat : '');
      b.onclick = () => { startAudio(); loadPreset(i); };
      b.ondblclick = () => closeLibrary();
      grid.appendChild(b);
    });
    highlightLibrary();
  };
  const renderCats = () => {
    catsEl.innerHTML = '';
    [null, ...cats].forEach((c) => {
      const b = document.createElement('button');
      b.className = 'chip' + (c === libCat ? ' on' : '');
      b.textContent = c ? c.toUpperCase() : 'ALL';
      b.onclick = () => { libCat = c; search.value = ''; renderCats(); show(); };
      catsEl.appendChild(b);
    });
  };
  buildLibrary.setCat = (c) => { libCat = c; renderCats(); show(); };
  search.oninput = show;
  search.onkeydown = (e) => { if (e.key === 'Enter') { const f = grid.querySelector('.cell'); if (f) { loadPreset(+f.dataset.i); closeLibrary(); } } };
  document.getElementById('libClose').onclick = closeLibrary;
  document.getElementById('lib').addEventListener('pointerdown', (e) => { if (e.target.id === 'lib') closeLibrary(); });
  document.getElementById('libInit').onclick = () => {
    if (edited.size && !window.confirm('Reset to the Odin init patch and discard your edits?')) return;
    const len = E.ui.fr_init_patch();
    const bytes = new Uint8Array(E.mem(), E.ui.fr_io_ptr(), len).slice();
    if (loadOdinBytes(bytes, 'Init Patch')) {
      ui.bend.setValue(0);
      ui.modWheel.setValue(0);
      closeLibrary();
    }
  };
  document.getElementById('libLoad').onclick = () => document.getElementById('odinFile').click();
  document.getElementById('odinFile').onchange = async (e) => {
    const f = e.target.files[0]; if (!f) return;
    const ok = loadOdinBytes(new Uint8Array(await f.arrayBuffer()), f.name);
    document.getElementById('libMsg').textContent = ok ? 'LOADED' : 'NOT AN ODIN PATCH';
    e.target.value = '';
  };
  renderCats(); show();
}
function highlightLibrary(scroll) {
  const grid = document.getElementById('libGrid'); if (!grid) return;
  if (scroll && curPreset >= 0 && buildLibrary.setCat && !document.getElementById('libSearch').value) {
    const c = E.meta.presets[curPreset][0];
    if (libCat !== c) buildLibrary.setCat(c);
  }
  grid.querySelectorAll('.cell').forEach((c) => {
    const on = +c.dataset.i === curPreset;
    c.classList.toggle('on', on);
    if (on && scroll) c.scrollIntoView({ block: 'center' });
  });
}
function initDrop() {
  const d = document.getElementById('drop');
  window.addEventListener('dragover', (e) => { e.preventDefault(); d.style.display = 'flex'; });
  window.addEventListener('dragleave', (e) => { if (e.target === d) d.style.display = 'none'; });
  window.addEventListener('drop', async (e) => {
    e.preventDefault(); d.style.display = 'none';
    const f = e.dataTransfer.files[0]; if (!f) return;
    startAudio();
    loadOdinBytes(new Uint8Array(await f.arrayBuffer()), f.name);
  });
}

// ------------------------------------------------------------------ audio
async function startAudio() {
  if (E.started) { if (E.ctx && E.ctx.state === 'suspended') E.ctx.resume(); return; }
  E.started = true;
  try {
    const ctx = new AudioContext({ latencyHint: 'interactive' });
    await ctx.audioWorklet.addModule('worklet.js');
    const node = new AudioWorkletNode(ctx, 'freyja', { numberOfInputs: 0, outputChannelCount: [2] });
    const an = ctx.createAnalyser(); an.fftSize = 2048;
    node.connect(an); an.connect(ctx.destination);
    E.ctx = ctx; E.node = node; E.analyser = an;
    node.port.onmessage = (e) => { if (e.data.t === 'st') { peak = e.data.peak; voices = e.data.voices; arpStep = e.data.arp; } };
    node.port.postMessage({ t: 'init', wasm: E.wasm });
    // bring the audio instance to the patch on screen, then replay edits
    if (curPreset >= 0) E.post({ t: 'pre', i: curPreset }); else if (curOdin) E.post({ t: 'odin', bytes: curOdin });
    for (const id of edited) E.post({ t: 'p', id, v: S[id] });
    ui.bend.send();
    ui.modWheel.send();
    for (const n of held) E.post({ t: 'on', n, v: 100 });
  } catch (err) {
    E.started = false;
    vfd.cat.textContent = 'AUDIO UNAVAILABLE';
    console.error(err);
  }
}
function initMidi() {
  if (!navigator.requestMIDIAccess) return;
  navigator.requestMIDIAccess().then((m) => {
    const bind = () => m.inputs.forEach((inp) => (inp.onmidimessage = (ev) => {
      const [st, a, b] = ev.data, t = st & 0xf0;
      if (t === 0x90 && b > 0) noteOn(a, b);
      else if (t === 0x80 || (t === 0x90 && b === 0)) noteOff(a);
      else if (t === 0xb0 && a === 1) ui.modWheel.setValue(b);
      else if (t === 0xb0 && a === 64) E.post({ t: 'sus', v: b >= 64 ? 1 : 0 });
      else if (t === 0xb0 && (a === 120 || a === 123)) E.post({ t: 'panic' });
      else if (t === 0xe0) ui.bend.setValue((((b << 7) | a) - 8192) / 8192);
      else if (t === 0xd0) E.post({ t: 'at', v: a });
    }));
    bind(); m.onstatechange = bind;
  }).catch(() => {});
}
function fit() {
  const s = Math.min(window.innerWidth / W, window.innerHeight / H);
  panelScale = s;
  document.getElementById('stage').style.transform = `translate(-50%,-50%) scale(${s})`;
}

async function main() {
  const bytes = await (await fetch('freyja_rt.wasm')).arrayBuffer();
  E.wasm = bytes;
  const { instance } = await WebAssembly.instantiate(bytes, {});
  E.ui = instance.exports;
  E.ui.fr_init(48000);
  E.meta = JSON.parse(new TextDecoder().decode(new Uint8Array(E.mem(), E.ui.fr_meta_ptr(), E.ui.fr_meta_len())));
  for (const [id, mn, mx, def, st] of E.meta.params) P[id] = [mn, mx, def, st];
  buildPanel();
  buildLibrary();
  let first = E.meta.presets.findIndex((p) => p[1].startsWith('Arp Charger'));
  try { const s = localStorage.getItem('freyja.preset'); if (s !== null && E.meta.presets[+s]) first = +s; } catch (_) { /* ignore */ }
  loadPreset(Math.max(0, first));
  let pgi = 0; try { pgi = +(localStorage.getItem('freyja.page') || 0); } catch (_) { /* ignore */ }
  pages.forEach((p) => { if (p.index !== 0) p.g.style.visibility = 'hidden'; });
  if (pgi > 0) goPage(pgi);
  fit(); window.addEventListener('resize', fit);
  document.addEventListener('pointerdown', () => startAudio(), { once: true });
  initDrop();
  initMidi();
  requestAnimationFrame(animate);
}
main();
