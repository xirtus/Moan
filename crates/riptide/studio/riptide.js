// SPDX-License-Identifier: GPL-3.0-or-later
// SYMP Riptide Studio. A local copy of the engine (never rendered) holds the patch model the
// controls read; every change is mirrored to the AudioWorklet copy that makes the sound. Audio
// only starts when Power is pressed.
'use strict';

const $ = (id) => document.getElementById(id);
const el = (tag, cls, html) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html !== undefined) e.innerHTML = html;
  return e;
};

let E = null; // model engine exports
let META = null;
let WASM_BYTES = null;
let ctx = null;
let node = null;
let scene = 0;
const replay = new Map(); // last write per control, replayed into the audio engine on Power
const widgets = []; // everything with refresh()
let telem = null;
let scopeData = null;

// ---------------------------------------------------------------------------------------
// engine plumbing

function post(fn, args) {
  if (node) node.port.postMessage({ fn, args });
}
function call(fn, ...args) {
  const r = E[fn](...args);
  if (fn === 'rt_load_preset') replay.clear();
  const key = fn + ':' + args.slice(0, fn.endsWith('_type') || fn.startsWith('rt_scene') ? 2 : 1).join(',');
  replay.delete(key);
  replay.set(key, { fn, args });
  post(fn, args);
  return r;
}
function play(fn, ...args) {
  post(fn, args);
}
const dec = new TextDecoder();
function sceneLabel(sc, id) {
  const n = E.rt_scene_label(sc, id, E.rt_scratch(), 256);
  return dec.decode(new Uint8Array(E.memory.buffer, E.rt_scratch(), n));
}
function globalLabel(id) {
  const n = E.rt_global_label(id, E.rt_scratch(), 256);
  return dec.decode(new Uint8Array(E.memory.buffer, E.rt_scratch(), n));
}
const S = () => META.sid;
const G = () => META.gid;

// ---------------------------------------------------------------------------------------
// value formatting (raw engine units)

const fmt = {
  pct: (v01) => Math.round(v01 * 100) + '%',
  bip: (raw) => (raw >= 0 ? '+' : '') + Math.round(raw * 100) + '%',
  semi: (raw) => (raw >= 0 ? '+' : '') + raw.toFixed(Math.abs(raw) >= 10 ? 1 : 2) + 'st',
  hz: (raw) => {
    const hz = 440 * Math.pow(2, raw / 12);
    return hz >= 1000 ? (hz / 1000).toFixed(hz >= 10000 ? 1 : 2) + ' kHz' : hz.toFixed(hz >= 100 ? 0 : 1) + ' Hz';
  },
  time: (raw) => {
    const s = Math.pow(2, raw);
    return raw <= -7.9 ? '0 ms' : s < 1 ? Math.round(s * 1000) + ' ms' : s.toFixed(2) + ' s';
  },
  ampdb: (raw) => (raw <= 0.0001 ? '-inf' : (60 * Math.log10(raw)).toFixed(1) + ' dB'),
  db: (raw) => (raw >= 0 ? '+' : '') + raw.toFixed(1) + ' dB',
  lforate: (raw) => {
    const hz = Math.pow(2, raw);
    return hz < 1 ? hz.toFixed(2) + ' Hz' : hz.toFixed(1) + ' Hz';
  },
  int: (raw) => String(Math.round(raw)),
};

// ---------------------------------------------------------------------------------------
// widgets

const ARC = (a0, a1, r = 19) => {
  const p = (a) => [23 + r * Math.cos(a), 23 + r * Math.sin(a)];
  const [x0, y0] = p(a0);
  const [x1, y1] = p(a1);
  const large = a1 - a0 > Math.PI ? 1 : 0;
  return `M${x0.toFixed(2)} ${y0.toFixed(2)} A${r} ${r} 0 ${large} 1 ${x1.toFixed(2)} ${y1.toFixed(2)}`;
};
const A0 = Math.PI * 0.75;
const SWEEP = Math.PI * 1.5;

function dragValue(target, get, set, opts = {}) {
  let startY = 0;
  let startV = 0;
  target.addEventListener('pointerdown', (e) => {
    target.setPointerCapture(e.pointerId);
    startY = e.clientY;
    startV = get();
    e.preventDefault();
  });
  target.addEventListener('pointermove', (e) => {
    if (!target.hasPointerCapture(e.pointerId)) return;
    const span = opts.span || 180;
    const k = e.shiftKey ? 0.15 : 1;
    set(Math.min(1, Math.max(0, startV + ((startY - e.clientY) / span) * k)));
  });
  target.addEventListener('wheel', (e) => {
    e.preventDefault();
    set(Math.min(1, Math.max(0, get() - Math.sign(e.deltaY) * (e.shiftKey ? 0.004 : 0.02))));
  }, { passive: false });
  if (opts.reset !== undefined) target.addEventListener('dblclick', () => set(opts.reset()));
}

function Knob(o) {
  const k = el('div', 'knob' + (o.small ? ' small' : '') + (o.tiny ? ' tiny' : ''));
  if (o.color) k.style.setProperty('--kc', o.color);
  k.innerHTML = `<div class="dial"><svg viewBox="0 0 46 46"><path class="track" d="${ARC(A0, A0 + SWEEP)}"/><path class="arc"/></svg><div class="cap"></div></div><label></label><b></b>`;
  const arc = k.querySelector('.arc');
  const lab = k.querySelector('label');
  const val = k.querySelector('b');
  const isBip = () => (typeof o.bipolar === 'function' ? o.bipolar() : !!o.bipolar);
  let def = null;
  const w = {
    el: k,
    refresh() {
      const v = o.get01();
      if (def === null) def = v;
      const a = A0 + SWEEP * v;
      const from = isBip() ? A0 + SWEEP / 2 : A0;
      arc.setAttribute('d', a >= from ? ARC(from, Math.max(a, from + 0.001)) : ARC(a, from));
      k.querySelector('.cap').style.setProperty('--rot', (-135 + 270 * v) + 'deg');
      lab.textContent = typeof o.label === 'function' ? o.label() : o.label;
      val.textContent = o.fmt ? o.fmt(v) : fmt.pct(v);
      k.classList.toggle('off', !!(o.off && o.off()));
    },
    resetDefault() { def = null; },
  };
  dragValue(k.querySelector('.dial'), o.get01, (v) => { o.set01(v); w.refresh(); if (o.after) o.after(); }, { reset: () => (def ?? 0) });
  widgets.push(w);
  return w;
}

function Fader(o) {
  const wrap = el('div', 'vfader-wrap');
  const f = el('div', 'vfader' + (o.big ? ' big' : ''));
  f.innerHTML = '<div class="ticks"></div><div class="fill"></div><div class="thumb"></div>';
  if (o.height) f.style.height = o.height + 'px';
  const lab = el('label', '', o.label || '');
  const val = el('b');
  if (!o.bare) { wrap.append(val, f, lab); }
  const thumb = f.querySelector('.thumb');
  const fill = f.querySelector('.fill');
  let def = null;
  const w = {
    el: o.bare ? f : wrap,
    refresh() {
      const v = o.get01();
      if (def === null) def = v;
      const h = f.clientHeight - 12 || (o.height || 150) - 12;
      thumb.style.bottom = (6 + v * h) + 'px';
      fill.style.height = (v * h) + 'px';
      val.textContent = o.fmt ? o.fmt(v) : fmt.pct(v);
      if (o.onShow) o.onShow(v);
    },
    resetDefault() { def = null; },
  };
  dragValue(f, o.get01, (v) => { o.set01(v); w.refresh(); if (o.after) o.after(); }, { span: (o.height || 150) * 0.9, reset: () => (def ?? 0) });
  if (o.bare) o.mount.append(f);
  widgets.push(w);
  return w;
}

function Select(sel, items, get, set) {
  sel.innerHTML = '';
  items.forEach((n, i) => {
    const op = el('option', '', n);
    op.value = i;
    sel.append(op);
  });
  sel.addEventListener('change', () => { set(+sel.value); refreshAll(); });
  const w = { el: sel, refresh() { sel.value = String(get()); } };
  widgets.push(w);
  return w;
}

// scene parameter helpers
const sGet01 = (id) => () => E.rt_scene_get01(scene, id);
const sSet01 = (id) => (v) => call('rt_scene_set01', scene, id, v);
const sRaw = (id) => E.rt_scene_raw(scene, id);
const sSetInt = (id, v) => call('rt_scene_set_int', scene, id, v);

function sceneKnob(id, label, kind, color, extra = {}) {
  return Knob({
    label,
    color,
    get01: sGet01(id),
    set01: sSet01(id),
    fmt: () => (kind ? fmt[kind](kind === 'pct' ? E.rt_scene_get01(scene, id) : sRaw(id)) : fmt.pct(E.rt_scene_get01(scene, id))),
    off: () => E.rt_scene_deactivated(scene, id) === 1,
    ...extra,
  });
}

// ---------------------------------------------------------------------------------------
// canvases

function fitCanvas(c) {
  const r = c.getBoundingClientRect();
  const d = window.devicePixelRatio || 1;
  const w = Math.max(10, Math.round(r.width * d));
  const h = Math.max(10, Math.round(r.height * d));
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
  const g = c.getContext('2d');
  g.setTransform(d, 0, 0, d, 0, 0);
  return [g, r.width, r.height];
}

// Vril-style neon trace: additive two-pass stroke. A wide gradient aura with a heavy
// glow, then a thin near-white core tinted by the trace colour.
const PARTNER = {};
function hexRgb(hex) {
  const h = hex.replace('#', '');
  const n = parseInt(h.length === 3 ? h.replace(/./g, '$&$&') : h, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}
const rgba = (hex, a) => { const [r, g, b] = hexRgb(hex); return `rgba(${r},${g},${b},${a})`; };
function mixWhite(hex, k) {
  const [r, g, b] = hexRgb(hex);
  return `rgb(${Math.round(r + (255 - r) * k)},${Math.round(g + (255 - g) * k)},${Math.round(b + (255 - b) * k)})`;
}
function partnerOf(c) {
  if (!PARTNER._init) {
    const m = [['--cyan', '--violet'], ['--violet', '--pink'], ['--teal', '--cyan'], ['--gold', '--coral'], ['--pink', '--violet'], ['--coral', '--gold'], ['--green', '--teal'], ['--amber', '--coral']];
    for (const [a, b] of m) PARTNER[getCss(a)] = getCss(b);
    PARTNER._init = true;
  }
  return PARTNER[c] || c;
}
function tracePath(g, pts) {
  g.beginPath();
  g.moveTo(pts[0][0], pts[0][1]);
  for (let i = 1; i < pts.length - 1; i++) {
    const mx = (pts[i][0] + pts[i + 1][0]) / 2;
    const my = (pts[i][1] + pts[i + 1][1]) / 2;
    g.quadraticCurveTo(pts[i][0], pts[i][1], mx, my);
  }
  const l = pts[pts.length - 1];
  g.lineTo(l[0], l[1]);
}
function glowLine(g, pts, color, width = 2, color2) {
  if (pts.length < 2) return;
  const c2 = color2 || partnerOf(color);
  const x0 = pts[0][0], x1 = pts[pts.length - 1][0];
  g.save();
  g.lineJoin = 'round';
  g.lineCap = 'round';
  g.globalCompositeOperation = 'lighter';
  const aura = g.createLinearGradient(x0, 0, x1, 0);
  aura.addColorStop(0, rgba(color, 0.9));
  aura.addColorStop(0.5, rgba(c2, 0.85));
  aura.addColorStop(1, rgba(color, 0.9));
  tracePath(g, pts);
  g.strokeStyle = aura;
  g.lineWidth = width * 2.4;
  g.shadowColor = rgba(color, 0.8);
  g.shadowBlur = 16;
  g.globalAlpha *= 0.55;
  g.stroke();
  g.globalAlpha /= 0.55;
  const core = g.createLinearGradient(x0, 0, x1, 0);
  core.addColorStop(0, mixWhite(color, 0.7));
  core.addColorStop(0.5, mixWhite(c2, 0.75));
  core.addColorStop(1, mixWhite(color, 0.7));
  tracePath(g, pts);
  g.strokeStyle = core;
  g.lineWidth = Math.max(1.2, width * 0.8);
  g.shadowColor = rgba(c2, 0.95);
  g.shadowBlur = 6;
  g.stroke();
  g.restore();
}

// Glass fill between the trace and a baseline, brightest at the trace.
function fillTo(g, pts, base, color, color2) {
  const c2 = color2 || partnerOf(color);
  const top = Math.min(...pts.map((p) => p[1]));
  const bot = Math.max(...pts.map((p) => p[1]));
  g.save();
  const hg = g.createLinearGradient(pts[0][0], 0, pts[pts.length - 1][0], 0);
  hg.addColorStop(0, rgba(color, 0.26));
  hg.addColorStop(0.5, rgba(c2, 0.2));
  hg.addColorStop(1, rgba(color, 0.26));
  g.fillStyle = hg;
  tracePath(g, pts);
  g.lineTo(pts[pts.length - 1][0], base);
  g.lineTo(pts[0][0], base);
  g.closePath();
  g.fill();
  // fade toward the baseline
  const vg = g.createLinearGradient(0, top, 0, bot);
  const away = 'rgba(10,14,21,0)', near = 'rgba(10,14,21,0.55)';
  if (base >= bot - 0.5) { vg.addColorStop(0, away); vg.addColorStop(1, near); }
  else { vg.addColorStop(0, near); vg.addColorStop(0.5, away); vg.addColorStop(1, near); }
  g.globalCompositeOperation = 'source-atop';
  g.fillStyle = vg;
  g.fillRect(pts[0][0], top, pts[pts.length - 1][0] - pts[0][0], bot - top);
  g.restore();
}
function fillUnder(g, pts, h, color) { fillTo(g, pts, h, color); }

function midline(g, w, h) {
  g.save();
  g.strokeStyle = 'rgba(160,185,225,0.14)';
  g.setLineDash([3, 4]);
  g.beginPath(); g.moveTo(0, h / 2); g.lineTo(w, h / 2); g.stroke();
  g.restore();
}

// Representative cycle for each oscillator type, shaped by its first parameter.
function oscShape(type, p0, x) {
  const t = x - Math.floor(x);
  const s = Math.sin(2 * Math.PI * t);
  switch (type) {
    case 0: { // classic: square at -1, saw at 0, double saw at +1
      const saw = 1 - 2 * t;
      const sq = t < 0.5 ? 1 : -1;
      return p0 < 0 ? saw * (1 + p0) + sq * -p0 : saw * (1 - p0) + (1 - 4 * ((t * 2) % 1) / 2) * p0;
    }
    case 1: return s;
    case 2: return Math.sin(2 * Math.PI * t + 0.9 * Math.sin(4 * Math.PI * t) * (0.4 + 0.6 * Math.abs(p0)));
    case 3: { const k = Math.floor(t * 12); return Math.sin(k * 12.9898 + 3.1) * 0.9; }
    case 4: return 0.25 * Math.sin(2 * Math.PI * t * 7) * Math.sin(2 * Math.PI * t);
    case 5: return Math.sin(2 * Math.PI * t + 1.6 * Math.sin(6 * Math.PI * t) + 0.6 * Math.sin(2 * Math.PI * t * 5));
    case 6: return Math.sin(2 * Math.PI * t + 2.2 * Math.sin(2 * Math.PI * t * 2));
    case 7: { const u = (t - 0.5) * 10; return (u === 0 ? 1 : Math.sin(Math.PI * u) / (Math.PI * u)) * Math.cos(Math.PI * (t - 0.5)) ** 2; }
    case 8: return (1 - 2 * t) * 0.7 + (t < 0.5 ? 0.3 : -0.3);
    case 9: return Math.exp(-3 * t) * Math.sin(2 * Math.PI * t * 3) * (1 + 0.3 * Math.sin(2 * Math.PI * t * 11));
    case 10: { const tri = 1 - 4 * Math.abs(t - 0.5); return Math.sin(tri * (1.5 + 2 * Math.abs(p0)) * Math.PI / 2); }
    case 11: return Math.round((1 - 2 * t) * 4) / 4;
    default: return s;
  }
}

function drawOscPreview(c, type, p0, color) {
  const [g, w, h] = fitCanvas(c);
  g.clearRect(0, 0, w, h);
  const pts = [];
  for (let i = 0; i <= 200; i++) {
    const x = i / 200;
    pts.push([4 + x * (w - 8), h / 2 - oscShape(type, p0, x * 2) * (h * 0.36)]);
  }
  midline(g, w, h);
  fillTo(g, pts, h / 2, color);
  glowLine(g, pts, color, 1.8);
}

function envPoints(id, w, h) {
  const t = (o) => Math.pow(2, sRaw(id + o));
  const a = t(0), d = t(2), s = E.rt_scene_get01(scene, id + 4), r = t(5);
  const hold = 0.35;
  const total = a + d + hold + r;
  const sx = (w - 16) / total;
  const y = (v) => h - 8 - v * (h - 18);
  const pts = [[8, y(0)]];
  const N = 24;
  for (let i = 1; i <= N; i++) pts.push([8 + a * sx * (i / N), y(Math.pow(i / N, 0.6))]);
  for (let i = 1; i <= N; i++) pts.push([8 + (a + d * i / N) * sx, y(s + (1 - s) * Math.exp(-4 * i / N) * (1 - i / N))]);
  pts.push([8 + (a + d + hold) * sx, y(s)]);
  for (let i = 1; i <= N; i++) pts.push([8 + (a + d + hold + r * i / N) * sx, y(s * Math.exp(-4 * i / N) * (1 - i / N))]);
  return pts;
}

function drawEnv(c, id, color) {
  const [g, w, h] = fitCanvas(c);
  g.clearRect(0, 0, w, h);
  const pts = envPoints(id, w, h);
  fillUnder(g, pts, h, color);
  glowLine(g, pts, color, 1.8);
  const last = pts[pts.length - 1];
  g.fillStyle = '#fff';
  for (const p of [pts[25], pts[49], last]) { g.beginPath(); g.arc(p[0], p[1], 2.4, 0, 7); g.fill(); }
}

function lfoShape(shape, deform, x) {
  const t = x - Math.floor(x);
  switch (shape) {
    case 0: return Math.sin(2 * Math.PI * t);
    case 1: return 1 - 4 * Math.abs(t - 0.5);
    case 2: return t < 0.5 + deform * 0.45 ? 1 : -1;
    case 3: return 1 - 2 * t;
    case 4: { const k = Math.floor(x * 8); return Math.sin(k * 78.233) * Math.cos(k * 1.7) ; }
    case 5: { const k = Math.floor(x * 8); return Math.sin(k * 12.9898 + 1) * 0.9; }
    case 6: return x < 0.15 ? x / 0.15 : x < 0.45 ? 1 - (x - 0.15) * 1.2 : x < 1.5 ? 0.64 : Math.max(0, 0.64 - (x - 1.5) * 1.3);
    case 7: { const k = Math.floor(t * 16); return [1, .4, .7, -.2, .9, .1, -.5, .3, .8, -.6, .2, .5, -.3, .6, 0, -.8][k]; }
    default: return Math.sin(2 * Math.PI * t) * Math.cos(6 * Math.PI * t);
  }
}

function drawLfo(c, color) {
  const [g, w, h] = fitCanvas(c);
  g.clearRect(0, 0, w, h);
  const base = S().lfo0;
  const shape = Math.round(sRaw(base));
  const deform = sRaw(base + 4);
  const amt = sRaw(base + 3);
  const pts = [];
  for (let i = 0; i <= 240; i++) {
    const x = (i / 240) * 2;
    pts.push([6 + (i / 240) * (w - 12), h / 2 - lfoShape(shape, deform, x) * amt * h * 0.38]);
  }
  midline(g, w, h);
  fillTo(g, pts, h / 2, color);
  glowLine(g, pts, color, 1.8);
}

// Approximate magnitude response for a filter type name at a cutoff/resonance.
function filterMag(name, fc, q, f) {
  if (!name || name === 'Off') return null;
  const x = f / fc;
  const res = 1 + q * q * 7;
  const slope = /24|4-?Pole|Ladder|Diode|OB-Xd 24/i.test(name) ? 2 : 1;
  const peak = 1 + (res - 1) * Math.exp(-Math.pow(Math.log2(x) * 3, 2));
  if (/^(HP|.*Highpass)/i.test(name) || /HP/.test(name)) return Math.pow(x * x / (1 + x * x), slope) * peak;
  if (/^BP|Band/i.test(name)) return (x / (1 + x * x)) * 2 * peak;
  if (/^N |Notch/i.test(name)) return Math.min(1, Math.abs(1 - x * x) / Math.sqrt((1 - x * x) ** 2 + (x / (0.5 + q)) ** 2));
  if (/Comb/i.test(name)) return 0.55 + 0.45 * Math.cos(2 * Math.PI * f / fc) * (0.4 + q * 0.6);
  if (/Allpass|AP/.test(name)) return 1;
  return Math.pow(1 / (1 + x * x), slope / 1) * peak;
}

function drawFilter(g, w, h) {
  const s = S();
  const fmin = 20, fmax = 20000;
  const fx = (f) => 8 + (Math.log(f / fmin) / Math.log(fmax / fmin)) * (w - 16);
  const fy = (m) => h * 0.12 + (1 - Math.min(1.6, Math.max(0, m)) / 1.6) * h * 0.8;
  g.fillStyle = 'rgba(138,155,184,0.55)';
  g.font = '10px Geist, sans-serif';
  for (const f of [50, 100, 200, 500, 1000, 2000, 5000, 10000]) {
    g.fillRect(fx(f), 0, 1, h);
    g.fillText(f >= 1000 ? f / 1000 + 'k' : f, fx(f) + 3, h - 6);
  }
  g.fillStyle = 'rgba(0,0,0,0)';
  const units = [
    [META.filters[Math.round(sRaw(s.f1type))], sRaw(s.f1cut), E.rt_scene_get01(scene, s.f1res), getCss('--gold')],
    [META.filters[Math.round(sRaw(s.f2type))], sRaw(s.f2cut), E.rt_scene_get01(scene, s.f2res), getCss('--cyan')],
  ];
  for (const [name, cut, q, col] of units) {
    const fc = 440 * Math.pow(2, cut / 12);
    const pts = [];
    for (let i = 0; i <= 300; i++) {
      const f = fmin * Math.pow(fmax / fmin, i / 300);
      const m = filterMag(name, fc, q, f);
      if (m === null) { pts.length = 0; break; }
      pts.push([fx(f), fy(m)]);
    }
    if (pts.length) { fillUnder(g, pts, h, col); glowLine(g, pts, col, 2); }
  }
}

function drawScope() {
  const c = $('scope');
  const [g, w, h] = fitCanvas(c);
  g.clearRect(0, 0, w, h);
  const view = document.querySelector('#viewTabs .active').dataset.view;
  if (view === 'filter') return drawFilter(g, w, h);
  if (view === 'env') {
    const pa = envPoints(S().env0, w, h);
    const pf = envPoints(S().env0 + S().envStride, w, h);
    fillUnder(g, pa, h, getCss('--gold')); glowLine(g, pa, getCss('--gold'), 2);
    glowLine(g, pf, getCss('--pink'), 2);
    return;
  }
  const col = getCss('--gold');
  if (!scopeData) {
    // Idle: show what oscillator 1 is set to, faintly.
    const type = Math.round(sRaw(S().osc0 + S().type));
    const pts = [];
    for (let i = 0; i <= 480; i++) pts.push([i / 480 * w, h / 2 - oscShape(type, sRaw(S().osc0 + S().p0), i / 480 * 4) * h * 0.3]);
    midline(g, w, h);
    g.globalAlpha = 0.6; fillTo(g, pts, h / 2, col); glowLine(g, pts, col, 2); g.globalAlpha = 1;
    g.fillStyle = 'rgba(138,155,184,0.8)';
    g.font = '11px Geist, sans-serif';
    g.fillText(node ? 'play a key' : 'engine idle · press Power, then play the keys', 14, 20);
    return;
  }
  // Trigger on a rising zero crossing for a steady picture.
  let start = 0;
  for (let i = 1; i < scopeData.length / 2; i++) if (scopeData[i - 1] <= 0 && scopeData[i] > 0) { start = i; break; }
  const n = Math.min(512, scopeData.length - start);
  const pts = [];
  for (let i = 0; i < n; i++) pts.push([i / (n - 1) * w, h / 2 - Math.max(-1, Math.min(1, scopeData[start + i] * 1.4)) * h * 0.44]);
  midline(g, w, h);
  fillTo(g, pts, h / 2, col);
  glowLine(g, pts, col, 2);
}

function drawVu() {
  const c = $('vu');
  const [g, w, h] = fitCanvas(c);
  g.clearRect(0, 0, w, h);
  const segs = 40;
  const sh = (h - 10) / segs;
  for (let ch = 0; ch < 2; ch++) {
    const v = telem ? telem[ch] : 0;
    const db = v > 0 ? 20 * Math.log10(v) : -90;
    const lit = Math.round(((db + 60) / 66) * segs);
    for (let i = 0; i < segs; i++) {
      const x = 6 + ch * ((w - 12) / 2 + 2);
      const y = h - 5 - (i + 1) * sh;
      const on = i < lit;
      const col = i > segs * 0.9 ? '#ff5d6c' : i > segs * 0.72 ? '#fbbf24' : '#34d399';
      g.fillStyle = on ? col : 'rgba(255,255,255,0.05)';
      if (on) { g.shadowColor = col; g.shadowBlur = 6; } else g.shadowBlur = 0;
      g.fillRect(x, y + 1, (w - 12) / 2 - 2, sh - 2);
    }
  }
  g.shadowBlur = 0;
}

const cssCache = {};
function getCss(v) {
  return cssCache[v] || (cssCache[v] = getComputedStyle(document.documentElement).getPropertyValue(v).trim());
}

// ---------------------------------------------------------------------------------------
// panels

const OSC_COLORS = ['--cyan', '--violet', '--teal'];

function buildOsc(o) {
  const s = S();
  const base = s.osc0 + o * s.oscStride;
  const p = $('osc' + o);
  p.innerHTML = '';
  const color = getCss(OSC_COLORS[o]);
  const head = el('div', 'panel-head', `<h3><i class="dot" style="background:${color};box-shadow:0 0 8px ${color}"></i>Osc ${o + 1}</h3>`);
  const chip = el('div', 'lcd-chip small', '<label>Type</label>');
  const sel = el('select');
  chip.append(sel);
  head.append(chip);
  p.append(head);
  const scr = el('canvas', 'mini-screen');
  p.append(scr);
  const step = el('div', 'stepper', '<button class="chip">−</button><b></b><button class="chip">+</button>');
  const [dn, up] = step.querySelectorAll('button');
  const ob = step.querySelector('b');
  dn.onclick = () => { sSetInt(base + s.octave, Math.round(sRaw(base + s.octave)) - 1); refreshAll(); };
  up.onclick = () => { sSetInt(base + s.octave, Math.round(sRaw(base + s.octave)) + 1); refreshAll(); };
  head.insertBefore(step, chip);
  const row = el('div', 'knob-row');
  row.append(sceneKnob(base + s.pitch, 'Pitch', 'semi', color, { small: true, tiny: true, bipolar: true }).el);
  for (let i = 0; i < 7; i++) {
    const id = base + s.p0 + i;
    const k = Knob({
      small: true,
      tiny: true,
      color,
      bipolar: () => E.rt_scene_bipolar(scene, id) === 1,
      label: () => sceneLabel(scene, id) || '—',
      get01: sGet01(id),
      set01: sSet01(id),
      fmt: () => (E.rt_scene_bipolar(scene, id) === 1 ? fmt.bip(2 * E.rt_scene_get01(scene, id) - 1) : fmt.pct(E.rt_scene_get01(scene, id))),
      off: () => E.rt_scene_deactivated(scene, id) === 1 || !sceneLabel(scene, id),
      after: () => drawOscPreview(scr, Math.round(sRaw(base + s.type)), sRaw(base + s.p0), color),
    });
    row.append(k.el);
  }
  p.append(row);
  Select(sel, META.osc, () => Math.round(sRaw(base + s.type)), (t) => call('rt_set_osc_type', scene, o, t));
  widgets.push({
    refresh() {
      const oct = Math.round(sRaw(base + s.octave));
      ob.textContent = 'Oct ' + (oct > 0 ? '+' : '') + oct;
      drawOscPreview(scr, Math.round(sRaw(base + s.type)), sRaw(base + s.p0), color);
    },
  });
}

function buildMixer() {
  const s = S();
  const names = ['Osc 1', 'Osc 2', 'Osc 3', '1 × 2', '2 × 3', 'Noise'];
  const box = $('mixerFaders');
  names.forEach((n, i) => {
    const f = Fader({ label: n, height: 132, get01: sGet01(s.lvl[i]), set01: sSet01(s.lvl[i]), fmt: () => fmt.ampdb(sRaw(s.lvl[i])) });
    const led = el('div', 'mute-led');
    led.title = 'Mute';
    led.onclick = () => { sSetInt(s.mute[i], sRaw(s.mute[i]) > 0.5 ? 0 : 1); refreshAll(); };
    f.el.append(led);
    widgets.push({ refresh() { led.classList.toggle('on', sRaw(s.mute[i]) > 0.5); } });
    box.append(f.el);
  });
  Select($('fmMode'), META.fm, () => Math.round(sRaw(s.fmswitch)), (v) => sSetInt(s.fmswitch, v));
}

function buildFilters() {
  const s = S();
  const unit = (box, n, type, cut, res, env, col) => {
    box.innerHTML = `<h4><i class="dot ${col}"></i>Filter ${n}</h4>`;
    const chip = el('div', 'lcd-chip small', '<label>Type</label>');
    const sel = el('select');
    chip.append(sel);
    box.append(chip);
    Select(sel, META.filters, () => Math.round(sRaw(type)), (v) => sSetInt(type, v));
    const row = el('div', 'knob-row');
    const c = getCss(col === 'c-amber' ? '--gold' : '--cyan');
    row.append(
      sceneKnob(cut, 'Cutoff', 'hz', c, { small: true }).el,
      sceneKnob(res, 'Resonance', 'pct', c, { small: true }).el,
      sceneKnob(env, 'Env Amt', 'semi', c, { small: true, bipolar: true }).el,
    );
    box.append(row);
  };
  unit($('f1'), 1, s.f1type, s.f1cut, s.f1res, s.f1env, 'c-amber');
  unit($('f2'), 2, s.f2type, s.f2cut, s.f2res, s.f2env, 'c-cyan');
  const ws = $('ws');
  ws.innerHTML = '<h4><i class="dot c-coral"></i>Shaper</h4>';
  const chip = el('div', 'lcd-chip small', '<label>Type</label>');
  const sel = el('select');
  chip.append(sel);
  ws.append(chip);
  Select(sel, META.shapers, () => Math.round(sRaw(s.wstype)), (v) => sSetInt(s.wstype, v));
  const row = el('div', 'knob-row');
  const c = getCss('--coral');
  row.append(sceneKnob(s.wsdrive, 'Drive', 'db', c, { small: true }).el, sceneKnob(s.feedback, 'Feedback', 'bip', c, { small: true, bipolar: true }).el);
  ws.append(row);
  Select($('filterConfig'), META.configs, () => Math.round(sRaw(s.config)), (v) => sSetInt(s.config, v));
}

function buildEnv(e) {
  const s = S();
  const id = s.env0 + e * s.envStride;
  const p = $('env' + e);
  const colVar = e ? '--pink' : '--gold';
  const color = getCss(colVar);
  p.innerHTML = `<div class="panel-head"><h3><i class="dot ${e ? 'c-pink' : 'c-amber'}"></i>${e ? 'Filter' : 'Amp'} Envelope</h3></div>`;
  const scr = el('canvas', 'mini-screen');
  p.append(scr);
  const row = el('div', 'env-faders');
  [['A', 0, 'time'], ['D', 2, 'time'], ['S', 4, 'pct'], ['R', 5, 'time']].forEach(([n, off, kind]) => {
    const f = Fader({
      label: n,
      height: 92,
      get01: sGet01(id + off),
      set01: sSet01(id + off),
      fmt: () => (kind === 'pct' ? fmt.pct(E.rt_scene_get01(scene, id + off)) : fmt.time(sRaw(id + off))),
      after: () => drawEnv(scr, id, color),
    });
    row.append(f.el);
  });
  p.append(row);
  widgets.push({ refresh() { drawEnv(scr, id, color); } });
}

const LFO_SHAPES = ['Sine', 'Triangle', 'Square', 'Ramp', 'Noise', 'S&H', 'Envelope', 'Step Seq', 'MSEG', 'Formula'];
function buildLfo() {
  const s = S();
  const b = s.lfo0;
  const p = $('lfo0');
  const color = getCss('--cyan');
  p.innerHTML = '<div class="panel-head"><h3><i class="dot c-cyan"></i>LFO 1</h3></div>';
  const chip = el('div', 'lcd-chip small', '<label>Shape</label>');
  const sel = el('select');
  chip.append(sel);
  p.querySelector('.panel-head').append(chip);
  Select(sel, LFO_SHAPES, () => Math.round(sRaw(b)), (v) => sSetInt(b, v));
  const scr = el('canvas', 'mini-screen');
  p.append(scr);
  const row = el('div', 'knob-row');
  row.append(
    sceneKnob(b + 1, 'Rate', 'lforate', color, { small: true, after: () => drawLfo(scr, color) }).el,
    sceneKnob(b + 3, 'Amount', 'bip', color, { small: true, bipolar: true, after: () => drawLfo(scr, color) }).el,
    sceneKnob(b + 4, 'Deform', 'bip', color, { small: true, bipolar: true, after: () => drawLfo(scr, color) }).el,
  );
  p.append(row);
  widgets.push({ refresh() { drawLfo(scr, color); } });
}

const MACRO_COLORS = ['--gold', '--cyan', '--violet', '--pink', '--green', '--teal', '--coral', '--amber'];
function buildMacros() {
  const row = $('macroRow');
  for (let i = 0; i < 8; i++) {
    const k = Knob({
      label: 'Macro ' + (i + 1),
      color: getCss(MACRO_COLORS[i]),
      get01: () => E.rt_get_param(1 + i),
      set01: (v) => call('rt_set_param', 1 + i, v),
    });
    row.append(k.el);
  }
}

const FX_SLOTS = [[0, 'Insert A1', -1], [1, 'Insert A2', -1], [4, 'Send 1', 0], [5, 'Send 2', 1]];
function buildFx() {
  const rack = $('fxRack');
  rack.innerHTML = '';
  const g = G();
  const s = S();
  for (const [slot, name, send] of FX_SLOTS) {
    const box = el('div', 'fx-slot');
    const head = el('header', '', `<i class="bezel"></i><span>${name}</span>`);
    const chip = el('div', 'lcd-chip small');
    const sel = el('select');
    chip.append(sel);
    head.append(chip);
    box.append(head);
    const typeId = g.fx0 + slot * g.fxStride;
    const body = el('div', 'knob-row');
    box.append(body);
    rack.append(box);
    const rebuild = () => {
      body.innerHTML = '';
      const t = Math.round(E.rt_global_raw(typeId));
      box.classList.toggle('on', t !== 0);
      if (t === 0) { body.append(el('div', 'empty', 'empty slot · choose an effect')); return; }
      let n = 0;
      for (let i = 0; i < 12 && n < (send >= 0 ? 3 : 4); i++) {
        const id = typeId + 1 + i;
        const lbl = globalLabel(id);
        if (!lbl) continue;
        n++;
        const k = Knob({ small: true, color: getCss('--violet'), label: lbl, get01: () => E.rt_global_get01(id), set01: (v) => call('rt_global_set01', id, v) });
        k.refresh();
        body.append(k.el);
      }
      if (send >= 0) {
        const k = Knob({ small: true, color: getCss('--gold'), label: 'Send', get01: sGet01(s.send + send), set01: sSet01(s.send + send), fmt: () => fmt.ampdb(sRaw(s.send + send)) });
        const r = Knob({ small: true, color: getCss('--gold'), label: 'Return', get01: () => E.rt_global_get01(g.fxret + send), set01: (v) => call('rt_global_set01', g.fxret + send, v), fmt: () => fmt.ampdb(E.rt_global_raw(g.fxret + send)) });
        k.refresh(); r.refresh();
        body.append(k.el, r.el);
      }
    };
    Select(sel, META.fx, () => Math.round(E.rt_global_raw(typeId)), (t) => { call('rt_set_fx_type', slot, t); rebuild(); });
    widgets.push({ refresh: rebuild });
  }
}

function buildMaster() {
  const g = G();
  const box = $('masterFader');
  const f = Fader({
    bare: true, big: true, mount: box.parentElement, label: '',
    get01: () => E.rt_global_get01(g.volume),
    set01: (v) => call('rt_global_set01', g.volume, v),
    onShow: () => { $('masterDb').textContent = fmt.db(E.rt_global_raw(g.volume)); },
  });
  box.replaceWith(f.el);
  f.el.id = 'masterFader';
  box.parentElement && box.remove();
  $('masterFader').parentElement.insertBefore(f.el, $('vu'));
}

function buildSceneOut() {
  const s = S();
  const box = $('sceneOut');
  const c = getCss('--gold');
  box.append(
    sceneKnob(s.volume, 'Scene Vol', 'ampdb', c, { small: true, tiny: true }).el,
    sceneKnob(s.pan, 'Pan', 'bip', c, { small: true, tiny: true, bipolar: true }).el,
    sceneKnob(s.width, 'Width', 'bip', c, { small: true, tiny: true, bipolar: true }).el,
  );
}

function buildTopbar() {
  const s = S();
  Select($('playMode'), META.playmodes, () => Math.round(sRaw(s.polymode)), (v) => sSetInt(s.polymode, v));
  const gk = $('glideKnob');
  const gw = {
    refresh() {
      const v = E.rt_scene_get01(scene, s.porta);
      gk.style.setProperty('--rot', (-135 + 270 * v) + 'deg');
      $('glideVal').textContent = v < 0.001 ? 'off' : fmt.time(sRaw(s.porta));
    },
  };
  dragValue(gk, sGet01(s.porta), (v) => { call('rt_scene_set01', scene, s.porta, v); gw.refresh(); }, { span: 140, reset: () => 0 });
  widgets.push(gw);
  for (const b of document.querySelectorAll('#sceneSeg button')) {
    b.onclick = () => {
      scene = +b.dataset.scene;
      document.querySelectorAll('#sceneSeg button').forEach((x) => x.classList.toggle('active', x === b));
      call('rt_global_set_int', G().active, scene);
      widgets.forEach((w) => w.resetDefault && w.resetDefault());
      refreshAll();
    };
  }
  $('panicBtn').onclick = () => { play('rt_panic'); };
  $('prevPreset').onclick = () => loadPreset((E.rt_current_preset() + META.presets.length - 1) % META.presets.length);
  $('nextPreset').onclick = () => loadPreset((E.rt_current_preset() + 1) % META.presets.length);
  $('presetName').onclick = openLibrary;
  $('libBtn').onclick = openLibrary;
  $('libClose').onclick = () => ($('library').hidden = true);
  $('libFilter').oninput = renderLibrary;
  $('library').onclick = (e) => { if (e.target === $('library')) $('library').hidden = true; };
  for (const b of document.querySelectorAll('#viewTabs button')) {
    b.onclick = () => {
      document.querySelectorAll('#viewTabs button').forEach((x) => x.classList.toggle('active', x === b));
      drawScope();
    };
  }
  $('powerBtn').onclick = togglePower;
}

// ---------------------------------------------------------------------------------------
// presets / library

let libCat = 'Init';
function loadPreset(i) {
  call('rt_load_preset', i);
  widgets.forEach((w) => w.resetDefault && w.resetDefault());
  refreshAll();
}
function openLibrary() {
  $('library').hidden = false;
  const cur = META.presets[E.rt_current_preset()];
  if (cur) libCat = cur.category;
  renderLibrary();
  $('libFilter').focus();
}
function renderLibrary() {
  // Sidebar: Init, then Factory categories, then artists, each with a count.
  const counts = new Map();
  for (const p of META.presets) counts.set(p.category, (counts.get(p.category) || 0) + 1);
  const groups = [['', ['Init']], ['Factory', []], ['Artists', []]];
  for (const c of [...counts.keys()].sort((x, y) => x.localeCompare(y))) {
    if (c.startsWith('Factory/')) groups[1][1].push(c);
    else if (c.startsWith('Artists/')) groups[2][1].push(c);
    else if (c !== 'Init') groups[0][1].push(c);
  }
  const cb = $('libCats');
  cb.innerHTML = '';
  for (const [title, cats] of groups) {
    if (!cats.length) continue;
    if (title) cb.append(el('h5', '', `${title}<span>${cats.reduce((n, c) => n + (counts.get(c) || 0), 0)}</span>`));
    for (const c of cats) {
      const b = el('button', c === libCat ? 'active' : '', `${c.replace(/^(Factory|Artists)\//, '')}<span>${counts.get(c) || 0}</span>`);
      b.onclick = () => { libCat = c; $('libFilter').value = ''; renderLibrary(); };
      cb.append(b);
    }
  }
  const q = $('libFilter').value.trim().toLowerCase();
  const list = $('libList');
  list.innerHTML = '';
  let shown = 0;
  META.presets.forEach((p, i) => {
    if (q) {
      if (!(p.name + ' ' + p.category + ' ' + p.author).toLowerCase().includes(q)) return;
    } else if (p.category !== libCat) return;
    if (shown++ > 600) return;
    const sub = p.category.replace(/^(Factory|Artists)\//, '');
    const b = el('button', i === E.rt_current_preset() ? 'cur' : '', `${p.name}<em>${q ? sub + ' · ' : ''}${p.author}</em>`);
    b.onclick = () => { loadPreset(i); $('library').hidden = true; };
    list.append(b);
  });
  $('libCount').textContent = META.presets.length.toLocaleString();
  $('libHead').textContent = q ? `${shown} matches` : libCat.replace(/^(Factory|Artists)\//, '');
}
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') $('library').hidden = true;
});

// ---------------------------------------------------------------------------------------
// keyboard

let baseNote = 48;
const KEYMAP = 'awsedftgyhujkolp;\'';
const held = new Map();
function noteOn(n, v = 0.8) {
  if (n < 0 || n > 127) return;
  play('rt_note_on', n, v);
  const k = document.querySelector(`.key[data-n="${n}"]`);
  if (k) k.classList.add('down');
}
function noteOff(n) {
  play('rt_note_off', n);
  const k = document.querySelector(`.key[data-n="${n}"]`);
  if (k) k.classList.remove('down');
}
function buildKeyboard() {
  const kb = $('keyboard');
  kb.innerHTML = '';
  const whites = [0, 2, 4, 5, 7, 9, 11];
  const octaves = 4;
  const nW = octaves * 7 + 1;
  const ww = 100 / nW;
  let wi = 0;
  for (let n = baseNote; n <= baseNote + octaves * 12; n++) {
    const pc = n % 12;
    const k = el('div', 'key ' + (whites.includes(pc) ? 'w' : 'b'));
    k.dataset.n = n;
    if (whites.includes(pc)) {
      k.style.left = wi * ww + '%';
      k.style.width = ww + '%';
      if (pc === 0) k.innerHTML = `<small>C${Math.floor(n / 12) - 1}</small>`;
      wi++;
    } else {
      k.style.left = (wi * ww - ww * 0.32) + '%';
      k.style.width = ww * 0.64 + '%';
    }
    k.addEventListener('pointerdown', (e) => {
      k.setPointerCapture(e.pointerId);
      const r = k.getBoundingClientRect();
      noteOn(n, 0.45 + 0.55 * Math.min(1, (e.clientY - r.top) / r.height));
    });
    k.addEventListener('pointerup', () => noteOff(n));
    k.addEventListener('pointercancel', () => noteOff(n));
    kb.append(k);
  }
  $('octLabel').textContent = 'C' + (Math.floor(baseNote / 12) - 1);
}
window.addEventListener('keydown', (e) => {
  if (e.repeat || e.target.tagName === 'INPUT' || e.metaKey || e.ctrlKey) return;
  const k = e.key.toLowerCase();
  if (k === 'z' || k === 'x') {
    baseNote = Math.max(12, Math.min(96, baseNote + (k === 'z' ? -12 : 12)));
    buildKeyboard();
    return;
  }
  const i = KEYMAP.indexOf(k);
  if (i >= 0 && !held.has(k)) { const n = baseNote + i; held.set(k, n); noteOn(n); }
});
window.addEventListener('keyup', (e) => {
  const k = e.key.toLowerCase();
  if (held.has(k)) { noteOff(held.get(k)); held.delete(k); }
});

function buildWheels() {
  const wheel = (id, init, onMove, spring) => {
    const w = $(id);
    const thumb = w.querySelector('span');
    let v = init;
    const show = () => (thumb.style.top = (8 + (1 - v) * (w.clientHeight - 16)) + 'px');
    show();
    w.addEventListener('pointerdown', (e) => { w.setPointerCapture(e.pointerId); });
    w.addEventListener('pointermove', (e) => {
      if (!w.hasPointerCapture(e.pointerId)) return;
      const r = w.getBoundingClientRect();
      v = Math.min(1, Math.max(0, 1 - (e.clientY - r.top - 8) / (r.height - 16)));
      show();
      onMove(v);
    });
    w.addEventListener('pointerup', () => { if (spring) { v = init; show(); onMove(v); } });
  };
  wheel('pbWheel', 0.5, (v) => play('rt_pitch_bend', v * 2 - 1), true);
  wheel('modWheel', 0, (v) => play('rt_cc', 1, v), false);
  $('octDown').onclick = () => { baseNote = Math.max(12, baseNote - 12); buildKeyboard(); };
  $('octUp').onclick = () => { baseNote = Math.min(96, baseNote + 12); buildKeyboard(); };
}

// ---------------------------------------------------------------------------------------
// audio

async function togglePower() {
  if (ctx) {
    await ctx.close();
    ctx = null;
    node = null;
    scopeData = null;
    telem = null;
    setStatus(false);
    return;
  }
  ctx = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
  await ctx.audioWorklet.addModule('riptide-worklet.js');
  node = new AudioWorkletNode(ctx, 'riptide-processor', {
    numberOfInputs: 0,
    numberOfOutputs: 1,
    outputChannelCount: [2],
    processorOptions: { wasm: WASM_BYTES.slice(0) },
  });
  node.port.onmessage = (ev) => {
    telem = ev.data.telem;
    scopeData = ev.data.scope;
  };
  node.port.postMessage([...replay.values()]);
  node.connect(ctx.destination);
  setStatus(true);
}

function setStatus(on) {
  $('powerBtn').classList.toggle('on', on);
  $('powerText').textContent = on ? 'On' : 'Power';
  $('status').classList.toggle('live', on);
  $('statusText').textContent = on ? `Rust ${Math.round((ctx?.sampleRate || 48000) / 1000)} kHz LIVE` : 'Engine idle · click Power';
}

// ---------------------------------------------------------------------------------------

function refreshAll() {
  for (const w of widgets) w.refresh();
  const p = META.presets[E.rt_current_preset()] || { name: 'Init', category: 'Init' };
  $('presetTitle').textContent = p.name;
  $('presetCat').textContent = p.category.replace(/^(Factory|Artists)\//, '');
  drawScope();
}

function frame() {
  if (node) {
    drawScope();
    drawVu();
    if (telem) $('voiceCount').textContent = Math.round(telem[2]) + (Math.round(telem[2]) === 1 ? ' voice' : ' voices');
  }
  requestAnimationFrame(frame);
}

async function boot() {
  const resp = await fetch('riptide_rt.wasm');
  WASM_BYTES = await resp.arrayBuffer();
  const inst = await WebAssembly.instantiate(WASM_BYTES, {});
  E = inst.instance.exports;
  E.rt_init(48000);
  META = JSON.parse(dec.decode(new Uint8Array(E.memory.buffer, E.rt_meta_ptr(), E.rt_meta_len())));
  $('libCount').textContent = META.presets.length;
  buildTopbar();
  for (let o = 0; o < 3; o++) buildOsc(o);
  buildMixer();
  buildFilters();
  buildEnv(0);
  buildEnv(1);
  buildLfo();
  buildMacros();
  buildFx();
  buildMaster();
  buildSceneOut();
  buildKeyboard();
  buildWheels();
  refreshAll();
  drawVu();
  window.addEventListener('resize', refreshAll);
  requestAnimationFrame(frame);
}

boot().catch((e) => {
  $('statusText').textContent = 'Failed to load engine: ' + e.message;
  console.error(e);
});
