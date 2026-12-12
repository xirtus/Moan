// SPDX-License-Identifier: GPL-3.0-or-later
// SYMP Freyja studio, part 2: the vertical page stack (PLAY plus a page for every part of the engine)
// and the controls used on those pages. Loaded after freyja.js.
'use strict';
const PAGE_NAMES = ['PLAY', 'OSC', 'FILTER', 'MOD', 'ENV', 'ARP', 'FX'];
const PAGE_BUILD = [null, buildOscPage, buildFilterPage, buildModPage, buildEnvPage, buildArpPage, buildFxPage];
const PAGE_H = 760;
const pages = [];
let curPage = 0;
const pageMarks = [];

// ------------------------------------------------------------------ page stack
function buildPages(svg) {
  const defs = svg.querySelector('defs');
  const cp = el('clipPath', { id: 'pageclip' }, defs);
  el('rect', { x: 54, y: 131, width: 1332, height: 757 }, cp);
  const root = el('g', { 'clip-path': 'url(#pageclip)' }, svg);
  const wrap = document.createElement('div');
  Object.assign(wrap.style, { position: 'absolute', inset: '0', pointerEvents: 'none', clipPath: 'inset(131px 54px 152px 54px)' });
  document.getElementById('stage').appendChild(wrap);
  PAGE_NAMES.forEach((name, index) => {
    const g = el('g', {}, root);
    const div = document.createElement('div');
    div.style.cssText = 'position:absolute;inset:0;pointer-events:none';
    wrap.appendChild(div);
    pages.push({ index, name, g, div, build: PAGE_BUILD[index] });
  });
  // page markers engraved down the left walnut cheek
  const y0 = 170, dy = 112;
  PAGE_NAMES.forEach((n, i) => {
    const g = el('g', {}, svg);
    const cy = y0 + i * dy;
    el('rect', { x: 14, y: cy - 50, width: 40, height: 100, fill: 'transparent' }, g);
    const led = el('circle', { cx: 34, cy: cy - 36, r: 3.4 }, g);
    const t = el('text', { x: 34, y: cy + 8, transform: `rotate(-90 34 ${cy + 8})`, 'text-anchor': 'middle', style: 'font:700 10px Geist;letter-spacing:.28em' }, g);
    t.textContent = n;
    clickable(g, `${n} page`, () => goPage(i));
    pageMarks.push({ led, t });
  });
  // up / down chevrons on the right cheek
  [[-1, 400, 'M0 10 L9 0 L18 10'], [1, 640, 'M0 0 L9 10 L18 10 L18 10 M0 0 L9 10 L18 0']].forEach(([d, cy, path]) => {
    const g = el('g', {}, svg);
    el('rect', { x: 1388, y: cy - 60, width: 36, height: 120, fill: 'transparent' }, g);
    el('path', { d: d < 0 ? 'M0 10 L9 0 L18 10' : 'M0 0 L9 10 L18 0', transform: `translate(1397 ${cy - 5})`, fill: 'none', stroke: '#e9c9a0', 'stroke-width': 2.4, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', opacity: .75 }, g);
    clickable(g, d < 0 ? 'Previous page' : 'Next page', () => goPage(curPage + d));
    pageMarks[`arrow${d}`] = g;
    void path;
  });
  layoutPages(false);
  // wheel over empty panel, swipes, keys
  const stage = document.getElementById('stage');
  let acc = 0, lock = 0;
  stage.addEventListener('wheel', (e) => {
    if (e.defaultPrevented || e.target.closest('#lib')) return;
    if (e.clientY > stage.getBoundingClientRect().top + 888 * panelScale) return;
    e.preventDefault();
    const now = performance.now();
    if (now < lock) return;
    acc += e.deltaY;
    if (Math.abs(acc) > 60) { goPage(curPage + Math.sign(acc)); acc = 0; lock = now + 520; }
  }, { passive: false });
  let sy = null;
  stage.addEventListener('pointerdown', (e) => {
    if (e.target.closest('.knob,.fader,.btn,.cable,[data-note]') || e.button !== 0) { sy = null; return; }
    sy = e.clientY;
  });
  window.addEventListener('pointerup', (e) => {
    if (sy === null) return;
    const d = e.clientY - sy; sy = null;
    if (Math.abs(d) > 90 * panelScale) goPage(curPage + (d < 0 ? 1 : -1));
  });
  window.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || e.target.tagName === 'INPUT' || !document.getElementById('lib').hidden) return;
    const a = document.activeElement;
    if (a && a.closest && a.closest('.knob,.fader')) return;
    if (e.key === 'ArrowDown' || e.key === 'PageDown') { goPage(curPage + 1); e.preventDefault(); }
    if (e.key === 'ArrowUp' || e.key === 'PageUp') { goPage(curPage - 1); e.preventDefault(); }
  });
}
let hideTimer = 0;
function layoutPages(anim) {
  pages.forEach((p) => {
    const y = (p.index - curPage) * PAGE_H;
    for (const e of [p.g, p.div]) {
      e.style.transition = anim ? 'transform .5s cubic-bezier(.2,.8,.2,1)' : 'none';
      e.style.transform = `translateY(${y}px)`;
    }
  });
  pageMarks.forEach((m, i) => {
    const on = i === curPage;
    m.led.setAttribute('fill', on ? VFD_C : '#1b0e07');
    m.led.setAttribute('filter', on ? 'url(#glowS)' : '');
    m.t.setAttribute('fill', on ? '#f6dcc0' : '#c49a72');
    m.t.setAttribute('opacity', on ? 1 : .55);
  });
  if (pageMarks['arrow-1']) { pageMarks['arrow-1'].style.opacity = curPage > 0 ? 1 : .25; pageMarks.arrow1.style.opacity = curPage < pages.length - 1 ? 1 : .25; }
}
function goPage(i) {
  i = clamp(i, 0, pages.length - 1);
  if (i === curPage) return;
  const from = curPage;
  curPage = i;
  pages.forEach((p) => { if (p.index === i || p.index === from) { p.g.style.visibility = ''; p.div.style.visibility = ''; } });
  layoutPages(true);
  refresh();
  clearTimeout(hideTimer);
  hideTimer = setTimeout(() => pages.forEach((p) => { const v = p.index === curPage ? '' : 'hidden'; p.g.style.visibility = v; p.div.style.visibility = v; }), 540);
  try { localStorage.setItem('freyja.page', String(i)); } catch (_) { /* ignore */ }
}
function linkTo(p, x, y, w, h, page, ret) {
  const r = el('rect', { x, y, width: w, height: h, fill: 'transparent' }, p);
  clickable(r, `Open the ${PAGE_NAMES[page]} page`, () => goPage(page));
  return ret;
}

// ------------------------------------------------------------------ small controls
const pct = (v) => `${Math.round(v * 100)}%`;
const bpct = (v) => `${v > 0 ? '+' : ''}${Math.round(v * 100)}%`;
const dbf = (v) => (v <= -59.9 ? 'off' : `${v.toFixed(1)} dB`);
const hzf = (v) => (v >= 1000 ? `${(v / 1000).toFixed(2)} kHz` : `${v < 10 ? v.toFixed(2) : Math.round(v)} Hz`);
const secf = (v) => (v < 1 ? `${Math.round(v * 1000)} ms` : `${v.toFixed(2)} s`);
const DEN = [1, 2, 4, 8, 12, 16, 24, 32, 48];
function kn(p, x, y, s, label, id, min, max, o = {}) {
  return knob(p, x, y, s, Object.assign({ label, aria: o.aria || `${label.toLowerCase()} (${id})`, min, max, def: o.def ?? (P[id] ? P[id][2] : min), color: o.c || '#e6eefb', get: () => get(id), set: (v) => set(id, v), fmt: o.fmt || pct }, o));
}
function tog(p, x, y, w, label, isOn, flip, color) {
  const g = el('g', {}, p);
  const h = 34;
  const led = el('circle', { cx: x + w / 2, cy: y - 7, r: 2.8 }, g);
  el('rect', { x, y: y + 3, width: w, height: h, rx: 2, fill: '#000', opacity: .5, filter: 'url(#soft)' }, g);
  el('rect', { x, y, width: w, height: h, rx: 2, fill: 'url(#keyface)', stroke: '#0e0f10', 'stroke-width': .8 }, g);
  el('rect', { x: x + 1, y: y + 1, width: w - 2, height: 1.2, fill: '#fff', opacity: .12 }, g);
  const t = el('text', { x: x + w / 2, y: y + h / 2 + 4, class: 'seg' }, g); t.textContent = label;
  clickable(g, label, () => { flip(); refresh(); });
  addUpd(() => { const on = isOn(); led.setAttribute('fill', on ? (color || VFD_C) : '#1a1f29'); led.setAttribute('filter', on ? 'url(#glowS)' : ''); t.setAttribute('class', on ? 'seg on' : 'seg'); g.setAttribute('aria-pressed', on); });
  return g;
}
function togId(p, x, y, w, label, id, color) { return tog(p, x, y, w, label, () => get(id) > 0.5, () => set(id, get(id) > 0.5 ? 0 : 1), color); }
function sel(p, x, y, w, items, getV, setV, label, cols) {
  const g = el('g', {}, p);
  if (label) el('text', { x: x + w / 2, y: y - 8, class: 'lbs' }, g).textContent = label;
  el('rect', { x, y, width: w, height: 32, rx: 16, fill: '#0b0f16', stroke: '#2a3242' }, g);
  const t = el('text', { x: x + w / 2 - 6, y: y + 21, class: 'typ', 'text-anchor': 'middle' }, g);
  el('path', { d: `M${x + w - 22} ${y + 13} l5 6 l5 -6`, fill: 'none', stroke: '#8fa0bb', 'stroke-width': 1.6 }, g);
  const list = typeof items === 'function' ? items : () => items;
  clickable(g, label || 'choose', (ev) => menu(list(), ev, getV(), (v) => { setV(v); refresh(); }, cols));
  addUpd(() => { const v = getV(); const it = list().find((q) => q[0] === v); let s = it ? it[1] : String(v); if (s.length > Math.floor(w / 9)) s = s.slice(0, Math.floor(w / 9) - 1) + '…'; t.textContent = s; });
  return g;
}
function selId(p, x, y, w, items, id, label, cols) { return sel(p, x, y, w, items, () => Math.round(get(id)), (v) => set(id, v), label, cols); }
function hsl(p, x, y, w, id, min, max, color, label) {
  const g = el('g', { class: 'fader', tabindex: 0, role: 'slider', 'aria-label': label || id }, p);
  el('rect', { x: x - 6, y: y - 16, width: w + 12, height: 32, fill: 'transparent' }, g);
  el('rect', { x, y: y - 3, width: w, height: 6, rx: 3, fill: '#05070a', stroke: '#262e3b' }, g);
  const bip = min < 0;
  if (bip) el('line', { x1: x + w / 2, x2: x + w / 2, y1: y - 9, y2: y + 9, stroke: '#3a4252' }, g);
  const fill = el('rect', { y: y - 2, height: 4, rx: 2, fill: color, filter: 'url(#glowS)' }, g);
  const cap = el('rect', { y: y - 12, width: 14, height: 24, rx: 3, fill: 'url(#fadercap)', stroke: '#05070a' }, g);
  const upd = () => {
    const v = get(id), t = clamp((v - min) / (max - min), 0, 1), cx = x + t * w, c0 = bip ? x + w / 2 : x;
    fill.setAttribute('x', Math.min(cx, c0)); fill.setAttribute('width', Math.abs(cx - c0));
    cap.setAttribute('x', cx - 7);
  };
  const show = (e) => tip(`${label || ''}  ${bip ? bpct(get(id)) : pct(get(id))}`, e);
  let acc = 0;
  draggable(g, {
    onDown(e) { acc = get(id); show(e); },
    onDelta(dx, dy, e) { acc = clamp(acc + (dx - dy * 0.5) / panelScale / w * (max - min) * (e.shiftKey ? 0.25 : 1), min, max); set(id, Math.round(acc * 100) / 100); upd(); show(e); },
    onUp() { tip(null); },
    onDbl() { set(id, 0); upd(); },
  });
  g.addEventListener('pointerenter', show); g.addEventListener('pointerleave', () => tip(null));
  g.addEventListener('keydown', (e) => { const d = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? -1 : 0; if (d) { e.preventDefault(); set(id, clamp(Math.round((get(id) + d * 0.01 * (max - min)) * 100) / 100, min, max)); upd(); } });
  addUpd(upd);
  return g;
}
function cardT(p, x, y, w, h, text, color) { card(p, x, y, w, h); return title(p, x + 16, y + 28, text, color); }
function grp(p, show) { const g = el('g', {}, p); addUpd(() => (g.style.display = show() ? '' : 'none')); return g; }
// tempo-synced rate: knob when free, numerator/denominator when synced
function rateOrSync(p, x, y, s, label, freeId, syncId, numId, denId, min, max, map, fmt, color) {
  const free = grp(p, () => get(syncId) < 0.5);
  kn(free, x, y, s, label, freeId, min, max, { map, fmt, c: color });
  const sy = grp(p, () => get(syncId) > 0.5);
  el('text', { x, y: y - 34, class: 'lbs' }, sy).textContent = label;
  selId(sy, x - 52, y - 24, 50, Array.from({ length: 16 }, (_, i) => [i, String(i + 1)]), numId, null, 4);
  selId(sy, x + 2, y - 24, 54, DEN.map((d, i) => [i, `/${d}`]), denId, null, 3);
}

// ------------------------------------------------------------------ OSC page
const VEC_CODES = [101,102,103,104,121,122,123,124,131,132,133,134,141,142,143,144,151,152,153,154,161,162,163,164,171,172,173,174,181,182,183,184,191,192,193,194,201,202,203,204,211,212,213,214,221,222,223,224,231,232,233,234,241,242,243,244,251,252,253,254,261,262,263,264,271,272,273,274,281,282,283,284,291,292,293,294,301,302,303,304,311,312,313,314,321,322,323,324,331,332,333,334,341,342,343,344,351,352,353,354,361,362,363,364,371,372,373,374,381,382,383,384,391,392,393,394,401,402,403,404,411,412,413,414,421,422,423,424,431,432,433,434,441,442,443,444,451,452,453,454,501,502,503,504,505,506,601,602,603,701,702,703,801,802,803];
const VEC_WAVES = () => VEC_CODES.map((v) => [v, wtName(E.ui.fr_map(0, v))]);
const FM_WAVES = () => [[1, 'SINE'], ...VEC_WAVES()];
const CHIP_WAVES = () => [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 701, 702, 703].map((v) => [v, wtName(E.ui.fr_map(2, v))]);
function wtName(i) { return i >= 160 ? `DRAW ${((i - 160) % 3) + 1}` : (E.meta.wtNames[i] || `WAVE ${i}`).replace(/_/g, ' ').toUpperCase(); }
const WT_SETS = () => E.meta.wt2d.map((row, i) => [i + 1, wtName(row[0]).replace(/\s*\d+$/, '')]);
const DRAW_N = { 20: ['wavedraw', 193], 21: ['chipdraw', 32], 22: ['specdraw', 49] };
const oscPageLens = [];
function buildOscPage(pg) {
  for (let o = 0; o < 3; o++) {
    const x = 86 + o * 432, y = 136, w = 408, n = o + 1, c = OSC_C[o], k = (s) => `osc${n}_${s}`, is = (...t) => () => t.includes(get(k('type')));
    cardT(pg, x, y, w, 744, `OSC ${n}`, c);
    sel(pg, x + w - 176, y + 10, 160, OSC_TYPES, () => get(k('type')), (v) => set(k('type'), v));
    const L = lens(pg, x + 14, y + 52, w - 28, 160);
    oscPageLens[o] = L;
    // draw on the lens for the drawable types
    const hit = el('rect', { x: x + 14, y: y + 52, width: w - 28, height: 160, rx: 12, fill: 'transparent', class: 'knob' }, pg);
    let last = null;
    const paint = (e) => {
      const d = DRAW_N[get(k('type'))]; if (!d) return;
      const r = hit.getBoundingClientRect();
      const fx = clamp((e.clientX - r.left) / r.width, 0, 0.9999), fy = clamp(1 - (e.clientY - r.top) / r.height, 0, 1);
      const [kind, N] = d, i = Math.floor(fx * N), v = kind === 'specdraw' ? fy : fy * 2 - 1;
      const from = last ? last[0] : i, fv = last ? last[1] : v;
      const a = Math.min(from, i), b = Math.max(from, i);
      for (let j = a; j <= b; j++) { const t = b === a ? 1 : (j - from) / (i - from); set(`osc${n}_${kind}_values_${j}`, Math.round((fv + (v - fv) * t) * 1000) / 1000); }
      last = [i, v];
    };
    draggable(hit, { onDown: (e) => { last = null; paint(e); }, onDelta: (dx, dy, e) => paint(e), onUp: () => (last = null) });
    hit.style.cursor = 'crosshair';
    const dg = grp(pg, () => !!DRAW_N[get(k('type'))]);
    el('text', { x: x + w / 2, y: y + 236, class: 'lbs' }, dg).textContent = 'DRAW ON THE GLASS';
    // pitch + level
    const ky = y + 290;
    kn(pg, x + 58, ky, 58, 'OCTAVE', k('oct'), -4, 4, { step: 1, bipolar: true, c, fmt: (v) => `${v > 0 ? '+' : ''}${v}` });
    kn(pg, x + 154, ky, 58, 'SEMI', k('semi'), -12, 12, { step: 1, bipolar: true, c, fmt: (v) => `${v > 0 ? '+' : ''}${v} st` });
    kn(pg, x + 250, ky, 58, 'FINE', k('fine'), -50, 50, { bipolar: true, c, fmt: (v) => `${v.toFixed(1)} ct` });
    kn(pg, x + 346, ky, 58, 'LEVEL', k('vol'), -60, 12, { c, def: 0, fmt: dbf, map: { toT: (v) => (v <= -60 ? 0 : Math.pow((v + 60) / 72, 1.6)), fromT: (t) => -60 + 72 * Math.pow(t, 1 / 1.6) } });
    // per-type controls
    const ty = y + 400, k2 = y + 520;
    let g = grp(pg, is(2));
    ['M3 16 L15 4 L15 16 L27 4', 'M3 16 V5 H15 V16 H27 V5', 'M3 16 L9 4 L21 16 L27 4', 'M3 10 C7 0 11 0 15 10 C19 20 23 20 27 10'].forEach((d, i) => {
      const bx = x + 40 + i * 86, bg = el('g', {}, g);
      const r = el('rect', { x: bx, y: ty - 10, width: 70, height: 40, rx: 20, fill: '#0b0f16', stroke: '#262e3b' }, bg);
      const pth = el('path', { d, transform: `translate(${bx + 18} ${ty})`, fill: 'none', 'stroke-width': 1.8, 'stroke-linejoin': 'round' }, bg);
      clickable(bg, ['Saw', 'Pulse', 'Triangle', 'Sine'][i], () => set(k('analog_wave'), i));
      addUpd(() => { const on = get(k('analog_wave')) === i; r.setAttribute('stroke', on ? c : '#262e3b'); pth.setAttribute('stroke', on ? c : '#8fa0bb'); r.setAttribute('filter', on ? 'url(#glowS)' : ''); });
    });
    kn(g, x + 130, k2, 70, 'WIDTH', k('pulsewidth'), 0, 1, { c });
    kn(g, x + 278, k2, 70, 'DRIFT', k('drift'), 0, 1, { c });
    g = grp(pg, is(3));
    selId(g, x + 74, ty - 10, 260, WT_SETS, k('wavetable'), 'WAVETABLE', 3);
    kn(g, x + 130, k2, 70, 'POSITION', k('position'), 0, 1, { c });
    kn(g, x + 278, k2, 70, 'POS MOD', k('pos_mod'), -1, 1, { c, bipolar: true, fmt: bpct });
    g = grp(pg, is(4));
    selId(g, x + 74, ty - 10, 260, WT_SETS, k('wavetable'), 'WAVETABLE', 3);
    kn(g, x + 80, k2, 64, 'MORPH', k('multi_position'), 0, 1, { c });
    kn(g, x + 204, k2, 64, 'DETUNE', k('detune'), 0, 1, { c });
    kn(g, x + 328, k2, 64, 'SPREAD', k('spread'), 0, 1, { c });
    g = grp(pg, is(5));
    ['a', 'b', 'c', 'd'].forEach((q, i) => selId(g, x + 24 + (i % 2) * 186, ty - 10 + Math.floor(i / 2) * 56, 174, VEC_WAVES, k(`vec_${q}`), q.toUpperCase(), 6));
    kn(g, x + 130, k2 + 50, 64, 'X', k('vec_x'), 0, 1, { c });
    kn(g, x + 278, k2 + 50, 64, 'Y', k('vec_y'), 0, 1, { c });
    g = grp(pg, is(6));
    selId(g, x + 24, ty - 10, 170, CHIP_WAVES, k('chipwave'), 'WAVE', 3);
    togId(g, x + 214, ty - 10, 76, 'NOISE', k('chipnoise'), c);
    togId(g, x + 302, ty - 10, 76, 'ARP', k('arp_on'), c);
    kn(g, x + 58, k2, 54, 'SPEED', k('arp_speed'), 1, 100, { c, map: logm(1, 100), fmt: hzf });
    kn(g, x + 154, k2, 54, 'STEP 1', k('step_1'), -12, 12, { c, step: 1, bipolar: true, fmt: (v) => `${v} st` });
    kn(g, x + 250, k2, 54, 'STEP 2', k('step_2'), -12, 12, { c, step: 1, bipolar: true, fmt: (v) => `${v} st` });
    kn(g, x + 346, k2, 54, 'STEP 3', k('step_3'), -12, 12, { c, step: 1, bipolar: true, fmt: (v) => `${v} st` });
    togId(g, x + 308, k2 + 66, 76, '3 STEPS', k('step_3_on'), c);
    for (const t of [7, 8]) {
      g = grp(pg, is(t));
      selId(g, x + 24, ty - 10, 170, FM_WAVES, k('carrier_wave'), 'CARRIER', 6);
      selId(g, x + 214, ty - 10, 170, FM_WAVES, k('modulator_wave'), 'MODULATOR', 6);
      kn(g, x + 80, k2, 64, 'CARRIER ×', k('carrier_ratio'), 1, 16, { c, step: 1, fmt: (v) => `×${v}` });
      kn(g, x + 204, k2, 64, 'MOD ×', k('modulator_ratio'), 1, 16, { c, step: 1, fmt: (v) => `×${v}` });
      kn(g, x + 328, k2, 64, t === 7 ? 'FM' : 'PM', k('fm'), 0, 1, { c });
      if (t === 7) togId(g, x + 166, k2 + 74, 76, 'EXP', k('exp_fm'), c);
    }
    g = grp(pg, is(15));
    kn(g, x + 130, k2 - 20, 74, 'LOWPASS', k('lp'), 80, 18000, { c, map: logm(80, 18000), fmt: hzf });
    kn(g, x + 278, k2 - 20, 74, 'HIGHPASS', k('hp'), 80, 18000, { c, map: logm(80, 18000), fmt: hzf });
    // sync / reset / where it goes
    const by = y + 690;
    let bx = x + 16;
    if (o > 0) { togId(pg, bx, by, 72, 'SYNC', k('sync'), c); bx += 80; }
    togId(pg, bx, by, 72, 'RESET', k('reset'), c); bx += 80;
    el('text', { x: bx + 76, y: by - 10, class: 'lbs' }, pg).textContent = 'TO FILTER';
    togId(pg, bx, by, 72, '1', `fil1_osc${n}`, FIL_C[0]);
    togId(pg, bx + 80, by, 72, '2', `fil2_osc${n}`, FIL_C[1]);
  }
  animHooks.push((now, act, lvl) => {
    if (curPage !== 1) return;
    for (let o = 0; o < 3; o++) {
      const L = oscPageLens[o], type = get(`osc${o + 1}_type`), d = DRAW_N[type];
      if (d) {
        const [kind, N] = d, pts = [];
        for (let i = 0; i < N; i++) {
          const v = get(`osc${o + 1}_${kind}_values_${i}`), y = kind === 'specdraw' ? v * 1.8 - 0.9 : v * 0.92;
          if (kind === 'wavedraw') pts.push([i / (N - 1), y]);
          else if (kind === 'chipdraw') { pts.push([i / N, y]); pts.push([(i + 1) / N, y]); }
          else { pts.push([(i + 0.15) / N, -0.9]); pts.push([(i + 0.15) / N, y]); pts.push([(i + 0.85) / N, y]); pts.push([(i + 0.85) / N, -0.9]); }
        }
        laser(L, pts, { gain: 0.95 });
        continue;
      }
      const w = oscPts(o);
      if (w.off || !w.f) { laser(L, w.pts, { bright: 0.25 }); continue; }
      let pts = w.pts;
      if (type === 15 || act) {
        const N = 300, out = [], sh = phase * (o + 1) * 0.7, ys = []; let mx = 1e-6;
        for (let i = 0; i <= N; i++) { const y = type === 15 ? (Math.random() * 2 - 1) * 0.8 : w.f(i / N * 3 + sh); ys.push(y); mx = Math.max(mx, Math.abs(y)); }
        for (let i = 0; i <= N; i++) out.push([i / N, ys[i] * 0.92 / mx]);
        pts = out;
      }
      laser(L, pts, { bright: act ? 0.75 + lvl * 0.25 : 0.8, gain: 0.95 });
    }
  });
}

// ------------------------------------------------------------------ FILTER page
const VOWELS = ['A', 'E', 'I', 'O', 'U', 'Ä', 'Ö', 'Ü'].map((v, i) => [i, v]);
const filPageLens = [];
function buildFilterPage(pg) {
  const FC = [FIL_C[0], FIL_C[1], '#22d3ee'];
  for (let f = 0; f < 3; f++) {
    const x = 86 + f * 432, y = 136, w = 408, n = f + 1, c = FC[f], k = (s) => `fil${n}_${s}`, is = (...t) => () => t.includes(get(k('type')));
    cardT(pg, x, y, w, 528, f === 2 ? 'FILTER 3 · STEREO' : `FILTER ${n}`, c);
    sel(pg, x + w - 150, y + 10, 134, FIL_TYPES, () => get(k('type')), (v) => set(k('type'), v));
    filPageLens[f] = lens(pg, x + 14, y + 52, w - 28, 130);
    const r1 = y + 262, r2 = y + 380;
    kn(pg, x + 62, r1, 70, 'CUTOFF', k('freq'), 20, 20000, { c, map: logm(20, 20000), fmt: hzf, after: () => refresh() });
    kn(pg, x + 162, r1, 56, 'RES', k('res'), 0, 1, { c, after: () => refresh() });
    kn(pg, x + 258, r1, 56, 'DRIVE', k('saturation'), 0, 1, { c });
    kn(pg, x + 350, r1, 56, 'GAIN', k('gain'), -60, 12, { c, fmt: dbf, def: 0 });
    kn(pg, x + 62, r2, 56, 'ENV', k('env'), -1, 1, { c, bipolar: true, fmt: bpct });
    kn(pg, x + 162, r2, 56, 'VELOCITY', k('vel'), 0, 1, { c });
    kn(pg, x + 258, r2, 56, 'KEY', k('kbd'), 0, 1, { c });
    let g = grp(pg, is(15)); kn(g, x + 350, r2, 56, 'MORPH', k('sem_transition'), -1, 1, { c, bipolar: true, fmt: bpct });
    g = grp(pg, is(35)); kn(g, x + 350, r2, 56, 'MORPH', k('formant_transition'), 0, 1, { c });
    g = grp(pg, is(40)); kn(g, x + 350, r2, 56, 'RING', k('ring_mod_amount'), 0, 1, { c });
    g = grp(pg, is(30)); tog(g, x + 312, r2 - 18, 76, 'INVERT', () => get(k('comb_polarity')) > 0.5, () => set(k('comb_polarity'), get(k('comb_polarity')) > 0.5 ? 0 : 1), c);
    const r3 = y + 470;
    g = grp(pg, is(35));
    selId(g, x + 214, r3 - 14, 82, VOWELS, k('vowel_left'), 'FROM');
    selId(g, x + 308, r3 - 14, 82, VOWELS, k('vowel_right'), 'TO');
    if (f < 2) {
      el('text', { x: x + 16, y: r3 + 7, class: 'lbs', 'text-anchor': 'start' }, pg).textContent = 'IN';
      [1, 2, 3].forEach((s, i) => togId(pg, x + 40 + i * 50, r3 - 14, 44, String(s), k(`osc${s}`), OSC_C[i]));
      if (f === 1) togId(pg, x + 190, r3 - 14, 44, 'F1', 'fil2_fil1', FIL_C[0]);
      togId(pg, x + w - 92, y + 470 + (f === 1 ? 0 : 0) - 14 + (is(35)() ? 0 : 0), 76, 'TO AMP', `fil${n}_to_amp`, AMP_C);
    }
  }
  // amp + distortion
  const y = 684;
  cardT(pg, 86, y, 620, 196, 'AMP', AMP_C);
  kn(pg, 196, y + 106, 70, 'GAIN', 'amp_gain', -30, 12, { c: AMP_C, fmt: (v) => `${v.toFixed(1)} dB`, def: 0 });
  kn(pg, 330, y + 106, 70, 'PAN', 'amp_pan', -1, 1, { c: AMP_C, bipolar: true, fmt: bpct });
  kn(pg, 464, y + 106, 70, 'VELOCITY', 'amp_velocity', 0, 1, { c: AMP_C });
  kn(pg, 598, y + 106, 70, 'MASTER', 'master', -50, 12, { c: '#e6eefb', fmt: (v) => `${v.toFixed(1)} dB`, def: -7 });
  cardT(pg, 734, y, 620, 196, 'DISTORTION', RB[0]);
  togId(pg, 750, y + 90, 76, 'ON', 'dist_on', RB[0]);
  selId(pg, 846, y + 90, 150, [[1, 'CLAMP'], [2, 'FOLD'], [3, 'ZERO'], [4, 'SINE'], [5, 'CUBE']], 'dist_algo', 'SHAPE');
  kn(pg, 1104, y + 106, 70, 'BOOST', 'dist_boost', 0, 1, { c: RB[0] });
  kn(pg, 1240, y + 106, 70, 'MIX', 'dist_drywet', 0, 1, { c: RB[0] });
  refreshHooks.push(() => { if (curPage === 2) for (let f = 0; f < 3; f++) laser(filPageLens[f], filterPts(f), { gain: 0.95, base: filPageLens[f].cv.height * 0.62, bright: get(`fil${f + 1}_type`) === 1 ? 0.35 : 1 }); });
}

// ------------------------------------------------------------------ MOD page (the whole 9-row matrix)
function srcItems() { return [[0, '—'], ...Object.entries(SRC).map(([c, n]) => [+c, n])]; }
function dstItems() {
  const groups = [['OSCILLATORS', (c) => c < 300], ['FILTERS', (c) => c >= 300 && c < 600], ['ENVELOPES & LFOS', (c) => c >= 600 && c < 700], ['FX', (c) => c >= 700 && c < 900], ['AMP, ARP & GLOBAL', (c) => c >= 900]];
  const all = Object.entries(DST).map(([c, n]) => [+c, n]).sort((a, b) => a[0] - b[0]);
  const out = [[0, '—']];
  for (const [h, f] of groups) { out.push([null, h]); out.push(...all.filter((q) => f(q[0]))); }
  return out;
}
function buildModPage(pg) {
  const x = 86, y = 136;
  card(pg, x, y, 1268, 744);
  el('text', { x: x + 20, y: y + 28, class: 'ttl' }, pg).textContent = 'MODULATION';
  const cols = [[x + 56, 180, 'SOURCE'], [x + 252, 190, 'DESTINATION'], [x + 458, 150, 'AMOUNT'], [x + 624, 190, 'DESTINATION 2'], [x + 830, 150, 'AMOUNT'], [x + 996, 120, 'SCALED BY'], [x + 1128, 120, 'AMOUNT']];
  cols.forEach(([cx, w, t]) => el('text', { x: cx + w / 2, y: y + 56, class: 'lbs' }, pg).textContent = t);
  for (let r = 0; r < 9; r++) {
    const ry = y + 70 + r * 72, col = RB[r % RB.length], on = () => get(`source_row_${r}`) !== 0;
    const led = el('circle', { cx: x + 32, cy: ry + 16, r: 5 }, pg);
    addUpd(() => { led.setAttribute('fill', on() ? col : '#1a1f29'); led.setAttribute('filter', on() ? 'url(#glowS)' : ''); });
    el('line', { x1: x + 46, x2: x + 1250, y1: ry + 52, y2: ry + 52, stroke: '#fff', 'stroke-opacity': .04 }, pg);
    selId(pg, cols[0][0], ry, 180, srcItems, `source_row_${r}`, null, 3);
    selId(pg, cols[1][0], ry, 190, dstItems, `dest_1_row_${r}`, null, 4);
    hsl(pg, cols[2][0], ry + 16, 150, `amount_0_row_${r}`, -1, 1, col, 'Amount');
    selId(pg, cols[3][0], ry, 190, dstItems, `dest_2_row_${r}`, null, 4);
    hsl(pg, cols[4][0], ry + 16, 150, `amount_1_row_${r}`, -1, 1, col, 'Amount 2');
    selId(pg, cols[5][0], ry, 120, srcItems, `scale_row_${r}`, null, 3);
    hsl(pg, cols[6][0], ry + 16, 120, `amount_2_row_${r}`, -1, 1, col, 'Scale amount');
  }
}

// ------------------------------------------------------------------ ENV / LFO / VOICE page
const envPageLens = [], lfoPageLens = [];
function buildEnvPage(pg) {
  const tm = logm(0.001, 10);
  ['AMP ENV', 'FILTER ENV', 'MOD ENV', 'GLOBAL ENV'].forEach((name, i) => {
    const x = 86 + i * 322, y = 136, w = 302, n = i + 1, c = [AMP_C, FIL_C[0], RB[6], RB[7]][i];
    cardT(pg, x, y, w, 264, name, c);
    togId(pg, x + w - 82, y + 12, 66, 'LOOP', `env${n}_loop`, c);
    envPageLens[i] = lens(pg, x + 14, y + 56, w - 28, 90);
    ['attack', 'decay', 'sustain', 'release'].forEach((s, j) => kn(pg, x + 42 + j * 72, y + 196, 44, s[0].toUpperCase(), `env${n}_${s}`, s === 'sustain' ? 0 : 0.001, s === 'sustain' ? 1 : 10, { c, map: s === 'sustain' ? undefined : tm, fmt: s === 'sustain' ? pct : secf, after: () => refresh() }));
  });
  ['LFO 1', 'LFO 2', 'LFO 3', 'GLOBAL LFO'].forEach((name, i) => {
    const x = 86 + i * 322, y = 416, w = 302, n = i + 1;
    cardT(pg, x, y, w, 250, name, LFO_C);
    togId(pg, x + w - 82, y + 12, 66, 'SYNC', `lfo${n}_sync`, LFO_C);
    const L = lens(pg, x + 14, y + 56, w - 28, 80);
    lfoPageLens[i] = L;
    [[-1, x + 14], [1, x + w - 50]].forEach(([d, bx]) => {
      const g = el('g', {}, pg);
      el('rect', { x: bx, y: y + 56, width: 36, height: 80, fill: 'transparent' }, g);
      el('path', { d: d < 0 ? 'M8 0 L0 8 L8 16' : 'M0 0 L8 8 L0 16', transform: `translate(${bx + 14} ${y + 88})`, fill: 'none', stroke: '#c7d0de', 'stroke-width': 2, 'stroke-linecap': 'round' }, g);
      clickable(g, d < 0 ? 'Previous LFO wave' : 'Next LFO wave', () => set(`lfo${n}_wave`, (Math.round(get(`lfo${n}_wave`)) + d + 23) % 23));
    });
    rateOrSync(pg, x + 76, y + 200, 58, 'RATE', `lfo${n}_freq`, `lfo${n}_sync`, `lfo${n}_synctime_numerator`, `lfo${n}_synctime_denominator`, 0.05, 100, logm(0.05, 100), hzf, LFO_C);
    togId(pg, x + 172, y + 184, 100, 'RETRIGGER', `lfo${n}_reset`, LFO_C);
  });
  // voices + XY pad
  const y = 682;
  cardT(pg, 86, y, 944, 198, 'VOICES', VFD_C);
  selId(pg, 112, y + 92, 110, [1, 2, 3, 4, 6, 12].map((v) => [v, v === 1 ? 'OFF' : `${v} VOICES`]), 'unison_voices', 'UNISON');
  kn(pg, 320, y + 108, 66, 'DETUNE', 'unison_detune', 0, 0.6, { c: VFD_C });
  kn(pg, 454, y + 108, 66, 'WIDTH', 'unison_width', 0, 1, { c: VFD_C });
  kn(pg, 588, y + 108, 66, 'GLIDE', 'glide', 0, 1, { c: '#22d3ee' });
  kn(pg, 722, y + 108, 66, 'BEND', 'pitchbend_amount', 0, 24, { c: VFD_C, step: 1, def: 12, fmt: (v) => `±${v} st` });
  kn(pg, 856, y + 108, 66, 'VELOCITY', 'amp_velocity', 0, 1, { c: AMP_C });
  cardT(pg, 1050, y, 304, 198, 'XY', VFD_C);
  const px = 1132, py = y + 16, ps = 166;
  const pad = el('g', { class: 'fader', tabindex: 0, role: 'slider', 'aria-label': 'XY pad' }, pg);
  el('rect', { x: px, y: py, width: ps, height: ps, rx: 10, fill: 'url(#glass)', stroke: '#2a3242' }, pad);
  for (let i = 1; i < 4; i++) { el('line', { x1: px + ps * i / 4, x2: px + ps * i / 4, y1: py + 4, y2: py + ps - 4, stroke: '#16233a' }, pad); el('line', { y1: py + ps * i / 4, y2: py + ps * i / 4, x1: px + 4, x2: px + ps - 4, stroke: '#16233a' }, pad); }
  const hx = el('line', { stroke: VFD_C, opacity: .35 }, pad), hy = el('line', { stroke: VFD_C, opacity: .35 }, pad);
  const dot = el('circle', { r: 9, fill: VFD_C, filter: 'url(#glow)' }, pad);
  const upd = () => { const X = px + get('xy_x') * ps, Y = py + (1 - get('xy_y')) * ps; dot.setAttribute('cx', X); dot.setAttribute('cy', Y); hx.setAttribute('x1', px); hx.setAttribute('x2', px + ps); hx.setAttribute('y1', Y); hx.setAttribute('y2', Y); hy.setAttribute('y1', py); hy.setAttribute('y2', py + ps); hy.setAttribute('x1', X); hy.setAttribute('x2', X); };
  const at = (e) => { const r = pad.getBoundingClientRect(); set('xy_x', clamp((e.clientX - r.left) / r.width, 0, 1)); set('xy_y', clamp(1 - (e.clientY - r.top) / r.height, 0, 1)); upd(); };
  draggable(pad, { onDown: at, onDelta: (dx, dy, e) => at(e) });
  addUpd(upd);
  el('text', { x: px - 26, y: py + ps / 2 + 4, class: 'lbs' }, pg).textContent = 'Y';
  el('text', { x: px + ps / 2, y: py + ps + 14, class: 'lbs' }, pg).textContent = 'X';
  const envShape = (n) => {
    const a = get(`env${n}_attack`), d = get(`env${n}_decay`), s = get(`env${n}_sustain`), r = get(`env${n}_release`);
    const tw = (t) => 0.06 + 0.94 * Math.log10(1 + t * 100) / Math.log10(1001);
    const ta = tw(a), td = tw(d), tr = tw(r), hold = 0.5, tot = ta + td + hold + tr, pts = [];
    for (let i = 0; i <= 120; i++) {
      const t = i / 120 * tot; let v;
      if (t < ta) v = Math.pow(t / ta, 0.7); else if (t < ta + td) v = s + (1 - s) * Math.exp(-4 * (t - ta) / td); else if (t < ta + td + hold) v = s + (1 - s) * Math.exp(-4); else v = (s + (1 - s) * Math.exp(-4)) * Math.exp(-5 * (t - ta - td - hold) / tr);
      pts.push([i / 120, v * 2 - 1]);
    }
    return pts;
  };
  refreshHooks.push(() => { if (curPage === 4) for (let i = 0; i < 4; i++) laser(envPageLens[i], envShape(i + 1), { gain: 0.9 }); });
  animHooks.push((now) => {
    if (curPage !== 4) return;
    for (let i = 0; i < 4; i++) {
      const sel = Math.round(get(`lfo${i + 1}_wave`)), rate = get(`lfo${i + 1}_freq`), t = lfoTable(sel), lp = [], sh = (now / 1000) * Math.min(rate, 4) * 0.5;
      if (sel === 7) for (let j = 0; j <= 120; j++) { const q = Math.floor(j / 120 * 6 + sh * 6); const r = Math.sin(q * 91.7) * 43758.5; lp.push([j / 120, (r - Math.floor(r)) * 1.8 - 0.9]); }
      else for (let j = 0; j <= 160; j++) lp.push([j / 160, rd(t, j / 160 * 2 + sh) * 0.9]);
      laser(lfoPageLens[i], lp, { gain: 0.95, colors: [LFO_C, '#22d3ee', '#a78bfa', LFO_C] });
    }
  });
}

// ------------------------------------------------------------------ ARP page
const arpLeds = [];
function buildArpPage(pg) {
  const x = 86, y = 136, c = VFD_C;
  cardT(pg, x, y, 1268, 170, 'ARPEGGIATOR', c);
  togId(pg, x + 24, y + 84, 80, 'ON', 'arp_on', c);
  togId(pg, x + 114, y + 84, 96, 'ONE SHOT', 'arp_one_shot', c);
  selId(pg, x + 236, y + 84, 170, [[10, 'UP'], [20, 'DOWN'], [30, 'UP + DOWN'], [40, 'DOWN + UP'], [50, 'RANDOM'], [60, 'CRAWL UP'], [70, 'CRAWL DOWN']], 'arp_direction', 'DIRECTION');
  selId(pg, x + 426, y + 84, 110, [1, 2, 3, 4].map((v) => [v, `${v} OCT`]), 'arp_octaves', 'OCTAVES');
  el('text', { x: x + 620, y: y + 76, class: 'lbs' }, pg).textContent = 'RATE';
  selId(pg, x + 566, y + 84, 54, Array.from({ length: 16 }, (_, i) => [i, String(i + 1)]), 'arp_synctime_numerator', null, 4);
  selId(pg, x + 626, y + 84, 60, DEN.map((d, i) => [i, `/${d}`]), 'arp_synctime_denominator', null, 3);
  kn(pg, x + 790, y + 98, 62, 'STEPS', 'arp_steps', 1, 16, { c, step: 1, def: 16, fmt: (v) => String(v), after: () => refresh() });
  kn(pg, x + 930, y + 98, 62, 'GATE', 'arp_gate', 0, 200, { c, step: 1, def: 50, fmt: (v) => `${v}%` });
  kn(pg, x + 1070, y + 98, 62, 'MOD → PITCH', 'arp_mod_transpose', 0, 1, { c });
  el('text', { x: x + 1190, y: y + 106, class: 'lbs' }, pg).textContent = 'BPM 120';
  const sy = 326;
  card(pg, x, sy, 1268, 554);
  ['ON', 'TRANSPOSE', 'MOD 1', 'MOD 2'].forEach((t, i) => el('text', { x: x + 14, y: sy + [70, 170, 300, 430][i], class: 'lbs', 'text-anchor': 'start', transform: `rotate(-90 ${x + 26} ${sy + [70, 170, 300, 430][i]})` }, pg).textContent = t);
  for (let s = 0; s < 16; s++) {
    const cx = x + 80 + s * 74, col = RB[s % RB.length];
    const g = grp(pg, () => true);
    const led = el('circle', { cx, cy: sy + 26, r: 5 }, g);
    el('text', { x: cx, y: sy + 48, class: 'lbs' }, g).textContent = String(s + 1);
    arpLeds.push(led);
    togId(g, cx - 28, sy + 66, 56, '', `step_${s}_on`, col);
    kn(g, cx, sy + 170, 52, '', `step_${s}_transpose`, -24, 24, { c: col, step: 1, bipolar: true, aria: `Step ${s + 1} transpose`, fmt: (v) => `${v > 0 ? '+' : ''}${v} st` });
    kn(g, cx, sy + 300, 52, '', `step_${s}_mod_1`, -1, 1, { c: col, bipolar: true, aria: `Step ${s + 1} mod 1`, fmt: bpct });
    kn(g, cx, sy + 430, 52, '', `step_${s}_mod_2`, -1, 1, { c: col, bipolar: true, aria: `Step ${s + 1} mod 2`, fmt: bpct });
    addUpd(() => g.setAttribute('opacity', s < Math.round(get('arp_steps')) ? 1 : 0.3));
  }
  animHooks.push(() => {
    if (curPage !== 5) return;
    arpLeds.forEach((l, i) => { const on = get('arp_on') > 0.5 && arpStep === i; l.setAttribute('fill', on ? VFD_C : '#1a1f29'); l.setAttribute('filter', on ? 'url(#glowS)' : ''); });
  });
}

// ------------------------------------------------------------------ FX page
function buildFxPage(pg) {
  const W5 = 240, y = 136;
  const col = (i, name, onId, color) => { const x = 86 + i * 257; cardT(pg, x, y, W5, 640, name, color); togId(pg, x + W5 - 72, y + 12, 58, 'ON', onId, color); return x; };
  const L = (x) => x + 66, R = (x) => x + 174;
  const rows = [y + 136, y + 276, y + 416, y + 556];
  let x = col(0, 'DELAY', 'delay_on', RB[5]), c = RB[5];
  rateOrSync(pg, L(x), rows[0], 64, 'TIME', 'delay_time', 'delay_sync', 'delay_synctime_numerator', 'delay_synctime_denominator', 0.01, 3, logm(0.01, 3), secf, c);
  kn(pg, R(x), rows[0], 64, 'FEEDBACK', 'delay_feedback', 0, 1, { c });
  kn(pg, L(x), rows[1], 64, 'LOW CUT', 'delay_hp', 80, 18000, { c, map: logm(80, 18000), fmt: hzf });
  kn(pg, R(x), rows[1], 64, 'DUCKING', 'delay_ducking', 0, 1, { c });
  kn(pg, L(x), rows[2], 64, 'DRY', 'delay_dry', 0, 1, { c });
  kn(pg, R(x), rows[2], 64, 'WET', 'delay_wet', 0, 1, { c });
  togId(pg, x + 20, rows[3] - 20, 90, 'SYNC', 'delay_sync', c);
  togId(pg, x + 130, rows[3] - 20, 90, 'PING PONG', 'delay_pingpong', c);
  x = col(1, 'PHASER', 'phaser_on', RB[2]); c = RB[2];
  rateOrSync(pg, L(x), rows[0], 64, 'RATE', 'phaser_rate', 'phaser_sync', 'phaser_synctime_numerator', 'phaser_synctime_denominator', 0.05, 20, logm(0.05, 20), hzf, c);
  kn(pg, R(x), rows[0], 64, 'AMOUNT', 'phaser_mod', 0, 1, { c });
  kn(pg, L(x), rows[1], 64, 'FREQ', 'phaser_freq', 40, 8000, { c, map: logm(40, 8000), fmt: hzf });
  kn(pg, R(x), rows[1], 64, 'FEEDBACK', 'phaser_feedback', 0, 1, { c });
  kn(pg, L(x), rows[2], 64, 'MIX', 'phaser_drywet', 0, 1, { c });
  togId(pg, x + 20, rows[3] - 20, 90, 'SYNC', 'phaser_sync', c);
  togId(pg, x + 130, rows[3] - 20, 90, 'RETRIG', 'phaser_reset', c);
  x = col(2, 'FLANGER', 'flanger_on', RB[1]); c = RB[1];
  rateOrSync(pg, L(x), rows[0], 64, 'RATE', 'flanger_rate', 'flanger_sync', 'flanger_synctime_numerator', 'flanger_synctime_denominator', 0.05, 20, logm(0.05, 20), hzf, c);
  kn(pg, R(x), rows[0], 64, 'AMOUNT', 'flanger_amount', 0, 1, { c });
  kn(pg, L(x), rows[1], 64, 'FEEDBACK', 'flanger_feedback', -1, 1, { c, bipolar: true, fmt: bpct });
  kn(pg, R(x), rows[1], 64, 'MIX', 'flanger_drywet', 0, 1, { c });
  togId(pg, x + 20, rows[3] - 20, 90, 'SYNC', 'flanger_sync', c);
  togId(pg, x + 130, rows[3] - 20, 90, 'RETRIG', 'flanger_reset', c);
  x = col(3, 'CHORUS', 'chorus_on', RB[3]); c = RB[3];
  rateOrSync(pg, L(x), rows[0], 64, 'RATE', 'chorus_rate', 'chorus_sync', 'chorus_synctime_numerator', 'chorus_synctime_denominator', 0.05, 20, logm(0.05, 20), hzf, c);
  kn(pg, R(x), rows[0], 64, 'AMOUNT', 'chorus_amount', 0, 1, { c });
  kn(pg, L(x), rows[1], 64, 'FEEDBACK', 'chorus_feedback', -1, 1, { c, bipolar: true, fmt: bpct });
  kn(pg, R(x), rows[1], 64, 'MIX', 'chorus_drywet', 0, 1, { c });
  togId(pg, x + 20, rows[3] - 20, 90, 'SYNC', 'chorus_sync', c);
  togId(pg, x + 130, rows[3] - 20, 90, 'RETRIG', 'chorus_reset', c);
  x = col(4, 'PLATE', 'reverb_on', RB[7]); c = RB[7];
  kn(pg, L(x), rows[0], 64, 'PRE-DELAY', 'rev_delay', 20, 80, { c, fmt: (v) => `${Math.round(v)} ms` });
  kn(pg, R(x), rows[0], 64, 'DECAY', 'rev_mid_hall', 1, 8, { c, fmt: (v) => `${v.toFixed(1)} s` });
  kn(pg, L(x), rows[1], 64, 'DAMP', 'rev_hf_damp', 1500, 24000, { c, map: logm(1500, 24000), fmt: hzf });
  kn(pg, R(x), rows[1], 64, 'MIX', 'rev_drywet', 0, 1, { c });
  kn(pg, L(x), rows[2], 64, 'EQ GAIN', 'rev_eqgain', -12, 12, { c, bipolar: true, fmt: (v) => `${v.toFixed(1)} dB` });
  kn(pg, R(x), rows[2], 64, 'EQ FREQ', 'rev_eqfreq', 100, 10000, { c, map: logm(100, 10000), fmt: hzf });
  // signal chain order
  card(pg, 86, 796, 1268, 84);
  el('text', { x: 106, y: 843, class: 'ttl' }, pg).textContent = 'ORDER';
  const chain = el('g', {}, pg);
  const FXO = [['delay', 'DELAY', RB[5]], ['phaser', 'PHASER', RB[2]], ['flanger', 'FLANGER', RB[1]], ['chorus', 'CHORUS', RB[3]]];
  refreshHooks.push(() => {
    if (curPage !== 6) return;
    chain.innerHTML = '';
    const order = FXO.slice().sort((a, b) => get(`${a[0]}_position`) - get(`${b[0]}_position`));
    order.forEach(([id, name, cc], i) => {
      const bx = 220 + i * 230, g = el('g', {}, chain);
      el('rect', { x: bx, y: 818, width: 190, height: 40, rx: 20, fill: '#0b0f16', stroke: get(`${id}_on`) > 0.5 ? cc : '#2a3242' }, g);
      el('text', { x: bx + 95, y: 843, class: 'seg' }, g).textContent = name;
      if (i > 0) {
        const a = el('g', {}, g);
        el('rect', { x: bx, y: 818, width: 40, height: 40, fill: 'transparent' }, a);
        el('path', { d: `M${bx + 24} 830 l-8 8 l8 8`, fill: 'none', stroke: '#c7d0de', 'stroke-width': 2 }, a);
        clickable(a, `Move ${name} earlier`, () => { const prev = order[i - 1][0], pv = get(`${prev}_position`); set(`${prev}_position`, get(`${id}_position`)); set(`${id}_position`, pv); });
      }
      if (i < order.length) el('path', { d: `M${bx + 200} 838 h20`, stroke: '#3a4252', 'stroke-width': 2 }, chain);
    });
    el('text', { x: 220 + 4 * 230 + 50, y: 843, class: 'seg', fill: RB[7] }, chain).textContent = 'PLATE';
  });
}
