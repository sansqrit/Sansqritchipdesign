// Drawing surface: pan, zoom, hit testing and painting of the real mask geometry. Units are micrometres, y up.
import { S, comp, param, entry, process } from '/state.js';

export const ROLE = { feedline: '--primary', readout: '--teal', drive: '--series2', flux: '--purple', coupler: '--pink', optical: '--danger', transport: '--lemon', other: '--gray' };
const NOMINAL = { xmon: [190, 190], pocket: [290, 180], resonator: [290, 260], launchpad: [170, 190], bump: [60, 60], concentric: [270, 270], capacitor: [90, 45], shape: [100, 100], jj_test: [160, 420], mark: [70, 70], coupler: [190, 190], fluxonium: [190, 160], cat_qubit: [190, 190], spin_array: [80, 60], donor: [60, 60], tetron: [60, 40], ion_trap: [400, 200], atom_array: [120, 120], color_center: [60, 60], photon_source: [40, 40], pair_source: [90, 80], mzi: [200, 40], snspd: [70, 50], grating: [40, 20], transducer: [80, 60], control_cpu: [750, 750], pulse_driver: [600, 600], digitizer: [600, 600] };
export const LAYERS = [['etch', 'Base metal'], ['wires', 'Wire colours'], ['junctions', 'Junctions'], ['devices', 'Device layers'], ['bridges', 'Airbridges'], ['bumps', 'Bumps'], ['marks', 'Marks'], ['labels', 'Names'], ['pins', 'Pins']];

export class View {
  constructor(canvas) {
    this.c = canvas; this.g = canvas.getContext('2d');
    this.k = 0.1; this.x = 0; this.y = 0;
    this.show = Object.fromEntries(LAYERS.map(l => [l[0], true]));
    this.move = null; this.link = null; this.box = null; this.hover = null; this.ghost = null;
    this.paths = null;
    this.ro = new ResizeObserver(() => this.resize()); this.ro.observe(canvas.parentElement);
  }
  destroy() { this.ro.disconnect(); }
  resize() {
    const r = this.c.parentElement.getBoundingClientRect();
    this.w = r.width; this.h = r.height; const d = devicePixelRatio || 1;
    this.c.width = Math.round(r.width * d); this.c.height = Math.round(r.height * d);
    if (!this.fitted && S.design && r.width > 10) this.fit();
    this.draw();
  }
  toWorld(px, py) { return [(px - this.x) / this.k, (this.y - py) / this.k]; }
  toScreen(p) { return [this.x + p[0] * this.k, this.y - p[1] * this.k]; }
  fit(box) {
    const b = box || [0, 0, S.design.die.width, S.design.die.height], pad = box ? 0.35 : 0.04;
    const [w, h] = [b[2] - b[0], b[3] - b[1]];
    this.k = Math.min(this.w / (w * (1 + 2 * pad)), this.h / (h * (1 + 2 * pad)), 20);
    this.x = this.w / 2 - (b[0] + w / 2) * this.k; this.y = this.h / 2 + (b[1] + h / 2) * this.k;
    this.fitted = true; this.draw();
  }
  centre(p, k) { this.k = Math.max(this.k, k || 0.6); this.x = this.w / 2 - p[0] * this.k; this.y = this.h / 2 + p[1] * this.k; this.fitted = true; this.draw(); }
  zoom(f, px = this.w / 2, py = this.h / 2) {
    const k = Math.min(200, Math.max(0.002, this.k * f)), r = k / this.k;
    this.x = px - (px - this.x) * r; this.y = py - (py - this.y) * r; this.k = k; this.draw();
  }

  /** Outline of a component; falls back to a nominal size until the first build. */
  bounds(c) {
    if (c.kind === 'feedline') { const h = param(c, 'length') / 2, v = c.rot % 180 === 90; return v ? [c.x - 11, c.y - h, c.x + 11, c.y + h] : [c.x - h, c.y - 11, c.x + h, c.y + 11]; }
    const b = S.geo?.boxes[c.id], o = this.origin?.get(c.id);
    if (b && o && o.rot === c.rot) { const [dx, dy] = [c.x - o.x, c.y - o.y]; return [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy]; }
    let [w, h] = NOMINAL[c.kind]; if (c.rot % 180) [w, h] = [h, w];
    return [c.x - w, c.y - h, c.x + w, c.y + h];
  }
  geometryChanged() {
    this.paths = null; this.origin = null;
    if (!S.geo) return;
    // where each component stood when this geometry was built
    this.origin = new Map(S.design.components.map(c => [c.id, { x: c.x, y: c.y, rot: c.rot }]));
    const ring = (p, r) => { p.moveTo(r[0], r[1]); for (let i = 2; i < r.length; i += 2) p.lineTo(r[i], r[i + 1]); p.closePath(); };
    const all = (list) => { const p = new Path2D(); (list || []).forEach(r => ring(p, r)); return p; };
    const etch = new Path2D(); S.geo.etch.forEach(s => s.forEach(r => ring(etch, r)));
    const e = S.geo.extra;
    this.optional = process().layers.filter(l => e[l.purpose]?.length && !BASIC.has(l.purpose)).map(l => ({ p: all(e[l.purpose]), color: l.color, line: l.purpose === 'chiplet' || l.purpose === 'cap_outline' }));
    this.paths = { etch, bottom: all(e.jj_bottom), top: all(e.jj_top), pad: all(e.bridge_pad), span: all(e.bridge_span), bump: all(e.bump_pad), mark: all(e.mark) };
  }
  /** Pin positions follow a component while it is dragged. */
  pins() {
    if (!S.geo) return [];
    return S.geo.pins.map(p => {
      const c = comp(p.c), o = this.origin?.get(p.c);
      return c && o && o.rot === c.rot ? { ...p, at: [p.at[0] + c.x - o.x, p.at[1] + c.y - o.y] } : null;
    }).filter(Boolean);
  }
  pinsVisible() { return this.show.pins && this.k > 0.09; }
  hitPin(px, py) {
    if (!this.pinsVisible()) return null;
    let best = null, d = 10;
    for (const p of this.pins()) { const [x, y] = this.toScreen(p.at), r = Math.hypot(x - px, y - py); if (r < d) { d = r; best = p; } }
    return best;
  }
  hit(px, py) {
    const [x, y] = this.toWorld(px, py), m = 4 / this.k;
    let best = null, area = Infinity;
    for (const c of S.design.components) {
      const b = this.bounds(c), a = (b[2] - b[0]) * (b[3] - b[1]);
      if (x > b[0] - m && x < b[2] + m && y > b[1] - m && y < b[3] + m && a < area) { area = a; best = c.id; }
    }
    if (best) return best;
    for (const w of S.geo?.wires || []) {
      if (!S.design.wires.some(v => v.id === w.id)) continue;
      for (let i = 1; i < w.points.length; i++) {
        const [a, b] = [w.points[i - 1], w.points[i]], l2 = (b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2 || 1;
        const t = Math.max(0, Math.min(1, ((x - a[0]) * (b[0] - a[0]) + (y - a[1]) * (b[1] - a[1])) / l2));
        if (Math.hypot(a[0] + t * (b[0] - a[0]) - x, a[1] + t * (b[1] - a[1]) - y) < Math.max(12, 6 / this.k)) return w.id;
      }
    }
    return null;
  }
  draw() { if (!this.pending) { this.pending = true; requestAnimationFrame(() => { this.pending = false; if (this.c.isConnected && S.design) this.paint(); }); } }

  paint() {
    const { g, k } = this, d = devicePixelRatio || 1, st = getComputedStyle(document.documentElement);
    const col = (n) => st.getPropertyValue(n).trim();
    const dark = document.documentElement.dataset.theme === 'dark';
    const metal = dark ? '#33506F' : '#CFDBE6', bare = dark ? '#0A1628' : '#F8FBFD';
    const screen = () => g.setTransform(d, 0, 0, d, 0, 0);
    screen(); g.fillStyle = col('--bg2'); g.fillRect(0, 0, this.w, this.h);
    const [x0, y1] = this.toScreen([0, 0]), [x1, y0] = this.toScreen([S.design.die.width, S.design.die.height]);
    g.fillStyle = metal; g.fillRect(x0, y0, x1 - x0, y1 - y0);
    if (k * 100 > 14) {
      g.strokeStyle = dark ? 'rgba(255,255,255,.05)' : 'rgba(0,40,80,.06)'; g.lineWidth = 1; g.beginPath();
      const [a, b] = [this.toWorld(0, this.h), this.toWorld(this.w, 0)];
      for (let x = Math.ceil(Math.max(0, a[0]) / 100) * 100; x <= Math.min(b[0], S.design.die.width); x += 100) { const s = this.toScreen([x, 0])[0]; g.moveTo(s, y0); g.lineTo(s, y1); }
      for (let y = Math.ceil(Math.max(0, a[1]) / 100) * 100; y <= Math.min(b[1], S.design.die.height); y += 100) { const s = this.toScreen([0, y])[1]; g.moveTo(x0, s); g.lineTo(x1, s); }
      g.stroke();
    }
    const moving = this.move && this.move.moved;
    if (this.paths) {
      const world = () => g.setTransform(d * k / 1000, 0, 0, -d * k / 1000, d * this.x, d * this.y);
      const fill = (p, c, a = 1) => { g.globalAlpha = a; g.fillStyle = c; g.fill(p, 'evenodd'); g.globalAlpha = 1; };
      const plain = (p, c, a = 1) => { g.globalAlpha = a; g.fillStyle = c; g.fill(p); g.globalAlpha = 1; };
      world();
      const dim = moving ? 0.45 : 1;
      if (this.show.etch) fill(this.paths.etch, bare, dim);
      if (this.show.devices) for (const o of this.optional) {
        plain(o.p, o.color, (o.line ? 0.16 : 0.7) * dim);
        if (o.line) { g.strokeStyle = o.color; g.lineWidth = 1500 / k; g.stroke(o.p); }
      }
      if (this.show.wires) {
        g.lineJoin = 'round'; g.lineCap = 'butt';
        const metal = Math.max(S.design.options.cpw_width, 1.6 / k) * 1000, thin = Math.max(1, 1.6 / k) * 1000, r = S.design.options.bend_radius * 1000;
        for (const w of S.geo.wires) {
          const cw = w.role === 'optical' ? thin : metal;
          g.strokeStyle = col(ROLE[w.role] || '--gray'); g.globalAlpha = 0.85 * dim; g.lineWidth = S.sel.has(w.id) ? cw * 1.7 : cw; g.beginPath();
          w.points.forEach((p, i) => { const q = [p[0] * 1000, p[1] * 1000], n = w.points[i + 1]; if (!i) g.moveTo(...q); else if (n) { const l = Math.min(Math.hypot(p[0] - w.points[i - 1][0], p[1] - w.points[i - 1][1]), Math.hypot(p[0] - n[0], p[1] - n[1])) * 500; g.arcTo(q[0], q[1], n[0] * 1000, n[1] * 1000, Math.min(r, l)); } else g.lineTo(...q); });
          if (!w.routed) g.setLineDash([20000, 20000]); g.stroke(); g.setLineDash([]); g.globalAlpha = 1;
        }
      }
      if (this.show.bumps) plain(this.paths.bump, col('--purple'), 0.7 * dim);
      if (this.show.marks) plain(this.paths.mark, col('--lemon'), dim);
      if (this.show.bridges && k > 0.05) { plain(this.paths.pad, col('--teal'), 0.8 * dim); plain(this.paths.span, col('--teal'), 0.45 * dim); }
      if (this.show.junctions && k > 0.3) { plain(this.paths.bottom, col('--danger'), 0.75 * dim); plain(this.paths.top, col('--purple'), 0.75 * dim); }
    }
    screen();
    const rect = (b) => { const [a, c] = [this.toScreen([b[0], b[3]]), this.toScreen([b[2], b[1]])]; return [a[0], a[1], c[0] - a[0], c[1] - a[1]]; };
    const bad = new Set((S.report?.issues || S.geo?.issues || []).filter(i => i.severity === 'error').flatMap(i => i.objects));
    for (const c of S.design.components) {
      const r = rect(this.bounds(c)), sel = S.sel.has(c.id);
      if (r[0] > this.w || r[1] > this.h || r[0] + r[2] < 0 || r[1] + r[3] < 0) continue;
      const fresh = !this.origin?.get(c.id) || this.origin.get(c.id).rot !== c.rot || (moving && sel);
      if (fresh) { g.fillStyle = col('--primary-tint2'); g.fillRect(...r); }
      if (sel || fresh || bad.has(c.id) || this.hover === c.id) {
        g.strokeStyle = bad.has(c.id) && !sel ? col('--danger') : col('--primary'); g.lineWidth = sel ? 2 : 1; g.setLineDash(fresh && !sel ? [4, 3] : []); g.strokeRect(r[0] - 2, r[1] - 2, r[2] + 4, r[3] + 4); g.setLineDash([]);
      }
      if (this.show.labels && (isWide(c, r) || sel)) {
        g.font = `600 ${sel ? 12 : 11}px ${st.getPropertyValue('--font')}`; g.textAlign = 'center'; g.textBaseline = 'middle';
        const m = centred(c) ? [r[0] + r[2] / 2, r[1] + r[3] / 2] : [r[0] + r[2] / 2, r[1] + r[3] + 8], w = g.measureText(c.id).width + 8;
        g.fillStyle = col('--bg'); g.globalAlpha = 0.86; g.fillRect(m[0] - w / 2, m[1] - 8, w, 16); g.globalAlpha = 1; g.fillStyle = col('--text'); g.fillText(c.id, m[0], m[1] + 0.5);
      }
    }
    if (this.pinsVisible()) {
      for (const p of this.pins()) {
        const [x, y] = this.toScreen(p.at); if (x < -9 || y < -9 || x > this.w + 9 || y > this.h + 9) continue;
        const used = S.design.wires.some(w => (w.a.c === p.c && w.a.p === p.p) || (w.b.c === p.c && w.b.p === p.p));
        const hot = this.hotPin && this.hotPin.c === p.c && this.hotPin.p === p.p;
        g.beginPath(); g.arc(x, y, hot ? 7 : used ? 2.5 : 4, 0, 7); g.fillStyle = hot ? col('--primary') : used ? col('--text2') : col('--bg'); g.fill(); g.lineWidth = 1.5; g.strokeStyle = col('--primary'); if (!used || hot) g.stroke();
      }
    }
    if (this.link) { const [a, b] = [this.toScreen(this.link.from.at), this.link.to]; g.strokeStyle = col('--primary'); g.lineWidth = 2; g.setLineDash([6, 4]); g.beginPath(); g.moveTo(...a); g.lineTo(...b); g.stroke(); g.setLineDash([]); }
    if (this.box) { const [a, b] = this.box; g.fillStyle = col('--primary-tint'); g.strokeStyle = col('--primary'); g.lineWidth = 1; g.fillRect(a[0], a[1], b[0] - a[0], b[1] - a[1]); g.strokeRect(a[0], a[1], b[0] - a[0], b[1] - a[1]); }
    if (this.ghost) { const r = rect(this.bounds(this.ghost)); g.fillStyle = col('--primary-tint2'); g.strokeStyle = col('--primary'); g.lineWidth = 2; g.fillRect(...r); g.strokeRect(...r); }
    for (const i of (S.report?.issues || S.geo?.issues || []).slice(0, 300)) {
      if (!i.at) continue; const [x, y] = this.toScreen(i.at);
      g.beginPath(); g.arc(x, y, 7, 0, 7); g.lineWidth = 2; g.strokeStyle = col(i.severity === 'error' ? '--danger' : '--warning'); g.stroke();
    }
    if (S.focus) { const [x, y] = this.toScreen(S.focus); g.strokeStyle = col('--danger'); g.lineWidth = 2; g.beginPath(); g.arc(x, y, 18, 0, 7); g.moveTo(x - 26, y); g.lineTo(x - 10, y); g.moveTo(x + 10, y); g.lineTo(x + 26, y); g.moveTo(x, y - 26); g.lineTo(x, y - 10); g.moveTo(x, y + 10); g.lineTo(x, y + 26); g.stroke(); }
    // scale bar
    const target = 110 / k, p10 = 10 ** Math.floor(Math.log10(target)), len = [5, 2, 1].map(m => m * p10).find(v => v <= target), px = len * k;
    g.fillStyle = col('--bg'); g.globalAlpha = 0.8; g.fillRect(10, this.h - 36, px + 16, 28); g.globalAlpha = 1; g.fillStyle = col('--text'); g.fillRect(18, this.h - 16, px, 2);
    g.font = `11px ${st.getPropertyValue('--font')}`; g.textAlign = 'left'; g.textBaseline = 'alphabetic'; g.fillText(len >= 1000 ? len / 1000 + ' mm' : len >= 1 ? len + ' µm' : Math.round(len * 1000) + ' nm', 18, this.h - 21);
  }
}
const BASIC = new Set(['jj_bottom', 'jj_top', 'bridge_pad', 'bridge_span', 'bump_pad', 'mark']);
const centred = (c) => ['xmon', 'pocket', 'concentric', 'coupler'].includes(c.kind) || entry(c.kind).modality === 'control';
const isWide = (c, r) => (centred(c) ? r[2] > 26 : r[2] > 60 && r[3] > 10);
