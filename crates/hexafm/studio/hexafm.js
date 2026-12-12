// SPDX-License-Identifier: GPL-3.0-or-later
// SYMP HexaFM studio: photoreal 80s panel driving the Rust engine (hexafm_rt.wasm).
'use strict';
const OPC = ['#ff3b5c', '#ff9f1c', '#ffe14d', '#3ef08a', '#33c9ff', '#a77bff'];
const W = 1440, H = 1040, NS = 'http://www.w3.org/2000/svg';
const ALG = [
  [0xc1, 0x11, 0x11, 0x14, 0x01, 0x14], [0x01, 0x11, 0x11, 0x14, 0xc1, 0x14], [0xc1, 0x11, 0x14, 0x01, 0x11, 0x14], [0xc1, 0x11, 0x94, 0x01, 0x11, 0x14],
  [0xc1, 0x14, 0x01, 0x14, 0x01, 0x14], [0xc1, 0x94, 0x01, 0x14, 0x01, 0x14], [0xc1, 0x11, 0x05, 0x14, 0x01, 0x14], [0x01, 0x11, 0xc5, 0x14, 0x01, 0x14],
  [0x01, 0x11, 0x05, 0x14, 0xc1, 0x14], [0x01, 0x05, 0x14, 0xc1, 0x11, 0x14], [0xc1, 0x05, 0x14, 0x01, 0x11, 0x14], [0x01, 0x05, 0x05, 0x14, 0xc1, 0x14],
  [0xc1, 0x05, 0x05, 0x14, 0x01, 0x14], [0xc1, 0x05, 0x11, 0x14, 0x01, 0x14], [0x01, 0x05, 0x11, 0x14, 0xc1, 0x14], [0xc1, 0x11, 0x02, 0x25, 0x05, 0x14],
  [0x01, 0x11, 0x02, 0x25, 0xc5, 0x14], [0x01, 0x11, 0x11, 0xc5, 0x05, 0x14], [0xc1, 0x14, 0x14, 0x01, 0x11, 0x14], [0x01, 0x05, 0x14, 0xc1, 0x14, 0x14],
  [0x01, 0x14, 0x14, 0xc1, 0x14, 0x14], [0xc1, 0x14, 0x14, 0x14, 0x01, 0x14], [0xc1, 0x14, 0x14, 0x01, 0x14, 0x04], [0xc1, 0x14, 0x14, 0x14, 0x04, 0x04],
  [0xc1, 0x14, 0x14, 0x04, 0x04, 0x04], [0xc1, 0x05, 0x14, 0x01, 0x14, 0x04], [0x01, 0x05, 0x14, 0xc1, 0x14, 0x04], [0x04, 0xc1, 0x11, 0x14, 0x01, 0x14],
  [0xc1, 0x14, 0x01, 0x14, 0x04, 0x04], [0x04, 0xc1, 0x11, 0x14, 0x04, 0x04], [0xc1, 0x14, 0x04, 0x04, 0x04, 0x04], [0xc4, 0x04, 0x04, 0x04, 0x04, 0x04],
];
const NOTE = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
const f1 = (x) => Math.round(x * 10) / 10;

// ------------------------------------------------------------------ engine bridge
const E = {
  ui: null,       // main-thread instance: the model the panel reads
  node: null,     // AudioWorkletNode (the instance you hear)
  ctx: null, analyser: null, meta: null, wasm: null, started: false,
  mem() { return this.ui.memory.buffer; },
  post(m) { if (this.node) this.node.port.postMessage(m); },
  get(id) { return this.ui.hx_get_param(id); },
  set(id, v) { this.ui.hx_set_param(id, v); this.post({ t: 'p', id, v }); },
  preset(i) { this.ui.hx_load_preset(i); this.post({ t: 'pre', i }); },
  name() { const b = new Uint8Array(this.mem(), this.ui.hx_voice_ptr() + 145, 10); let s = ''; for (const c of b) s += c >= 32 && c < 127 ? String.fromCharCode(c) : ' '; return s.trim() || 'INIT VOICE'; },
};

function el(tag, attrs, parent) {
  const e = document.createElementNS(NS, tag);
  if (attrs) for (const k in attrs) e.setAttribute(k, attrs[k]);
  if (parent) parent.appendChild(e);
  return e;
}

// ------------------------------------------------------------------ drag helper
function draggable(target, { onDelta, onDown, onUp, onDbl }) {
  target.style.cursor = 'ns-resize';
  target.addEventListener('pointerdown', (ev) => {
    ev.preventDefault();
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

// ------------------------------------------------------------------ knob
const updaters = [];
function knob(p, cx, cy, s, opt) {
  const g = el('g', { class: 'knob', tabindex: 0, role: 'slider', 'aria-label': opt.label || 'knob' }, p);
  const r = s / 2, ra = r * 0.92;
  el('ellipse', { cx, cy: cy + r * 0.16, rx: r * 0.82, ry: r * 0.78, fill: '#000', opacity: .55, filter: 'url(#soft)' }, g);
  const pt = (a, rr) => [cx + rr * Math.cos(a), cy + rr * Math.sin(a)];
  const [x0, y0] = pt(Math.PI * 0.75, ra), [x1, y1] = pt(Math.PI * 2.25, ra);
  el('path', { d: `M${x0} ${y0} A${ra} ${ra} 0 1 1 ${x1} ${y1}`, fill: 'none', stroke: '#06070a', 'stroke-width': r * 0.1, 'stroke-linecap': 'round' }, g);
  const arc = el('path', { fill: 'none', 'stroke-width': r * 0.1, 'stroke-linecap': 'round', filter: 'url(#glow)', opacity: .9 }, g);
  const arc2 = el('path', { fill: 'none', stroke: '#fff', 'stroke-width': r * 0.025, 'stroke-linecap': 'round', opacity: .55 }, g);
  el('circle', { cx, cy, r: r * 0.74, fill: 'url(#skirt)' }, g);
  el('circle', { cx, cy, r: r * 0.70, fill: 'none', stroke: '#000', 'stroke-opacity': .55, 'stroke-width': r * 0.07, 'stroke-dasharray': `${r * 0.035} ${r * 0.05}` }, g);
  el('circle', { cx, cy, r: r * 0.56, fill: 'url(#cap)', stroke: '#0b0c0f' }, g);
  el('circle', { cx, cy, r: r * 0.56, fill: 'url(#brush)', opacity: .35 }, g);
  el('ellipse', { cx: cx - r * 0.14, cy: cy - r * 0.2, rx: r * 0.3, ry: r * 0.16, fill: '#fff', opacity: .28 }, g);
  const ind = el('line', { 'stroke-width': Math.max(2, r * 0.08), 'stroke-linecap': 'round', filter: 'url(#glowS)' }, g);
  let lb = null, vl = null;
  if (opt.label) { lb = el('text', { x: cx, y: cy + r + 14, class: 'lb' }, p); lb.textContent = opt.label; }
  if (opt.fmt) vl = el('text', { x: cx, y: cy + r + (opt.label ? 27 : 14), class: 'vl' }, p);
  const { min, max } = opt;
  const k = {
    color: opt.color,
    update() {
      const v = opt.get();
      const t = Math.max(0, Math.min(1, (v - min) / (max - min)));
      const a1 = Math.PI * 0.75 + Math.PI * 1.5 * t;
      const [xv, yv] = pt(a1, ra);
      const d = t > 0.005 ? `M${x0} ${y0} A${ra} ${ra} 0 ${t > 2 / 3 ? 1 : 0} 1 ${xv} ${yv}` : '';
      arc.setAttribute('d', d); arc2.setAttribute('d', d);
      arc.setAttribute('stroke', k.color);
      const [ix, iy] = pt(a1, r * 0.5), [jx, jy] = pt(a1, r * 0.2);
      ind.setAttribute('x1', jx); ind.setAttribute('y1', jy); ind.setAttribute('x2', ix); ind.setAttribute('y2', iy);
      ind.setAttribute('stroke', k.color);
      if (vl) vl.textContent = opt.fmt(v);
      g.setAttribute('aria-valuenow', v);
    },
  };
  let acc = 0;
  const change = (dv) => {
    const step = opt.step || 0;
    let v = opt.get() + dv;
    v = Math.max(min, Math.min(max, v));
    if (step) v = Math.round(v / step) * step;
    opt.set(v); refresh();
  };
  draggable(g, {
    onDown() { acc = opt.get(); },
    onDelta(dx, dy, e) {
      const range = max - min;
      acc += (-dy + dx * 0.3) * range / (e.shiftKey ? 900 : 180);
      acc = Math.max(min, Math.min(max, acc));
      const step = opt.step || 0;
      const v = step ? Math.round(acc / step) * step : acc;
      if (v !== opt.get()) { opt.set(v); refresh(); }
    },
    onDbl() { if (opt.def !== undefined) { opt.set(opt.def); refresh(); } },
  });
  g.addEventListener('wheel', (e) => { e.preventDefault(); change(-Math.sign(e.deltaY) * (opt.step || (max - min) / 100)); }, { passive: false });
  g.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') { change(opt.step || (max - min) / 100); e.preventDefault(); }
    if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') { change(-(opt.step || (max - min) / 100)); e.preventDefault(); }
  });
  updaters.push(k.update);
  return k;
}

// ------------------------------------------------------------------ fader
function fader(p, x, y, h, opt) {
  const g = el('g', { class: 'fader', tabindex: 0, role: 'slider', 'aria-label': opt.label || 'fader' }, p);
  el('rect', { x: x - 4, y, width: 8, height: h, rx: 4, fill: '#050608', stroke: '#2a2d35' }, g);
  const fill = el('rect', { x: x - 2, width: 4, rx: 2, filter: 'url(#glow)' }, g);
  for (let i = 0; i <= 10; i++) el('line', { x1: x + 9, x2: x + (i % 5 ? 12 : 15), y1: y + h * i / 10, y2: y + h * i / 10, stroke: '#596070' }, g);
  const cap = el('g', {}, g);
  el('rect', { x: x - 13, y: -9, width: 26, height: 26, rx: 4, fill: '#000', opacity: .5, filter: 'url(#soft)' }, cap);
  el('rect', { x: x - 13, y: -13, width: 26, height: 26, rx: 3, fill: 'url(#fblack)', stroke: '#000' }, cap);
  el('line', { x1: x - 9, x2: x + 9, y1: -8, y2: -8, stroke: '#fff', 'stroke-opacity': .08 }, cap);
  el('line', { x1: x - 9, x2: x + 9, y1: 8, y2: 8, stroke: '#fff', 'stroke-opacity': .08 }, cap);
  const line = el('line', { x1: x - 10, x2: x + 10, y1: 0, y2: 0, 'stroke-width': 2 }, cap);
  const vl = opt.fmt ? el('text', { x, y: y + h + 24, class: 'vl' }, p) : null;
  const { min, max } = opt;
  const f = {
    color: opt.color,
    update() {
      const v = opt.get(), t = (v - min) / (max - min), fy = y + h * (1 - t);
      fill.setAttribute('y', fy); fill.setAttribute('height', Math.max(0, y + h - fy)); fill.setAttribute('fill', f.color);
      cap.setAttribute('transform', `translate(0 ${fy})`); line.setAttribute('stroke', f.color);
      if (vl) vl.textContent = opt.fmt(v);
    },
  };
  let acc = 0;
  draggable(g, {
    onDown(e) { acc = opt.get(); },
    onDelta(dx, dy, e) {
      acc = Math.max(min, Math.min(max, acc - dy * (max - min) / (e.shiftKey ? h * 4 : h) / panelScale));
      const v = Math.round(acc);
      if (v !== opt.get()) { opt.set(v); refresh(); }
    },
    onDbl() { if (opt.def !== undefined) { opt.set(opt.def); refresh(); } },
  });
  g.addEventListener('wheel', (e) => { e.preventDefault(); opt.set(Math.max(min, Math.min(max, opt.get() - Math.sign(e.deltaY)))); refresh(); }, { passive: false });
  updaters.push(f.update);
  return f;
}

// ------------------------------------------------------------------ glass
function glass(p, x, y, w, h) {
  el('rect', { x: x - 3, y: y - 3, width: w + 6, height: h + 6, rx: 3, fill: 'url(#bezel)' }, p);
  el('rect', { x, y, width: w, height: h, rx: 2, fill: 'url(#crt)', stroke: '#000', 'stroke-width': 2 }, p);
  el('rect', { x: x + 1.5, y: y + 1.5, width: w - 3, height: h - 3, rx: 2, fill: 'none', stroke: '#fff', 'stroke-opacity': .06 }, p);
  el('rect', { x, y, width: w, height: h, rx: 2, fill: 'url(#gridp)', opacity: .5 }, p);
  el('path', { d: `M${x + 14} ${y + 6} H${x + w * 0.6} Q${x + w * 0.3} ${y + h * 0.18} ${x + 10} ${y + h * 0.35} Z`, fill: '#fff', opacity: .035, 'pointer-events': 'none' }, p);
}

// ------------------------------------------------------------------ envelope editor (DX7 4-rate / 4-level)
function envEditor(p, x, y, w, h, color, ids, pitch) {
  // ids: [r1..r4, l1..l4]
  glass(p, x, y, w, h);
  const g = el('g', {}, p);
  const area = el('path', { fill: color, opacity: .12 }, g);
  const line = el('polyline', { fill: 'none', stroke: color, 'stroke-width': 2, filter: 'url(#glowS)' }, g);
  const mid = pitch ? el('line', { x1: x + 6, x2: x + w - 6, stroke: '#fff', 'stroke-opacity': .08 }, g) : null;
  const handles = [0, 1, 2, 3].map((i) => {
    const c = el('circle', { r: 4.2, fill: '#0a0e10', stroke: color, 'stroke-width': 2, class: 'hd' }, g);
    const hit = el('circle', { r: 11, fill: 'transparent', class: 'hd' }, g);
    return { c, hit };
  });
  const pad = 8, iw = w - pad * 2, ih = h - pad * 2;
  const seg = (r) => Math.pow((100 - r) / 100, 1.6) + 0.04;
  let layout = null;
  const e = {
    update() {
      const R = ids.slice(0, 4).map((id) => E.get(id)), L = ids.slice(4).map((id) => E.get(id));
      const s = [seg(R[0]), seg(R[1]), seg(R[2]), 0.55, seg(R[3])];
      const tot = s.reduce((a, b) => a + b, 0);
      const ly = (l) => y + pad + ih * (1 - l / 99);
      let cx = x + pad;
      const pts = [[cx, ly(L[3])]];
      const xs = [];
      for (let i = 0; i < 5; i++) {
        cx += iw * s[i] / tot;
        const lv = i < 3 ? L[i] : i === 3 ? L[2] : L[3];
        pts.push([cx, ly(lv)]);
        xs.push(cx);
      }
      layout = { tot, s };
      line.setAttribute('points', pts.map((q) => q.join(',')).join(' '));
      area.setAttribute('d', `M${x + pad} ${y + h - pad} L${pts.map((q) => q.join(' ')).join(' L')} L${x + w - pad} ${y + h - pad} Z`);
      if (mid) { mid.setAttribute('y1', ly(50)); mid.setAttribute('y2', ly(50)); }
      const hp = [pts[1], pts[2], pts[3], pts[5]];
      handles.forEach((hd, i) => { for (const n of [hd.c, hd.hit]) { n.setAttribute('cx', hp[i][0]); n.setAttribute('cy', hp[i][1]); } });
    },
    setColor(c) { line.setAttribute('stroke', c); area.setAttribute('fill', c); handles.forEach((hd) => hd.c.setAttribute('stroke', c)); },
  };
  handles.forEach((hd, i) => {
    let ar = 0, al = 0;
    draggable(hd.hit, {
      onDown() { ar = E.get(ids[i]); al = E.get(ids[4 + i]); },
      onDelta(dx, dy) {
        ar = Math.max(0, Math.min(99, ar - dx * 0.5 / panelScale));
        al = Math.max(0, Math.min(99, al - dy * 99 / ih / panelScale));
        E.set(ids[i], Math.round(ar)); E.set(ids[4 + i], Math.round(al)); refresh();
      },
    });
    hd.hit.style.cursor = 'move';
  });
  updaters.push(e.update);
  return e;
}

// ------------------------------------------------------------------ algorithm graph
function algGraph(alg) {
  const flags = ALG[alg];
  const writers = [[], [], []];
  const edges = [], carriers = [];
  let fb = -1;
  for (let k = 0; k < 6; k++) {
    const fl = flags[k], op = 6 - k, inb = (fl >> 4) & 3, outb = fl & 3, add = (fl & 4) !== 0;
    if (inb) for (const m of writers[inb]) edges.push([m, op]);
    if ((fl & 0xc0) === 0xc0) fb = op;
    if (outb === 0) carriers.push(op);
    else if (add) writers[outb].push(op);
    else writers[outb] = [op];
  }
  // depth = longest path to a carrier
  const depth = {};
  const d = (op) => {
    if (depth[op] !== undefined) return depth[op];
    if (carriers.includes(op)) return (depth[op] = 0);
    let best = 0;
    for (const [m, c] of edges) if (m === op) best = Math.max(best, d(c) + 1);
    return (depth[op] = best);
  };
  for (let op = 1; op <= 6; op++) d(op);
  return { edges, carriers, fb, depth };
}

function sinePath(x0, y0, x1, y1, cycles, amp, phase) {
  const dx = x1 - x0, dy = y1 - y0, L = Math.hypot(dx, dy) || 1, nx = -dy / L, ny = dx / L;
  let s = '';
  for (let i = 0; i <= 60; i++) {
    const t = i / 60, a = amp * Math.sin(Math.PI * t) * Math.sin(2 * Math.PI * cycles * t + phase);
    s += (i ? ' L' : 'M') + f1(x0 + dx * t + nx * a) + ' ' + f1(y0 + dy * t + ny * a);
  }
  return s;
}

// ------------------------------------------------------------------ panel
let panelScale = 1;
const ops = [];
let algLayer, algNodes = {}, algEdges = [], algCells = [], lcd = {}, engBtns = [], waveBtns = [], vuRects = [], keyEls = {};
let opAmp = [0, 0, 0, 0, 0, 0], peak = 0;

function buildPanel() {
  const svg = document.getElementById('panel');
  const X0 = 84, X1 = W - 84;
  // chassis
  el('rect', { x: 0, y: 0, width: W, height: H, fill: '#0a0b0e' }, svg);
  for (const cx of [10, W - 54]) {
    el('rect', { x: cx, y: 12, width: 44, height: H - 24, rx: 6, fill: 'url(#cheek)', stroke: '#000', 'stroke-width': 2 }, svg);
    el('rect', { x: cx + (cx < 100 ? 12 : 29), y: 40, width: 3, height: H - 80, rx: 1.5, fill: '#000', opacity: .6 }, svg);
  }
  el('rect', { x: 54, y: 12, width: W - 108, height: H - 24, rx: 2, fill: 'url(#metal)', stroke: '#000', 'stroke-width': 2 }, svg);
  el('rect', { x: 54, y: 12, width: W - 108, height: H - 24, rx: 2, fill: 'url(#brushed)' }, svg);
  el('rect', { x: 55, y: 13, width: W - 110, height: 1.5, fill: '#fff', opacity: .12 }, svg);
  OPC.forEach((c, i) => el('rect', { x: 84, y: 99 + i * 1.5, width: W - 168, height: .9, fill: c, opacity: .85 }, svg));
  for (const sx of [64, W - 74]) for (const sy of [24, H - 34]) {
    el('circle', { cx: sx + 5, cy: sy + 5, r: 4.5, fill: 'url(#cap)' }, svg);
    el('path', { d: `M${sx + 2} ${sy + 5}h6`, stroke: '#333', 'stroke-width': 1.2 }, svg);
  }

  // ---------------- header (SYMP family nameplate: brand, descriptor, VFD program display, LED keys)
  const hy = 30;
  el('text', { x: 84, y: 55, class: 'brand' }, svg).textContent = 'HEXAFM';
  el('text', { x: 85, y: 77, class: 'tagl' }, svg).textContent = 'SIX OPERATOR FM SYNTHESIZER  ·  HX-6';
  el('text', { x: 392, y: 53, class: 'symp' }, svg).textContent = 'SYMP';
  OPC.forEach((c, i) => el('circle', { cx: 395 + i * 7.6, cy: 73, r: 2.3, fill: c, filter: 'url(#glowS)' }, svg));
  // VFD (number = previous, name = library, right edge = next)
  const vx = 462, vw = 418, vy = 30;
  el('rect', { x: vx, y: vy, width: vw, height: 56, rx: 3, fill: '#121416' }, svg);
  el('rect', { x: vx + 6, y: vy + 5, width: vw - 12, height: 46, rx: 2, fill: 'url(#vfdglass)' }, svg);
  lcd.idx = el('text', { x: vx + 22, y: vy + 37, class: 'vfd' }, svg);
  lcd.name = el('text', { x: vx + 104, y: vy + 37, class: 'vfd n' }, svg);
  lcd.bank = el('text', { x: vx + vw - 22, y: vy + 21, class: 'vfda' }, svg);
  lcd.alg = el('text', { x: vx + vw - 22, y: vy + 42, class: 'vfda' }, svg);
  el('rect', { x: vx + 6, y: vy + 5, width: vw - 12, height: 46, rx: 2, fill: 'url(#mesh)', opacity: .5, 'pointer-events': 'none' }, svg);
  el('rect', { x: vx + 6, y: vy + 5, width: vw - 12, height: 46, rx: 2, fill: 'url(#vglare)', 'pointer-events': 'none' }, svg);
  [[vx + 6, 86, -1, 'Previous voice'], [vx + 92, vw - 150, 0, 'Open the voice library'], [vx + vw - 58, 52, 1, 'Next voice']].forEach(([zx, zw, dir, lab]) => {
    const z = el('rect', { x: zx, y: vy + 5, width: zw, height: 46, fill: 'transparent', class: 'btn', role: 'button', 'aria-label': lab, tabindex: 0 }, svg);
    const go = () => (dir ? stepPreset(dir) : openLibrary());
    z.addEventListener('click', go);
    z.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); go(); } });
  });
  // engine keys + mono, LED above each key
  ['MODERN', 'MARK I', 'OPL', 'MONO'].forEach((n, i) => {
    const bx = 898 + i * 74, by = 46, bw = 66, bh = 34;
    const b = el('g', { class: 'btn', role: 'button', 'aria-label': n, tabindex: 0 }, svg);
    const led = el('circle', { cx: bx + bw / 2, cy: by - 6, r: 2.8 }, b);
    el('rect', { x: bx, y: by + 3, width: bw, height: bh, rx: 2, fill: '#000', opacity: .5, filter: 'url(#soft)' }, b);
    const r = el('rect', { x: bx, y: by, width: bw, height: bh, rx: 2, fill: 'url(#keyface)', stroke: '#0e0f10', 'stroke-width': .8 }, b);
    el('rect', { x: bx + 1, y: by + 1, width: bw - 2, height: 1.2, fill: '#fff', opacity: .12 }, b);
    const t = el('text', { x: bx + bw / 2, y: by + bh / 2 + 4, class: 'seg' }, b); t.textContent = n;
    const go = () => { if (i < 3) E.set(303, i); else E.set(304, E.get(304) ? 0 : 1); refresh(); };
    b.addEventListener('click', go);
    b.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); go(); } });
    engBtns.push({ r, led, t, i });
  });
  knob(svg, 1222, hy + 26, 40, { label: 'VOLUME', min: 0, max: 1, def: 1, color: '#e8ecf3', get: () => E.get(300), set: (v) => E.set(300, v) });
  knob(svg, 1290, hy + 26, 40, { label: 'CUTOFF', min: 0, max: 1, def: 1, color: '#33c9ff', get: () => E.get(301), set: (v) => E.set(301, v) });
  for (let i = 0; i < 10; i++) vuRects.push(el('rect', { x: 1334, y: hy + 50 - i * 5, width: 14, height: 3.5, rx: 1 }, svg));

  // ---------------- row 1
  const r1y = 114, r1h = 280, ax = X0, aw = 530;
  glass(svg, ax, r1y, aw, r1h);
  el('text', { x: ax + 18, y: r1y + 26, class: 'tag' }, svg).textContent = 'ALGORITHM';
  algLayer = el('g', {}, svg);
  for (let i = 0; i < 32; i++) {
    const sx = ax + 18 + i * 15.6;
    const c = el('rect', { x: sx, y: r1y + r1h - 26, width: 13, height: 13, rx: 3, class: 'btn', 'aria-label': `Algorithm ${i + 1}` }, svg);
    c.addEventListener('click', () => { E.set(134, i); refresh(); });
    algCells.push(c);
  }
  const algHit = el('rect', { x: ax, y: r1y + 30, width: aw, height: r1h - 64, fill: 'transparent' }, svg);
  algHit.addEventListener('wheel', (e) => { e.preventDefault(); E.set(134, (E.get(134) + (e.deltaY > 0 ? 1 : 31)) % 32); refresh(); }, { passive: false });
  const sx_ = ax + aw + 16, sw_ = 440;
  glass(svg, sx_, r1y, sw_, r1h);
  el('text', { x: sx_ + 18, y: r1y + 26, class: 'tag' }, svg).textContent = 'OUTPUT';
  scopeRect = { x: sx_ + 6, y: r1y + 34, w: sw_ - 12, h: r1h - 40 };
  // LFO + pitch EG
  const mx = sx_ + sw_ + 16, mw = X1 - mx;
  el('rect', { x: mx, y: r1y, width: mw, height: r1h, rx: 2, fill: 'url(#panel)', stroke: '#000', 'stroke-width': 1.5 }, svg);
  el('text', { x: mx + 16, y: r1y + 24, class: 'tag' }, svg).textContent = 'LFO';
  const waves = ['M0 8 L5 0 L10 8 L15 0', 'M0 0 L10 8 V0', 'M0 8 L10 0 V8', 'M0 8 V0 H7 V8 H14 V0', 'M0 4 C3 -2 5 -2 7 4 S11 10 14 4', 'M0 6 H3 V1 H6 V7 H9 V3 H12 V5 H14'];
  const wn = ['Triangle', 'Saw down', 'Saw up', 'Square', 'Sine', 'Sample and hold'];
  const bw = (mw - 32) / 6;
  waves.forEach((d, i) => {
    const bx = mx + 16 + i * bw;
    const b = el('g', { class: 'btn', role: 'button', 'aria-label': `LFO ${wn[i]}`, tabindex: 0 }, svg);
    const r = el('rect', { x: bx, y: r1y + 34, width: bw - 6, height: 26, rx: 2, stroke: '#000' }, b);
    const pth = el('path', { d, transform: `translate(${bx + bw / 2 - 10},${r1y + 43})`, 'stroke-width': 1.6, fill: 'none' }, b);
    b.addEventListener('click', () => { E.set(142, i); refresh(); });
    waveBtns.push({ r, pth });
  });
  const lk = [['SPEED', 137], ['DELAY', 138], ['PITCH', 139], ['AMP', 140], ['SENS', 143]];
  lk.forEach(([lab, id], i) => {
    const max = id === 143 ? 7 : 99;
    knob(svg, mx + 16 + (mw - 32) / 10 + i * (mw - 32) / 5, r1y + 100, 40, { label: lab, min: 0, max, step: 1, color: '#33c9ff', def: id === 143 ? 3 : 0, get: () => E.get(id), set: (v) => E.set(id, v), fmt: (v) => String(Math.round(v)) });
  });
  el('line', { x1: mx + 14, x2: mx + mw - 14, y1: r1y + 160, y2: r1y + 160, stroke: '#000', 'stroke-opacity': .6 }, svg);
  el('text', { x: mx + 16, y: r1y + 182, class: 'tag' }, svg).textContent = 'PITCH ENV';
  envEditor(svg, mx + 16, r1y + 192, mw - 32, 76, '#ffe14d', [126, 127, 128, 129, 130, 131, 132, 133], true);

  // ---------------- operators
  const r2y = 408, r2h = 372, gap = 12, tw = (X1 - X0 - gap * 5) / 6;
  for (let i = 0; i < 6; i++) {
    const n = i + 1, b = (6 - n) * 21, x = X0 + i * (tw + gap), c = OPC[i];
    const on = () => E.get(200 + i) > 0.5;
    const col = () => (on() ? c : '#4a4f5a');
    const o = { n, b };
    el('rect', { x, y: r2y, width: tw, height: r2h, rx: 2, fill: 'url(#panel)', stroke: '#000', 'stroke-width': 1.5 }, svg);
    o.bar = el('rect', { x, y: r2y, width: tw, height: 4, rx: 2, fill: c, filter: 'url(#glowS)' }, svg);
    o.num = el('text', { x: x + 16, y: r2y + 44, class: 'opn' }, svg); o.num.textContent = n;
    o.glow = el('circle', { cx: x + tw - 74, cy: r2y + 32, r: 4, filter: 'url(#glow)' }, svg);
    const sw = el('g', { class: 'btn', role: 'switch', 'aria-label': `Operator ${n} on`, tabindex: 0 }, svg);
    el('rect', { x: x + tw - 62, y: r2y + 20, width: 46, height: 24, rx: 12, fill: '#07080a', stroke: '#2a2e35' }, sw);
    o.swk = el('circle', { cy: r2y + 32, r: 9, fill: 'url(#cap)' }, sw);
    sw.addEventListener('click', () => { E.set(200 + i, on() ? 0 : 1); refresh(); });
    o.env = envEditor(svg, x + 12, r2y + 60, tw - 24, 74, c, [b, b + 1, b + 2, b + 3, b + 4, b + 5, b + 6, b + 7], false);
    o.ratio = knob(svg, x + tw * 0.38, r2y + 196, 92, {
      min: 0, max: 31, step: 1, def: 1, color: c, label: null,
      get: () => E.get(b + 18), set: (v) => E.set(b + 18, v),
    });
    o.rtxt = el('text', { x: x + tw * 0.38, y: r2y + 262, class: 'big btn', role: 'button', 'aria-label': `Operator ${n}: switch ratio or fixed frequency`, tabindex: 0 }, svg);
    o.rtxt.addEventListener('click', () => { E.set(b + 17, E.get(b + 17) ? 0 : 1); refresh(); });
    o.rlab = el('text', { x: x + tw * 0.38, y: r2y + 277, class: 'lb' }, svg);
    o.level = fader(svg, x + tw - 34, r2y + 150, 120, { min: 0, max: 99, def: 99, color: c, get: () => E.get(b + 16), set: (v) => E.set(b + 16, v), fmt: (v) => String(Math.round(v)) });
    const small = [['FINE', 19, 0, 99, 0], ['DETUNE', 20, 0, 14, 7], ['VELO', 15, 0, 7, 0], ['RATE KS', 13, 0, 7, 0]];
    o.small = small.map(([lab, f, mn, mx2, df], j) => knob(svg, x + 26 + j * (tw - 52) / 3, r2y + 322, 32, {
      label: lab, min: mn, max: mx2, step: 1, def: df, color: c, get: () => E.get(b + f), set: (v) => E.set(b + f, v),
    }));
    o.update = () => {
      const cc = col();
      o.bar.setAttribute('opacity', on() ? .95 : .25);
      o.num.setAttribute('fill', cc);
      o.swk.setAttribute('cx', on() ? x + tw - 28 : x + tw - 50);
      o.glow.setAttribute('fill', on() ? c : '#2a2e35');
      o.ratio.color = cc; o.level.color = cc; o.small.forEach((k) => (k.color = cc));
      o.env.setColor(cc);
      const mode = E.get(b + 17), co = E.get(b + 18), fi = E.get(b + 19);
      let t;
      if (mode) { const hz = Math.pow(10, (co & 3) + fi / 100); t = hz >= 1000 ? (hz / 1000).toFixed(hz >= 10000 ? 1 : 2) + 'k' : hz.toFixed(hz >= 100 ? 0 : 2); o.rlab.textContent = 'FIXED HZ'; }
      else { const r = (co === 0 ? 0.5 : co) * (1 + fi / 100); t = r >= 10 ? r.toFixed(1) : r.toFixed(2); o.rlab.textContent = 'RATIO'; }
      o.rtxt.textContent = t; o.rtxt.setAttribute('fill', on() ? '#eef1f6' : '#5b616d');
    };
    updaters.unshift(o.update);
    ops.push(o);
  }

  // ---------------- performance row
  const r3y = 794, r3h = 214;
  el('rect', { x: X0, y: r3y, width: X1 - X0, height: r3h, rx: 2, fill: 'url(#panel)', stroke: '#000', 'stroke-width': 1.5 }, svg);
  wheel(svg, X0 + 26, r3y, 'PITCH', true);
  wheel(svg, X0 + 84, r3y, 'MOD', false);
  keyboard(svg, X0 + 140, r3y + 18, 812, 178);
  const rx = X0 + 140 + 812 + 30;
  knob(svg, rx + 60, r3y + 80, 104, { min: 0, max: 7, step: 1, def: 0, color: '#a77bff', get: () => E.get(135), set: (v) => E.set(135, v) });
  const fbv = el('text', { x: rx + 60, y: r3y + 158, class: 'big' }, svg);
  el('text', { x: rx + 60, y: r3y + 174, class: 'lb' }, svg).textContent = 'FEEDBACK';
  updaters.push(() => (fbv.textContent = E.get(135)));
  knob(svg, rx + 160, r3y + 52, 46, { label: 'RESO', min: 0, max: 1, def: 0, color: '#33c9ff', get: () => E.get(302), set: (v) => E.set(302, v), fmt: (v) => String(Math.round(v * 100)) });
  knob(svg, rx + 236, r3y + 52, 46, { label: 'TRANSPOSE', min: 0, max: 48, step: 1, def: 24, color: '#e8ecf3', get: () => E.get(144), set: (v) => E.set(144, v), fmt: (v) => NOTE[v % 12] + (Math.floor(v / 12) + 1) });
  knob(svg, rx + 160, r3y + 140, 46, { label: 'BEND', min: 0, max: 12, step: 1, def: 2, color: '#e8ecf3', get: () => E.get(305), set: (v) => { E.set(305, v); E.set(306, v); }, fmt: (v) => String(v) });
  knob(svg, rx + 236, r3y + 140, 46, { label: 'PORTA', min: 0, max: 127, step: 1, def: 0, color: '#e8ecf3', get: () => (E.get(324) ? E.get(325) : 0), set: (v) => { E.set(325, v); E.set(324, v > 0 ? 1 : 0); }, fmt: (v) => (v ? String(v) : 'OFF') });
}

let scopeRect = null;

function wheel(p, wx, r3y, lab, spring) {
  const g = el('g', { class: 'fader', role: 'slider', 'aria-label': `${lab} wheel`, tabindex: 0 }, p);
  el('rect', { x: wx, y: r3y + 22, width: 40, height: 150, rx: 6, fill: '#050608', stroke: '#2a2e35' }, g);
  el('rect', { x: wx + 6, y: r3y + 28, width: 28, height: 138, rx: 5, fill: 'url(#wheel)' }, g);
  const ribs = el('g', {}, g);
  const mark = el('rect', { x: wx + 6, width: 28, height: 6, rx: 2, fill: spring ? '#e8ecf3' : '#ff3b5c', filter: 'url(#glowS)' }, g);
  el('text', { x: wx + 20, y: r3y + 192, class: 'lb' }, p).textContent = lab;
  let pos = spring ? 0.5 : 0;
  const draw = () => {
    ribs.innerHTML = '';
    for (let k = 0; k < 18; k++) {
      const yy = r3y + 32 + ((k * 7.6 + pos * 60) % 136);
      el('line', { x1: wx + 8, x2: wx + 32, y1: yy, y2: yy, stroke: '#000', 'stroke-opacity': .5 }, ribs);
    }
    mark.setAttribute('y', r3y + 28 + 138 * (1 - pos) - 3);
  };
  const apply = () => {
    if (spring) { const v = (pos - 0.5) * 2; E.ui.hx_bend(v); E.post({ t: 'bend', v }); }
    else { const v = Math.round(pos * 127); E.ui.hx_cc(1, v); E.post({ t: 'cc', c: 1, v }); }
  };
  draggable(g, {
    onDelta(dx, dy) { pos = Math.max(0, Math.min(1, pos - dy / 138 / panelScale)); draw(); apply(); },
    onUp() { if (spring) { pos = 0.5; draw(); apply(); } },
  });
  draw();
}

// ------------------------------------------------------------------ keyboard
const held = new Set();
function noteOn(n, v = 100) {
  startAudio();
  if (held.has(n)) return;
  held.add(n); E.post({ t: 'on', n, v }); paintKey(n, true);
}
function noteOff(n) {
  if (!held.has(n)) return;
  held.delete(n); E.post({ t: 'off', n }); paintKey(n, false);
}
function paintKey(n, down) {
  const k = keyEls[n]; if (!k) return;
  k.body.setAttribute('transform', down ? 'translate(0 2)' : '');
  if (k.led) { k.led.setAttribute('opacity', down ? 1 : 0); k.led.setAttribute('fill', OPC[n % 6]); }
}
function keyboard(p, kx0, ky0, kw, kh) {
  const nwhite = 29, ww = kw / nwhite, base = 36;
  el('rect', { x: kx0 - 6, y: ky0 - 6, width: kw + 12, height: kh + 12, rx: 4, fill: '#050608' }, p);
  el('rect', { x: kx0, y: ky0, width: kw, height: 6, fill: '#7a1a2a' }, p);
  const g = el('g', { 'aria-label': 'Keyboard' }, p);
  const whiteSemis = [0, 2, 4, 5, 7, 9, 11];
  const blacks = [];
  for (let k = 0; k < nwhite; k++) {
    const n = base + Math.floor(k / 7) * 12 + whiteSemis[k % 7];
    const x = kx0 + k * ww;
    const body = el('g', {}, g);
    el('rect', { x: x + .6, y: ky0 + 6, width: ww - 1.2, height: kh - 8, rx: 3, fill: 'url(#white)', stroke: '#8d8f95', 'stroke-width': .6 }, body);
    const led = el('rect', { x: x + 4, y: ky0 + kh - 22, width: ww - 8, height: 4, rx: 2, filter: 'url(#glow)', opacity: 0 }, body);
    body.dataset.note = n;
    keyEls[n] = { body, led };
    if ([0, 1, 3, 4, 5].includes(k % 7) && k < nwhite - 1) blacks.push([n + 1, kx0 + (k + 1) * ww - ww * 0.3]);
  }
  for (const [n, x] of blacks) {
    const body = el('g', {}, g);
    el('rect', { x, y: ky0 + 6, width: ww * 0.6, height: kh * 0.6, rx: 2.5, fill: 'url(#black)', stroke: '#000' }, body);
    el('rect', { x: x + 2, y: ky0 + 8, width: ww * 0.6 - 4, height: kh * 0.6 - 14, rx: 2, fill: '#fff', opacity: .06 }, body);
    const led = el('rect', { x: x + 3, y: ky0 + kh * 0.6 - 4, width: ww * 0.6 - 6, height: 3, rx: 1.5, filter: 'url(#glow)', opacity: 0 }, body);
    body.dataset.note = n;
    keyEls[n] = { body, led };
  }
  let ptrNote = null;
  const noteAt = (e) => { const t = document.elementFromPoint(e.clientX, e.clientY); const b = t && t.closest('[data-note]'); return b ? +b.dataset.note : null; };
  g.addEventListener('pointerdown', (e) => {
    g.setPointerCapture(e.pointerId);
    const n = noteAt(e); if (n == null) return;
    const rel = (e.offsetY || 0);
    ptrNote = n; noteOn(n, 100);
    const mv = (ev) => { const m = noteAt(ev); if (m != null && m !== ptrNote) { noteOff(ptrNote); ptrNote = m; noteOn(m, 100); } };
    const up = () => { if (ptrNote != null) noteOff(ptrNote); ptrNote = null; g.removeEventListener('pointermove', mv); g.removeEventListener('pointerup', up); g.removeEventListener('pointercancel', up); };
    g.addEventListener('pointermove', mv); g.addEventListener('pointerup', up); g.addEventListener('pointercancel', up);
  });
}
const KEYMAP = 'zsxdcvgbhnjm,l.;/'.split('').concat();
const KEYMAP2 = 'q2w3er5t6y7ui9o0p'.split('');
let octave = 0;
window.addEventListener('keydown', (e) => {
  if (e.target.tagName === 'INPUT' || e.metaKey || e.ctrlKey || e.repeat) return;
  const k = e.key.toLowerCase();
  let i = KEYMAP.indexOf(k), n = null;
  if (i >= 0) n = 48 + octave * 12 + i;
  i = KEYMAP2.indexOf(k); if (i >= 0) n = 60 + octave * 12 + i;
  if (n != null) { noteOn(n, 100); e.preventDefault(); }
  if (e.key === 'Escape') closeLibrary();
});
window.addEventListener('keyup', (e) => {
  const k = e.key.toLowerCase();
  let i = KEYMAP.indexOf(k); if (i >= 0) noteOff(48 + octave * 12 + i);
  i = KEYMAP2.indexOf(k); if (i >= 0) noteOff(60 + octave * 12 + i);
});

// ------------------------------------------------------------------ refresh
function drawAlgorithm() {
  const alg = E.get(134);
  algLayer.innerHTML = '';
  const { edges, carriers, fb, depth } = algGraph(alg);
  const ax = 84, aw = 530, r1y = 114;
  const maxD = Math.max(...Object.values(depth));
  const rows = maxD + 1;
  const yOf = (d) => r1y + 200 - d * (rows > 1 ? Math.min(62, 168 / (rows - 1)) : 0);
  // order ops per depth: carriers left→right by number, then modulators near their targets
  const xOf = {};
  const byDepth = {};
  for (let op = 1; op <= 6; op++) (byDepth[depth[op]] = byDepth[depth[op]] || []).push(op);
  for (const d in byDepth) {
    const list = byDepth[d];
    if (+d > 0) list.sort((a, b) => avgTarget(a) - avgTarget(b));
    list.forEach((op, i) => (xOf[op] = ax + aw * (i + 1) / (list.length + 1)));
  }
  function avgTarget(op) { const t = edges.filter(([m]) => m === op).map(([, c]) => xOf[c] || 0); return t.length ? t.reduce((a, b) => a + b, 0) / t.length : 0; }
  // recompute after ordering (targets set first because depth d-1 laid out before d)
  const busY = yOf(0) + 38;
  el('rect', { x: ax + 60, y: busY - 1.5, width: aw - 120, height: 3, rx: 1.5, fill: 'url(#rainbow)', filter: 'url(#glowL)', opacity: .9 }, algLayer);
  algEdges = [];
  for (const op of carriers) {
    const x = xOf[op], y = yOf(0);
    algEdges.push({ op, p: el('path', { d: sinePath(x, y + 22, x, busY, 2.5, 6, 0), stroke: OPC[op - 1], 'stroke-width': 2, fill: 'none', filter: 'url(#glowS)' }, algLayer), a: [x, y + 22, x, busY, 2.5, 6] });
  }
  for (const [m, c] of edges) {
    const a = [xOf[m], yOf(depth[m]) + 24, xOf[c], yOf(depth[c]) - 24, 4, 9];
    const halo = el('path', { stroke: OPC[m - 1], 'stroke-width': 7, fill: 'none', opacity: .25, filter: 'url(#soft)' }, algLayer);
    const p = el('path', { stroke: OPC[m - 1], 'stroke-width': 2.4, fill: 'none', filter: 'url(#glowS)' }, algLayer);
    const core = el('path', { stroke: '#fff', 'stroke-width': .8, fill: 'none', opacity: .7 }, algLayer);
    algEdges.push({ op: m, p, halo, core, a });
  }
  if (fb > 0) {
    const x = xOf[fb], y = yOf(depth[fb]);
    el('path', { d: `M${x + 22} ${y - 10} C${x + 70} ${y - 60} ${x + 70} ${y + 50} ${x + 24} ${y + 12}`, stroke: OPC[fb - 1], 'stroke-width': 2.4, fill: 'none', filter: 'url(#glowS)', 'stroke-dasharray': '5 4' }, algLayer);
  }
  algNodes = {};
  for (let op = 1; op <= 6; op++) {
    const x = xOf[op], y = yOf(depth[op]), c = OPC[op - 1];
    const hex = [0, 1, 2, 3, 4, 5].map((k) => `${f1(x + 25 * Math.cos((60 * k + 30) * Math.PI / 180))},${f1(y + 25 * Math.sin((60 * k + 30) * Math.PI / 180))}`).join(' ');
    const halo = el('polygon', { points: hex, fill: c, opacity: .18, filter: 'url(#glowL)' }, algLayer);
    const body = el('polygon', { points: hex, fill: '#0a0e10', stroke: c, 'stroke-width': 2.5, filter: 'url(#glowS)' }, algLayer);
    const t = el('text', { x, y: y + 7, class: 'node', fill: c }, algLayer); t.textContent = op;
    algNodes[op] = { halo, body, t };
  }
  algCells.forEach((c, i) => { c.setAttribute('fill', i === alg ? '#e8ecf3' : '#11161a'); c.setAttribute('stroke', i === alg ? '#fff' : '#26303a'); });
  lastAlg = alg;
}
let lastAlg = -1;

function refresh() {
  if (E.get(134) !== lastAlg) drawAlgorithm();
  for (const u of updaters) u();
  const eng = E.get(303), mono = E.get(304);
  engBtns.forEach(({ r, led, t, i }) => {
    const on = i < 3 ? i === eng : !!mono;
    led.setAttribute('fill', on ? '#7dffd4' : '#1d2a27');
    led.setAttribute('filter', on ? 'url(#glowS)' : '');
    t.setAttribute('style', `fill:${on ? '#eef1f6' : '#9aa0ad'}`);
  });
  const wv = E.get(142);
  waveBtns.forEach(({ r, pth }, i) => { r.setAttribute('fill', i === wv ? '#1fb5a3' : '#121418'); pth.setAttribute('stroke', i === wv ? '#06201c' : '#9aa0ad'); });
  for (let op = 1; op <= 6; op++) if (algNodes[op]) algNodes[op].body.setAttribute('opacity', E.get(199 + op) ? 1 : .3);
  lcd.name.textContent = E.name().toUpperCase();
  lcd.alg.textContent = `ALG ${E.get(134) + 1}`;
  if (userBank && userSel >= 0) { lcd.bank.textContent = userBank.title.toUpperCase().slice(0, 14); lcd.idx.textContent = `U${String(userSel + 1).padStart(2, '0')}`; }
  else { const pi = E.ui.hx_preset(); lcd.bank.textContent = E.meta.presets[pi][1].toUpperCase().slice(0, 14); lcd.idx.textContent = String(pi + 1).padStart(4, '0'); }
  if (!E.started) lcd.bank.textContent = 'TOUCH TO POWER';
}

function stepPreset(dir) {
  if (userBank && userSel >= 0) { selectUser((userSel + dir + userBank.names.length) % userBank.names.length); return; }
  const n = E.meta.presets.length;
  loadPreset((E.ui.hx_preset() + dir + n) % n);
}
function loadPreset(i) { userSel = -1; E.preset(i); refresh(); highlightLibrary(); }

// ------------------------------------------------------------------ animation: lasers, glows, scope, VU
let t0 = performance.now();
function animate(now) {
  const t = (now - t0) / 1000;
  for (const e of algEdges) {
    const amp = opAmp[e.op - 1];
    const a = e.a, d = sinePath(a[0], a[1], a[2], a[3], a[4], a[5] * (0.35 + 0.9 * amp), t * 6 * (0.3 + amp));
    e.p.setAttribute('d', d);
    if (e.halo) { e.halo.setAttribute('d', d); e.core.setAttribute('d', d); e.p.setAttribute('opacity', 0.45 + 0.55 * amp); }
  }
  for (let op = 1; op <= 6; op++) {
    const n = algNodes[op]; if (!n) continue;
    n.halo.setAttribute('opacity', 0.1 + 0.6 * opAmp[op - 1]);
  }
  ops.forEach((o, i) => o.glow.setAttribute('opacity', 0.25 + 0.75 * opAmp[i]));
  vuRects.forEach((r, i) => {
    const lit = peak > Math.pow(10, (i - 9) * 0.25);
    const col = i < 5 ? '#3ef08a' : i < 8 ? '#ffe14d' : '#ff3b5c';
    r.setAttribute('fill', lit ? col : '#22252b');
  });
  drawScope();
  requestAnimationFrame(animate);
}

let scopeCtx = null, scopeBuf = null;
function drawScope() {
  const cv = document.getElementById('scope');
  if (!scopeCtx) { scopeCtx = cv.getContext('2d'); }
  const c = scopeCtx, w = cv.width, h = cv.height;
  c.clearRect(0, 0, w, h);
  c.globalCompositeOperation = 'lighter';
  let data = null;
  if (E.analyser) {
    if (!scopeBuf) scopeBuf = new Float32Array(E.analyser.fftSize);
    E.analyser.getFloatTimeDomainData(scopeBuf);
    data = scopeBuf;
  }
  // trigger on rising zero crossing
  let start = 0;
  if (data) for (let i = 1; i < data.length / 2; i++) if (data[i - 1] < 0 && data[i] >= 0) { start = i; break; }
  const N = 900;
  const gain = data ? Math.min(6, 0.42 / Math.max(0.02, peak)) : 0;
  const t = performance.now() / 1000;
  OPC.forEach((col, k) => {
    c.beginPath();
    for (let i = 0; i < N; i++) {
      const x = (i / (N - 1)) * w;
      let y;
      if (data) y = data[start + i + k * 3] || 0;
      else y = 0.006 * Math.sin(i / 40 + t * 2 + k);
      const yy = h / 2 - y * gain * h * (0.46 - k * 0.035);
      i ? c.lineTo(x, yy) : c.moveTo(x, yy);
    }
    c.strokeStyle = col; c.lineWidth = 2; c.shadowColor = col; c.shadowBlur = 10;
    c.globalAlpha = 0.85; c.stroke();
  });
  c.globalAlpha = 1; c.shadowBlur = 0; c.globalCompositeOperation = 'source-over';
}

// ------------------------------------------------------------------ library overlay (voices + user .syx)
let userBank = null, userSel = -1;
function openLibrary() { document.getElementById('lib').hidden = false; highlightLibrary(true); document.getElementById('libSearch').focus(); }
function closeLibrary() { document.getElementById('lib').hidden = true; }
function buildLibrary() {
  const banks = document.getElementById('libBanks'), grid = document.getElementById('libGrid'), search = document.getElementById('libSearch');
  const P = E.meta.presets;
  const bankNames = [];
  P.forEach(([, b]) => { if (!bankNames.includes(b)) bankNames.push(b); });
  let shown = 0;
  const show = (bank, query) => {
    grid.innerHTML = '';
    let items;
    if (bank === 'USER') items = userBank.names.map((n, i) => ({ n, i, user: true }));
    else if (query) items = P.map(([n, b], i) => ({ n, b, i })).filter((x) => x.n.toLowerCase().includes(query.toLowerCase())).slice(0, 96);
    else items = P.map(([n, b], i) => ({ n, b, i })).filter((x) => x.b === bank);
    for (const it of items) {
      const b = document.createElement('button');
      b.className = 'cell'; b.dataset.i = it.i; if (it.user) b.dataset.user = 1;
      b.innerHTML = `<i style="background:${OPC[it.i % 6]}"></i><span></span>`;
      b.querySelector('span').textContent = it.n;
      if (query && it.b) { const em = document.createElement('em'); em.textContent = it.b; b.appendChild(em); }
      b.onclick = () => { it.user ? selectUser(it.i) : loadPreset(it.i); };
      b.ondblclick = () => closeLibrary();
      grid.appendChild(b);
    }
    highlightLibrary();
  };
  const renderBanks = () => {
    banks.innerHTML = '';
    const list = bankNames.concat(userBank ? ['USER'] : []);
    list.forEach((bn) => {
      const b = document.createElement('button');
      b.className = 'chip'; b.textContent = bn === 'USER' ? userBank.title : bn.replace('Synprez ', 'S');
      b.title = bn;
      b.onclick = () => { search.value = ''; curBank = bn; show(bn); renderActive(); };
      b.dataset.bank = bn;
      banks.appendChild(b);
    });
    renderActive();
  };
  const renderActive = () => banks.querySelectorAll('.chip').forEach((c) => c.classList.toggle('on', c.dataset.bank === curBank));
  let curBank = bankNames[0];
  search.oninput = () => show(curBank, search.value.trim());
  document.getElementById('libClose').onclick = closeLibrary;
  document.getElementById('lib').addEventListener('click', (e) => { if (e.target.id === 'lib') closeLibrary(); });
  document.getElementById('libLoad').onclick = () => document.getElementById('syxFile').click();
  document.getElementById('syxFile').onchange = async (e) => {
    const f = e.target.files[0]; if (!f) return;
    const bytes = new Uint8Array(await f.arrayBuffer());
    const ex = E.ui, p = ex.hx_io(bytes.length);
    new Uint8Array(ex.memory.buffer, p, bytes.length).set(bytes);
    const n = ex.hx_load_syx();
    if (n <= 0) { document.getElementById('libMsg').textContent = 'Not a DX7 voice file'; return; }
    E.post({ t: 'syx', bytes });
    const len = ex.hx_user_names();
    userBank = { title: f.name.replace(/\.[^.]+$/, '').slice(0, 14), names: readUserNames(len) };
    document.getElementById('libMsg').textContent = `${n} voice${n > 1 ? 's' : ''} loaded`;
    curBank = 'USER'; renderBanks(); show('USER'); selectUser(0);
    e.target.value = '';
  };
  document.getElementById('libSave').onclick = () => {
    const ex = E.ui, len = ex.hx_export_voice();
    const bytes = readIo(len);
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }));
    a.download = E.name().replace(/[^\w.-]+/g, '_') + '.syx'; a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  };
  renderBanks(); show(curBank);
  buildLibrary.show = show;
  buildLibrary.setBank = (b) => { curBank = b; renderActive(); show(b); };
}
// The io buffer pointer is stable until the next hx_io call; hx_io_len gives its length.
function readIo(len) {
  // hx_io(len) would clear it, so locate it by asking for the user-names/export result directly.
  return new Uint8Array(E.mem(), ioPtr(), len).slice();
}
function ioPtr() { return E.ui.hx_io_ptr(); }
function readUserNames(len) {
  const b = readIo(len), out = [];
  for (let i = 0; i < len; i += 10) out.push(String.fromCharCode(...b.slice(i, i + 10)).trim() || '(blank)');
  return out;
}
function selectUser(i) { userSel = i; E.ui.hx_user_voice(i); E.post({ t: 'uv', i }); refresh(); highlightLibrary(); }
function highlightLibrary(scroll) {
  const grid = document.getElementById('libGrid'); if (!grid) return;
  const pi = E.ui.hx_preset();
  const P = E.meta.presets;
  if (scroll && userSel < 0 && buildLibrary.setBank && grid.dataset.bank !== P[pi][1]) { buildLibrary.setBank(P[pi][1]); grid.dataset.bank = P[pi][1]; }
  grid.querySelectorAll('.cell').forEach((c) => c.classList.toggle('on', c.dataset.user ? +c.dataset.i === userSel : userSel < 0 && +c.dataset.i === pi));
}

// ------------------------------------------------------------------ audio
async function startAudio() {
  if (E.started) { if (E.ctx && E.ctx.state === 'suspended') E.ctx.resume(); return; }
  E.started = true;
  try {
    const ctx = new AudioContext({ latencyHint: 'interactive' });
    await ctx.audioWorklet.addModule('worklet.js');
    const node = new AudioWorkletNode(ctx, 'hexafm', { numberOfInputs: 0, outputChannelCount: [2] });
    const an = ctx.createAnalyser(); an.fftSize = 2048;
    node.connect(an); an.connect(ctx.destination);
    E.ctx = ctx; E.node = node; E.analyser = an;
    node.port.onmessage = (e) => {
      if (e.data.t === 'st') {
        const s = e.data.s;
        for (let i = 0; i < 6; i++) { const a = Math.min(1, Math.sqrt(Math.max(0, s[5 - i]) / (1 << 24))); opAmp[i] = s[13] ? a : opAmp[i] * 0.8; }
        peak = e.data.peak;
      }
    };
    node.port.postMessage({ t: 'init', wasm: E.wasm });
    // mirror the current edit buffer into the audio instance
    for (const p of E.meta.params) E.post({ t: 'p', id: p.id, v: E.get(p.id) });
    for (let i = 145; i < 155; i++) E.post({ t: 'p', id: i, v: E.get(i) });
    E.post({ t: 'name', bytes: Uint8Array.from({ length: 10 }, (_, i) => E.get(145 + i)) });
    refresh();
  } catch (err) {
    E.started = false;
    lcd.bank.textContent = 'AUDIO UNAVAILABLE';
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
      else if (t === 0xb0) { E.ui.hx_cc(a, b); E.post({ t: 'cc', c: a, v: b }); }
      else if (t === 0xe0) { const v = (((b << 7) | a) - 8192) / 8192; E.post({ t: 'bend', v }); }
      else if (t === 0xd0) E.post({ t: 'at', v: a });
    }));
    bind(); m.onstatechange = bind;
  }).catch(() => {});
}

function fit() {
  const s = Math.min(window.innerWidth / W, window.innerHeight / H);
  panelScale = s;
  const stage = document.getElementById('stage');
  stage.style.transform = `translate(-50%,-50%) scale(${s})`;
}

async function main() {
  const bytes = await (await fetch('hexafm_rt.wasm')).arrayBuffer();
  E.wasm = bytes;
  const { instance } = await WebAssembly.instantiate(bytes, {});
  E.ui = instance.exports;
  E.ui.hx_init(48000);
  E.meta = JSON.parse(new TextDecoder().decode(new Uint8Array(E.mem(), E.ui.hx_meta_ptr(), E.ui.hx_meta_len())));
  buildPanel();
  const cv = document.getElementById('scope');
  Object.assign(cv.style, { left: scopeRect.x + 'px', top: scopeRect.y + 'px', width: scopeRect.w + 'px', height: scopeRect.h + 'px' });
  cv.width = scopeRect.w * 2; cv.height = scopeRect.h * 2;
  buildLibrary();
  loadPreset(30); // Synprez glassbell is a friendly first sound
  fit(); window.addEventListener('resize', fit);
  document.addEventListener('pointerdown', () => startAudio(), { once: true });
  initMidi();
  requestAnimationFrame(animate);
}
main();
