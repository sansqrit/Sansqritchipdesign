// The drag-and-drop editor: palette, canvas interaction, inspector.
import { h, mount, btn, icon, field, toggle, toast, menu, tag, alertBox, promptDialog, spinner, modal, download, select as pick } from '/vendor/ui.js';
import { S, on, api, edit, undo, redo, select, removeSelected, comp, entry, param, isQubit, qubitCount, carries, HYBRID, MODALITY, kelvin, newId, wireAt, connect, eng, pct, useProcess, FLIP } from '/state.js';
import { lineChart } from '/vendor/charts.js';
import { View, LAYERS, ROLE } from '/canvas.js';
import { about } from '/library.js';

const ICONS = { xmon: 'plus', pocket: 'layers', concentric: 'circuit', capacitor: 'grid', shape: 'upload', resonator: 'noise', feedline: 'transpile', launchpad: 'external', bump: 'dot', jj_test: 'flask', mark: 'grid', coupler: 'link', fluxonium: 'circuit', cat_qubit: 'wand', spin_array: 'step', donor: 'dot', tetron: 'compute', ion_trap: 'catalog', atom_array: 'grid', color_center: 'flask', photon_source: 'sun', pair_source: 'refresh', mzi: 'transpile', snspd: 'search', grating: 'external', transducer: 'gateway', control_cpu: 'cpu', pulse_driver: 'play', digitizer: 'gauge' };
const closed = new Set(['spin', 'topological', 'ion', 'atom', 'defect', 'photonic', 'control']);
let grid = 10, clip = [];
const snap = (v) => Math.round(v / grid) * grid;

/** Put a resonator beside the nearest feedline at the spacing its parameters ask for. */
export function snapResonator(d, c) {
  const gap = d.options.cpw_width + 2 * d.options.cpw_gap + param(c, 'coupler_web');
  let best = null;
  for (const f of d.components.filter(x => x.kind === 'feedline')) {
    const v = f.rot % 180 === 90, half = param(f, 'length') / 2 - param(c, 'coupler_length') / 2;
    const [off, along] = v ? [c.x - f.x, c.y - f.y] : [c.y - f.y, c.x - f.x];
    if (Math.abs(along) <= half + 80 && Math.abs(off) < 320 && (!best || Math.abs(off) < Math.abs(best.off))) best = { f, v, off, along: Math.max(-half, Math.min(half, along)) };
  }
  if (!best) return false;
  const s = best.off > 0 ? 1 : -1;
  if (best.v) { c.x = best.f.x + s * gap; c.y = best.f.y + best.along; c.rot = s > 0 ? 90 : 270; }
  else { c.y = best.f.y + s * gap; c.x = best.f.x + best.along; c.rot = s > 0 ? 180 : 0; }
  return true;
}
/** Pick a mask file, then the layer that holds the shape, and place it. */
export function importShape(x, y) {
  const file = h('input', { type: 'file', accept: '.gds,.gds2,.gdsii,.sf' });
  file.onchange = async () => {
    const f = file.files[0]; if (!f) return;
    let cells; try { cells = await api('mask', f); } catch (e) { return toast(e.message, 'err', 6000); }
    if (!cells.length) return toast('This file has no shapes', 'err');
    let cell = 0, layer = 0, what = 'etch';
    const out = h('div'), draw = () => mount(out, field('Layer', pick(cells[cell].layers.map((l, i) => [i, `${l.layer}/${l.datatype}: ${l.polygons} polygons, ${l.width_um.toFixed(1)} × ${l.height_um.toFixed(1)} µm`]), layer, v => { layer = Number(v); })));
    draw();
    modal({ title: 'Own shape from ' + f.name, body: h('div', { class: 'col gap16' }, h('p', { class: 'small muted' }, 'The base metal of your part comes from one layer. Lines that reach the edge of the drawing become pins, and the program computes the capacitances of every piece of metal.'),
      field('Cell', pick(cells.map((c, i) => [i, c.name]), 0, v => { cell = Number(v); layer = 0; draw(); })), out,
      field('This layer shows', pick([['etch', 'metal that is removed (gaps)'], ['metal', 'metal that stays']], what, v => { what = v; }))),
    actions: [{ label: 'Cancel' }, { label: 'Place on the chip', kind: 'primary', onClick: async (close) => {
      try {
        const l = cells[cell].layers[layer], s = await api(`mask/${cell}/${l.layer}/${l.datatype}/${what}`, f);
        s.source = `${f.name}, ${s.source}`.slice(0, 200);
        let id; edit(d => { id = newId('S'); d.shapes ||= {}; let n = id, k = 2; while (d.shapes[n]) n = `${id}-${k++}`; d.shapes[n] = s; d.components.push({ id, kind: 'shape', shape: n, x: snap(x), y: snap(y), rot: 0, params: {} }); });
        select([id]); close(); toast(s.pins.length ? `Placed with ${s.pins.length} pins` : 'Placed. No line reaches the edge of the drawing, so it has no pins.', 'ok', 5000);
      } catch (e) { toast(e.message, 'err', 6000); }
    } }] });
  };
  file.click();
}
function add(kind, x, y) {
  if (kind === 'shape') return importShape(x, y);
  let id;
  edit(d => {
    id = newId(entry(kind).prefix);
    const c = { id, kind, x: snap(x), y: snap(y), rot: 0, params: {} };
    if (kind === 'resonator') {
      const used = d.components.filter(k => k.kind === 'resonator').map(k => param(k, 'f_ghz'));
      for (let f = 6.7; f < 7.6; f += 0.1) if (!used.some(u => Math.abs(u - f) < 0.05)) { c.params.f_ghz = Number(f.toFixed(3)); break; }
      snapResonator(d, c);
    }
    d.components.push(c);
    // parts beyond superconducting circuits need the process with their extra layers
    if (d.technology !== 'hybrid' && !['superconducting', 'support'].includes(entry(kind).modality)) {
      d.technology = 'hybrid';
      if (useProcess(d, HYBRID)) toast('This part needs more layers, so the chip now uses the hybrid process. Undo goes back.', 'ok', 5000);
    }
  });
  select([id]);
  return id;
}
/** One-click completion of a qubit: readout, drive and flux connections. */
function complete(q, what) {
  edit(d => {
    const t = [Math.cos(q.rot * Math.PI / 180), Math.sin(q.rot * Math.PI / 180)].map(Math.round);
    const at = (x, y) => [q.x + t[0] * x - t[1] * y, q.y + t[1] * x + t[0] * y];
    if (what === 'ro') {
      let f = d.components.filter(c => c.kind === 'feedline' && c.rot % 180 === q.rot % 180).map(c => ({ c, dx: (c.x - q.x) * t[0] + (c.y - q.y) * t[1], dy: -(c.x - q.x) * t[1] + (c.y - q.y) * t[0] }))
        .filter(o => o.dy > 600 && o.dy < 1600 && Math.abs(o.dx - 385) < param(o.c, 'length') / 2 - 200).sort((a, b) => a.dy - b.dy)[0]?.c;
      if (!f) { const [x, y] = at(385, 960); f = { id: newId('F'), kind: 'feedline', x, y, rot: q.rot, params: { length: 1200 } }; d.components.push(f); }
      const dy = -(f.x - q.x) * t[1] + (f.y - q.y) * t[0], [x, y] = at(385, dy - 30);
      const used = d.components.filter(k => k.kind === 'resonator').map(k => param(k, 'f_ghz'));
      let fr = 6.7; while (used.some(u => Math.abs(u - fr) < 0.05) && fr < 7.6) fr += 0.1;
      const r = { id: newId('R'), kind: 'resonator', x, y, rot: q.rot, params: { f_ghz: Number(fr.toFixed(3)) } };
      snapResonator(d, r); d.components.push(r); connect(d, { c: q.id, p: 'ro' }, { c: r.id, p: 'q' });
    } else {
      const pin = S.geo?.pins.find(p => p.c === q.id && p.p === 'drive'), xmon = q.kind === 'xmon';
      // in line with the pin, so that the wire runs straight
      const [x, y] = what === 'flux' ? at(140, -420) : xmon ? at(-117, -420) : q.kind === 'concentric' && pin ? [pin.at[0] - t[0] * 300, pin.at[1] - t[1] * 300] : at(-600, 0);
      const b = { id: newId(what === 'flux' ? 'Z' : 'D'), kind: 'bump', x, y, rot: (q.rot + (xmon ? 90 : 0)) % 360, params: {} };
      d.components.push(b); connect(d, { c: b.id, p: 'c' }, { c: q.id, p: what });
    }
  });
}
function rotate() {
  const ids = [...S.sel].filter(comp); if (!ids.length) return;
  edit(d => {
    const cs = d.components.filter(c => S.sel.has(c.id)), cx = snap(cs.reduce((a, c) => a + c.x, 0) / cs.length), cy = snap(cs.reduce((a, c) => a + c.y, 0) / cs.length);
    cs.forEach(c => { if (cs.length > 1) [c.x, c.y] = [cx - (c.y - cy), cy + (c.x - cx)]; c.rot = (c.rot + 90) % 360; });
    d.wires.forEach(w => { if (S.sel.has(w.a.c) || S.sel.has(w.b.c)) w.path = []; });
  });
}
function copy() { const ids = new Set([...S.sel].filter(comp)); clip = ids.size ? JSON.parse(JSON.stringify([S.design.components.filter(c => ids.has(c.id)), S.design.wires.filter(w => ids.has(w.a.c) && ids.has(w.b.c))])) : clip; if (ids.size) toast(`${ids.size} copied`); }
function paste() {
  if (!clip.length) return;
  const map = {}, taken = new Set([...S.design.components, ...S.design.wires].map(x => x.id));
  edit(d => {
    const [cs, ws] = JSON.parse(JSON.stringify(clip));
    cs.forEach(c => { const id = newId(entry(c.kind).prefix, taken); if (c.shape && !d.shapes?.[c.shape]) return; map[c.id] = id; c.id = id; c.x += 200; c.y -= 200; d.components.push(c); });
    ws.filter(w => map[w.a.c] && map[w.b.c]).forEach(w => { w.id = newId('w', taken); w.a.c = map[w.a.c]; w.b.c = map[w.b.c]; w.path = w.path.map(p => [p[0] + 200, p[1] - 200]); d.wires.push(w); });
  });
  select(Object.values(map));
}

export function designer(root) {
  const canvas = h('canvas', { class: 'cd-canvas', tabindex: 0, 'aria-label': 'Chip layout' });
  const banner = h('div', { class: 'cd-banner' }), stage = h('div', { class: 'cd-stage' }, canvas, banner);
  const view = new View(canvas);
  const status = h('div', { class: 'cd-status' }), xy = h('span', { class: 'mono' });
  const inspector = h('div', { class: 'side-panel r cd-inspector' }), bar = h('div', { class: 'toolbar' });
  const palette = h('div', { class: 'side-panel cd-palette' });
  mount(root, h('div', { class: 'page' }, bar, h('div', { class: 'cd-body' }, palette, h('div', { class: 'cd-mid' }, stage, status), inspector)));

  // ── palette ──
  mount(palette, h('div', { class: 'panel-title' }, 'Components'), h('div', { class: 'small muted', style: 'padding:0 12px 8px' }, 'Drag onto the chip, or press Enter to place in the middle.'),
    Object.keys(MODALITY).map(m => { const of = S.lib.components.filter(e => e.modality === m); if (!of.length) return null;
      const here = S.design.components.some(c => entry(c.kind).modality === m);
      return h('details', { class: 'cd-group', open: here || !closed.has(m), ontoggle: (ev) => { if (ev.target.open) closed.delete(m); else closed.add(m); } }, h('summary', MODALITY[m]),
    h('div', { class: 'cd-items' }, of.map(e => {
      const el = h('button', { class: 'cd-item', type: 'button', 'data-kind': e.kind, 'data-tip': e.summary }, h('span', { class: ['cd-ic', e.kind] }, icon(ICONS[e.kind], 18)), h('span', e.name));
      el.addEventListener('pointerdown', (ev) => {
        if (ev.button) return;
        ev.preventDefault(); el.focus();
        const start = [ev.clientX, ev.clientY]; let dragging = false;
        const at = (m) => { const r = canvas.getBoundingClientRect(); return m.clientX > r.left && m.clientX < r.right && m.clientY > r.top && m.clientY < r.bottom ? view.toWorld(m.clientX - r.left, m.clientY - r.top) : null; };
        const mv = (m) => {
          dragging ||= Math.hypot(m.clientX - start[0], m.clientY - start[1]) > 4; if (!dragging) return;
          document.body.classList.add('cd-dragging');
          const p = at(m); view.ghost = p && { id: '', kind: e.kind, x: snap(p[0]), y: snap(p[1]), rot: 0, params: {} };
          if (view.ghost && e.kind === 'resonator') snapResonator(S.design, view.ghost);
          view.draw();
        };
        const up = (m) => {
          removeEventListener('pointermove', mv); removeEventListener('pointerup', up); document.body.classList.remove('cd-dragging'); view.ghost = null; view.draw();
          const p = at(m); if (dragging && p) { add(e.kind, ...p); canvas.focus(); }
        };
        addEventListener('pointermove', mv); addEventListener('pointerup', up);
      });
      // before the first drawing there is no view yet
      const middle = () => { const p = view.toWorld(view.w / 2, view.h / 2); add(e.kind, ...(p.every(Number.isFinite) ? p : [S.design.die.width / 2, S.design.die.height / 2])); };
      el.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); middle(); } });
      el.addEventListener('dblclick', middle);
      return el;
    }))); }),
    h('div', { class: 'panel-title' }, 'Wires'), h('div', { class: 'cd-legend' }, Object.entries(ROLE).map(([k, v]) => h('span', h('i', { style: `background:var(${v})` }), k))),
    h('div', { class: 'small muted', style: 'padding:4px 12px 12px' }, 'Drag from one pin to another. The route avoids obstacles and crosses other lines on airbridges, or over the facing chip.'));

  // ── canvas ──
  const pos = (e) => { const r = canvas.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
  canvas.addEventListener('wheel', (e) => { e.preventDefault(); view.zoom(Math.exp(-e.deltaY * (e.deltaMode ? 0.04 : 0.0015)), ...pos(e)); }, { passive: false });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  let space = false;
  canvas.addEventListener('pointerdown', (e) => {
    canvas.focus(); canvas.setPointerCapture(e.pointerId); S.focus = null;
    const p = pos(e), start = p;
    if (e.button === 1 || e.button === 2 || space) {
      const o = [view.x, view.y];
      return track(q => { view.x = o[0] + q[0] - start[0]; view.y = o[1] + q[1] - start[1]; view.draw(); }, (q, moved) => { if (!moved && e.button === 2) context(e, p); });
    }
    const pin = view.hitPin(...p);
    if (pin) {
      if (wireAt(pin.c, pin.p)) { select([wireAt(pin.c, pin.p).id]); return; }
      view.link = { from: pin, to: p };
      return track(q => { view.link.to = q; const t = view.hitPin(...q); view.hotPin = t && (t.c !== pin.c) ? t : null; view.draw(); }, () => {
        const t = view.hotPin; view.link = null; view.hotPin = null; view.draw();
        if (!t) return;
        if (carries(comp(t.c), t.p) !== carries(comp(pin.c), pin.p)) return toast(`These pins do not match: one carries ${carries(comp(pin.c), pin.p)}, the other ${carries(comp(t.c), t.p)}`, 'err', 5000);
        if (wireAt(t.c, t.p)) return toast(`${t.c}.${t.p} already has a wire`, 'err');
        let id; edit(d => { connect(d, { c: pin.c, p: pin.p }, { c: t.c, p: t.p }); id = d.wires.at(-1).id; }); select([id]);
      });
    }
    const id = view.hit(...p);
    if (!id) {
      const more = e.shiftKey || e.ctrlKey;
      return track(q => { view.box = [start, q]; view.draw(); }, (q, moved) => {
        view.box = null;
        if (!moved) { if (!more) select([]); view.draw(); return; }
        const [a, b] = [view.toWorld(Math.min(start[0], q[0]), Math.max(start[1], q[1])), view.toWorld(Math.max(start[0], q[0]), Math.min(start[1], q[1]))];
        const inside = S.design.components.filter(c => { const r = view.bounds(c); return r[0] >= a[0] && r[1] >= a[1] && r[2] <= b[0] && r[3] <= b[1]; }).map(c => c.id);
        select(more ? inside.filter(i => !S.sel.has(i)) : inside, more);
      });
    }
    if (e.shiftKey || e.ctrlKey) return select([id], true);
    if (!S.sel.has(id)) select([id]);
    if (!comp(id)) return;
    // a feedline carries its resonators along
    const ids = new Set([...S.sel].filter(comp));
    ids.forEach(i => { if (comp(i).kind === 'feedline') S.geo?.resonators.filter(r => r.feedline === i).forEach(r => ids.add(r.id)); });
    const orig = [...ids].map(i => ({ c: comp(i), x: comp(i).x, y: comp(i).y, rot: comp(i).rot })), w0 = view.toWorld(...p);
    track(q => {
      const w = view.toWorld(...q), [dx, dy] = [snap(w[0] - w0[0]), snap(w[1] - w0[1])];
      view.move = { moved: true }; orig.forEach(o => { o.c.x = o.x + dx; o.c.y = o.y + dy; }); view.draw();
    }, (q, moved) => {
      view.move = null; if (!moved) return;
      const to = orig.map(o => ({ id: o.c.id, x: o.c.x, y: o.c.y })); orig.forEach(o => { o.c.x = o.x; o.c.y = o.y; o.c.rot = o.rot; });
      edit(d => to.forEach(t => {
        const c = d.components.find(k => k.id === t.id); c.x = t.x; c.y = t.y;
        if (c.kind === 'resonator' && !to.some(o => comp(o.id).kind === 'feedline')) snapResonator(d, c);
        d.wires.forEach(v => { if (v.a.c === c.id || v.b.c === c.id) v.path = []; });
      }));
      view.draw();
    });
    function track(move, done) {
      let moved = false;
      const mv = (m) => { const q = pos(m); moved ||= Math.hypot(q[0] - start[0], q[1] - start[1]) > 3; if (moved) move(q, m); };
      const up = (m) => { canvas.removeEventListener('pointermove', mv); canvas.removeEventListener('pointerup', up); canvas.removeEventListener('pointercancel', up); done(pos(m), moved); };
      canvas.addEventListener('pointermove', mv); canvas.addEventListener('pointerup', up); canvas.addEventListener('pointercancel', up);
    }
  });
  canvas.addEventListener('pointermove', (e) => {
    const p = pos(e), w = view.toWorld(...p); xy.textContent = `${w[0].toFixed(1)}, ${w[1].toFixed(1)} µm`;
    if (e.buttons) return;
    const pin = view.hitPin(...p), hov = pin ? null : view.hit(...p);
    canvas.style.cursor = pin ? 'crosshair' : hov ? 'move' : space ? 'grab' : 'default';
    canvas.title = pin ? `${pin.c}.${pin.p}: ${entry(comp(pin.c).kind).pins.find(x => x[0] === pin.p)?.[1] || ''}` : '';
    if ((pin?.c + pin?.p) !== (view.hotPin?.c + view.hotPin?.p) || hov !== view.hover) { view.hotPin = pin; view.hover = hov; view.draw(); }
  });
  function context(e, p) {
    const id = view.hit(...p); if (id && !S.sel.has(id)) select([id]);
    const has = S.sel.size > 0;
    menu({ x: e.clientX, y: e.clientY }, [{ label: 'Rotate', icon: 'refresh', hint: 'R', disabled: !has, onClick: rotate }, { label: 'Copy', icon: 'copy', hint: 'Ctrl+C', disabled: !has, onClick: copy }, { label: 'Paste', hint: 'Ctrl+V', icon: 'file', disabled: !clip.length, onClick: paste },
      '-', { label: 'Zoom to selection', icon: 'zoom', disabled: !has, onClick: zoomSel }, { label: 'Fit chip', icon: 'expand', hint: 'F', onClick: () => view.fit() }, '-', { label: 'Delete', icon: 'trash', hint: 'Del', danger: true, disabled: !has, onClick: removeSelected }]);
  }
  function zoomSel() {
    const b = [...S.sel].map(comp).filter(Boolean).map(c => view.bounds(c)); if (!b.length) return view.fit();
    view.fit([Math.min(...b.map(x => x[0])), Math.min(...b.map(x => x[1])), Math.max(...b.map(x => x[2])), Math.max(...b.map(x => x[3]))]);
  }
  const key = (e) => {
    if (e.target.closest?.('input,select,textarea,.modal-ov')) return;
    const c = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
    const run = (f) => { e.preventDefault(); f(); };
    if (e.type === 'keyup') { if (k === ' ') space = false; return; }
    if (c && k === 'z') return run(e.shiftKey ? redo : undo);
    if (c && k === 'y') return run(redo);
    if (c && k === 'a') return run(() => select(S.design.components.map(x => x.id)));
    if (c && k === 'c') return run(copy);
    if (c && k === 'v') return run(paste);
    if (c || e.altKey) return;
    if (k === 'delete' || k === 'backspace') return run(removeSelected);
    if (k === 'r') return run(rotate);
    if (k === 'f') return run(() => view.fit());
    if (k === '+' || k === '=') return run(() => view.zoom(1.3));
    if (k === '-') return run(() => view.zoom(1 / 1.3));
    if (k === 'escape') return run(() => { S.focus = null; select([]); });
    if (k === ' ' && e.target === canvas) return run(() => { space = true; });
    const a = { arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, 1], arrowdown: [0, -1] }[k];
    if (a && S.sel.size && !e.target.closest('.cd-palette')) run(() => edit(d => d.components.forEach(x => { if (S.sel.has(x.id)) { x.x += a[0] * (e.shiftKey ? 100 : grid); x.y += a[1] * (e.shiftKey ? 100 : grid); d.wires.forEach(v => { if (v.a.c === x.id || v.b.c === x.id) v.path = []; }); } }), 'nudge'));
  };
  addEventListener('keydown', key); addEventListener('keyup', key);

  // ── toolbar ──
  const drawBar = () => mount(bar,
    btn('', { icon: 'undo', kind: 'ghost', title: 'Undo (Ctrl+Z)', onClick: undo, disabled: !S.undo.length }), btn('', { icon: 'redo', kind: 'ghost', title: 'Redo (Ctrl+Y)', onClick: redo, disabled: !S.redo.length }), h('span', { class: 'sep' }),
    btn('', { icon: 'refresh', kind: 'ghost', title: 'Rotate selection (R)', onClick: rotate, disabled: ![...S.sel].some(comp) }), btn('', { icon: 'trash', kind: 'ghost', title: 'Delete selection (Del)', onClick: removeSelected, disabled: !S.sel.size }), h('span', { class: 'sep' }),
    btn('', { icon: 'expand', kind: 'ghost', title: 'Fit chip (F)', onClick: () => view.fit() }), btn('', { icon: 'zoom', kind: 'ghost', title: 'Zoom to selection', onClick: zoomSel }),
    btn('Layers', { icon: 'layers', kind: 'ghost', onClick: (e) => menu(e.currentTarget, LAYERS.map(([id, label]) => ({ node: h('label', { class: 'menu-item' }, h('input', { type: 'checkbox', checked: view.show[id], onchange: (ev) => { view.show[id] = ev.target.checked; view.draw(); } }), label) }))) }),
    btn(`Snap ${grid} µm`, { icon: 'grid', kind: 'ghost', onClick: (e) => menu(e.currentTarget, [1, 5, 10, 50, 100].map(g => ({ label: g + ' µm', icon: g === grid ? 'check' : null, onClick: () => { grid = g; drawBar(); } }))) }), h('span', { class: 'sep' }),
    btn('Assign frequencies', { icon: 'wand', onClick: assign, disabled: !S.design.components.some(isQubit), title: 'Choose qubit frequencies that stay clear of collisions' }),
    h('span', { class: 'grow' }),
    btn('Save revision', { icon: 'save', onClick: saveRevision }), btn('Mask file', { icon: 'download', title: 'Download the GDSII layout for a look in KLayout', onClick: gds }), btn('Fabrication', { icon: 'flask', kind: 'primary', onClick: () => { location.hash = '#/fabrication'; } }));

  async function assign() {
    const v = await promptDialog('Assign qubit frequencies', 'Centre frequency in GHz', '5.0', 'Assign'); if (!v) return;
    try {
      const r = await api('assign', { design: S.design, centre_ghz: Number(v) });
      edit(d => { d.components = r.design.components; });
      toast(r.margin_hz >= 0 ? `Closest collision is ${(r.margin_hz / 1e6).toFixed(0)} MHz away` : 'No collision-free pattern exists for this coupling graph; this is the best one', r.margin_hz >= 0 ? 'ok' : 'err', 5000);
    } catch (e) { toast(e.message, 'err', 6000); }
  }
  async function gds() { try { download(S.design.project_id + '.gds', await api('gds', { design: S.design }, { raw: true })); } catch (e) { toast(e.message, 'err', 6000); } }

  // ── inspector ──
  function number(label, value, set, o = {}) {
    const inp = h('input', { class: 'input sm', type: 'number', value: Number(value.toPrecision(9)), min: o.min, max: o.max, step: 'any', disabled: o.disabled, onchange: () => {
      const v = Number(inp.value), ok = inp.value !== '' && Number.isFinite(v) && (o.min === undefined || v >= o.min) && (o.max === undefined || v <= o.max);
      inp.classList.toggle('bad', !ok); if (!ok) return toast(`${label} must be ${o.min} to ${o.max} ${o.unit || ''}`, 'err'); set(v);
    } });
    inp.setAttribute('aria-label', label);
    return h('label', { class: 'cd-num', 'data-tip': o.help || null }, h('span', label), inp, h('span', { class: 'cd-unit' }, o.unit === 'um' ? 'µm' : o.unit || ''));
  }
  const kv = (rows) => h('dl', { class: 'kv cd-kv' }, rows.filter(Boolean).flatMap(([k, v, t]) => [h('dt', t ? { 'data-tip': t } : null, k), h('dd', v)]));
  function drawInspector() {
    const keep = inspector.scrollTop, ids = [...S.sel];
    if (inspector.contains(document.activeElement) && document.activeElement.tagName === 'INPUT' && document.activeElement.type === 'number') inspector.dataset.focus = document.activeElement.getAttribute('aria-label'); else delete inspector.dataset.focus;
    if (!ids.length) mount(inspector, chipPanel());
    else if (ids.length > 1) mount(inspector, h('div', { class: 'panel-title' }, `${ids.length} objects selected`), h('div', { class: 'cd-sec' }, h('div', { class: 'row' }, btn('Copy', { icon: 'copy', sm: true, onClick: () => { copy(); paste(); } }), btn('Rotate', { icon: 'refresh', sm: true, onClick: rotate }), btn('Delete', { icon: 'trash', sm: true, kind: 'danger', onClick: removeSelected }))));
    else if (comp(ids[0])) mount(inspector, compPanel(comp(ids[0])));
    else mount(inspector, wirePanel(S.design.wires.find(w => w.id === ids[0])));
    inspector.scrollTop = keep;
    if (inspector.dataset.focus) inspector.querySelector(`input[aria-label="${CSS.escape(inspector.dataset.focus)}"]`)?.focus();
  }
  function chipPanel() {
    const d = S.design, hybrid = d.technology === 'hybrid', o = d.options, set = (f, k) => (v) => edit(x => f(x, v), k);
    const sw = (label, k) => h('div', { class: 'cd-num' }, h('span', label), toggle(o[k], v => edit(x => { x.options[k] = v; })));
    const a = S.analysis, r = S.report;
    return [h('div', { class: 'panel-title' }, h('span', { class: 'grow' }, 'Chip'), S.about ? btn('Background', { icon: 'info', sm: true, kind: 'ghost', onClick: () => modal({ title: d.name, wide: true, body: about(S.about) }) }) : null), h('div', { class: 'cd-sec' },
      h('label', { class: 'cd-num wide' }, h('span', 'Name'), h('input', { class: 'input sm', value: d.name, maxlength: 80, onchange: (e) => edit(x => { x.name = e.target.value || x.name; }) })),
      number('Width', d.die.width, set((x, v) => { x.die.width = v; }), { min: 1000, max: 300000, unit: 'um' }), number('Height', d.die.height, set((x, v) => { x.die.height = v; }), { min: 1000, max: 300000, unit: 'um' }),
      hybrid ? number('Temperature', d.operating.stage_temperature_k, set((x, v) => { x.operating.stage_temperature_k = v; }), { min: 0.001, max: 400, unit: 'K', help: 'Temperature of the plate that holds the chip.' })
        : number('Plate temperature', d.operating.stage_temperature_k * 1000, set((x, v) => { x.operating.stage_temperature_k = v / 1000; }), { min: 1, max: 1000, unit: 'mK', help: 'Temperature of the mixing chamber plate that holds the chip.' }),
      hybrid || d.operating.magnetic_field_t ? number('Magnetic field', d.operating.magnetic_field_t || 0, set((x, v) => { x.operating.magnetic_field_t = v; }), { min: 0, max: 15, unit: 'T', help: 'Field in the plane of the chip. Spin and Majorana qubits need one; ordinary transmons do not survive it.' }) : null,
      h('a', { href: '#/system', class: 'small' }, d.system ? `Part of a machine with ${d.system.physical_qubits.toLocaleString('en-US')} qubits` : 'Plan a whole machine')),
      h('div', { class: 'panel-title' }, 'Lines'), h('div', { class: 'cd-sec' }, number('Centre width', o.cpw_width, set((x, v) => { x.options.cpw_width = v; }), { min: 1, max: 100, unit: 'um' }), number('Gap', o.cpw_gap, set((x, v) => { x.options.cpw_gap = v; }), { min: 1, max: 100, unit: 'um' }),
        number('Bend radius', o.bend_radius, set((x, v) => { x.options.bend_radius = v; }), { min: 5, max: 1000, unit: 'um' }), a && kv([['Impedance', eng(a.cpw.z0, 'Ω')], ['Wave speed', (a.cpw.v / 299792458).toFixed(3) + ' c']]), sw('Ground bridges', 'ground_bridges'), sw('Flux-trapping holes', 'flux_holes'), sw('Corner marks', 'corner_marks')),
      h('div', { class: 'panel-title' }, 'Facing chip'), h('div', { class: 'cd-sec' }, h('div', { class: 'cd-num', 'data-tip': 'A second, grounded chip lies face down over the inner part of this one, on indium bumps. Lines cross over it instead of on airbridges.' }, h('span', 'Flip chip'), toggle(!!o.flip_chip, v => edit(x => {
        if (v) { x.options.flip_chip = { gap_um: 8, margin_um: x.components.some(c => c.kind === 'launchpad') ? 760 : 300, bump_pitch_um: 300 }; if (useProcess(x, FLIP)) toast('The chip now uses the process with indium bumps. Undo goes back.', 'ok', 5000); } else delete x.options.flip_chip;
      }))), o.flip_chip ? [number('Distance', o.flip_chip.gap_um, set((x, v) => { x.options.flip_chip.gap_um = v; }), { min: 1, max: 100, unit: 'um', help: 'Vacuum between the two metal faces. Published processes use about 8 µm.' }), number('Uncovered rim', o.flip_chip.margin_um, set((x, v) => { x.options.flip_chip.margin_um = v; }), { min: 200, max: 20000, unit: 'um', help: 'Bond pads must lie in this rim.' }), number('Bump pitch', o.flip_chip.bump_pitch_um, set((x, v) => { x.options.flip_chip.bump_pitch_um = v; }), { min: 60, max: 5000, unit: 'um', help: 'Distance between ground bumps.' })] : null),
      h('div', { class: 'panel-title' }, 'Summary'), h('div', { class: 'cd-sec' }, r ? kv([['Rule errors', h('a', { href: '#/checks' }, String(r.errors))], ['Warnings', String(r.warnings)], ['Junctions', String(r.junctions)], ['Crossovers', String(r.crossovers)], a.yield_as_made && ['Collision-free chips', pct(a.yield_as_made.fraction), 'Share of chips without a frequency collision, straight from fabrication']]) : S.error ? h('div', { class: 'small muted' }, 'Fix the message above the chip first.') : spinner(),
        a && a.advice.slice(0, 6).map(v => h('div', { class: ['cd-advice', v.level] }, h('b', [v.topic, v.object].filter(Boolean).join(' · ')), h('div', v.text))))];
  }
  function compPanel(c) {
    const e = entry(c.kind), a = S.analysis?.qubits.find(q => q.id === c.id), g = S.geo?.resonators.find(r => r.id === c.id), rd = S.analysis?.qubits.find(q => q.readout?.resonator === c.id)?.readout;
    const set = (k) => (v) => edit(d => {
      const x = d.components.find(y => y.id === c.id), def = e.params.find(p => p.key === k).default;
      if (v === def) delete x.params[k]; else x.params[k] = v;
      if (k === 'tunable' && !v) d.wires = d.wires.filter(w => !((w.a.c === c.id && w.a.p === 'flux') || (w.b.c === c.id && w.b.p === 'flux')));
      if (c.kind === 'resonator' && k === 'coupler_web') snapResonator(d, x);
    }, c.id + k);
    const tunable = c.kind === 'xmon' && param(c, 'tunable') >= 0.5, dev = S.analysis?.devices.find(x => x.id === c.id), k = S.analysis?.couplers.find(x => x.id === c.id), env = e.environment, T = S.design.operating.stage_temperature_k, B = S.design.operating.magnetic_field_t || 0;
    const bad = [T > env.max_temperature_k && `It works up to ${kelvin(env.max_temperature_k)}, but the chip is at ${kelvin(T)}.`, B < env.min_field_t && `It needs a field of at least ${env.min_field_t} T.`, B > env.max_field_t && `It works in fields up to ${env.max_field_t} T.`].filter(Boolean);
    const missing = isQubit(c) ? [['ro', 'Add readout'], ['drive', 'Add drive line'], tunable && ['flux', 'Add flux line']].filter(m => m && !wireAt(c.id, m[0])) : [];
    return [h('div', { class: 'panel-title' }, icon(ICONS[c.kind]), h('span', { class: 'grow' }, e.name), btn('', { icon: 'trash', sm: true, kind: 'ghost', title: 'Delete (Del)', onClick: removeSelected })),
      h('div', { class: 'cd-sec small muted' }, e.summary + '.'), bad.length ? h('div', { class: 'cd-sec' }, alertBox('warn', bad.map(b => h('div', b)))) : null,
      missing.length ? h('div', { class: 'cd-sec row wrap' }, missing.map(([p, t]) => btn(t, { icon: 'plus', sm: true, onClick: () => complete(c, p) }))) : null,
      h('div', { class: 'cd-sec' }, h('label', { class: 'cd-num wide' }, h('span', 'Name'), h('input', { class: 'input sm mono', value: c.id, onchange: (ev) => rename(c.id, ev.target.value.trim()) })),
        number('X', c.x, v => edit(d => { d.components.find(y => y.id === c.id).x = v; }, c.id + 'x'), { min: -1e6, max: 1e6, unit: 'um' }), number('Y', c.y, v => edit(d => { d.components.find(y => y.id === c.id).y = v; }, c.id + 'y'), { min: -1e6, max: 1e6, unit: 'um' }),
        h('div', { class: 'cd-num' }, h('span', 'Rotation'), btn(c.rot + '°', { sm: true, icon: 'refresh', onClick: rotate }))),
      e.params.length ? h('div', { class: 'panel-title' }, 'Parameters') : null,
      h('div', { class: 'cd-sec' }, e.params.map(p => p.key === 'tunable' ? h('div', { class: 'cd-num', 'data-tip': p.help }, h('span', p.label), toggle(tunable, v => set('tunable')(v ? 1 : 0))) : p.key === 'electro_optic' ? h('div', { class: 'cd-num', 'data-tip': p.help }, h('span', p.label), toggle(param(c, p.key) >= 0.5, v => set(p.key)(v ? 1 : 0))) : p.key === 'asymmetry' && c.kind === 'xmon' && !tunable ? null : number(p.label, param(c, p.key), set(p.key), p))),
      a && [h('div', { class: 'panel-title' }, 'Predicted'), h('div', { class: 'cd-sec' }, kv([['f01', eng(a.f01_hz, 'Hz', 5)], ['Anharmonicity', eng(a.alpha_hz, 'Hz')], ['EJ / EC', a.ej_ec.toFixed(0)], ['Capacitance', eng(a.c_sigma_f, 'F')], ['Junction side', (a.jj_side_um * 1000).toFixed(0) + ' nm'], ['Junction Rn', eng(a.rn_ohm, 'Ω')], ['T1', eng(a.t1_s, 's')], ['T2', eng(a.t2_s, 's')],
        a.readout && ['g', eng(a.readout.g_hz, 'Hz')], a.readout && ['2χ', eng(a.readout.two_chi_hz, 'Hz')], ['Gate error', pct(a.gate_error, 3)]]), h('a', { href: '#/physics?q=' + c.id, class: 'small' }, 'All details'))],
      g && [h('div', { class: 'panel-title' }, 'Built'), h('div', { class: 'cd-sec' }, kv([['Length', (g.length_m * 1000).toFixed(3) + ' mm'], ['Runs', String(g.runs)], ['Feedline', g.feedline || 'none'], ['Reads out', g.qubit ? g.qubit.c : 'nothing'], rd && ['Frequency', eng(rd.f_hz, 'Hz', 5)], rd && ['Linewidth κ', eng(rd.kappa_hz, 'Hz')], rd && ['Coupling Q', eng(rd.qc, '')]]))],
      dev && [h('div', { class: 'panel-title' }, 'Predicted'), h('div', { class: 'cd-sec' }, kv(deviceRows(dev)), (dev.model?.notes || dev.part?.notes || []).map(n => h('div', { class: 'cd-advice' }, n)), h('a', { href: '#/physics?tab=devices&q=' + c.id, class: 'small' }, 'All details'))],
      k && [h('div', { class: 'panel-title' }, 'Interaction against flux'), h('div', { class: 'cd-sec' }, lineChart([{ name: 'J', points: k.flux.map((x, i) => ({ x, y: k.j_hz[i] / 1e6 })) }], { width: 300, height: 170, xLabel: 'Flux (flux quanta)', yLabel: 'J (MHz)' }), kv([['Between', k.qubits.join(' and ')], ['Off', eng(k.off_hz, 'Hz') + ' at ' + k.off_flux.toFixed(3)], ['On', eng(k.on_hz, 'Hz') + ' at ' + k.on_flux.toFixed(3)]]))],
      SOLVED.has(c.kind) && h('div', { class: 'cd-sec' }, c.shape ? h('p', { class: 'small muted' }, 'From ' + (S.design.shapes[c.shape]?.source || 'a drawing')) : null, h('a', { href: '#/physics?tab=circuit&q=' + c.id, class: 'small' }, 'Capacitances'), ' ', btn('Export for Palace', { icon: 'download', sm: true, title: 'Mesh and configuration for the finite-element solver Palace', onClick: () => palace(c.id) })),
      issuesOf(c.id)];
  }
  const SOLVED = new Set(['xmon', 'pocket', 'concentric', 'coupler', 'fluxonium', 'capacitor', 'shape']);
  async function palace(id) {
    const v = await promptDialog('Export ' + id + ' for Palace', 'Smallest mesh cell in µm', '3', 'Export'); if (!v) return;
    try { download(`${S.design.project_id}-${id}-palace.zip`, await api('palace', { design: S.design, qubit: id, cell_um: Number(v) }, { raw: true })); } catch (e) { toast(e.message, 'err', 6000); }
  }
  function wirePanel(w) {
    const g = S.geo?.wires.find(x => x.id === w.id), c = S.analysis?.couplings.find(x => x.wire === w.id);
    return [h('div', { class: 'panel-title' }, icon('link'), h('span', { class: 'grow' }, 'Wire ' + w.id), btn('', { icon: 'trash', sm: true, kind: 'ghost', title: 'Delete (Del)', onClick: removeSelected })),
      h('div', { class: 'cd-sec' }, kv([['From', `${w.a.c}.${w.a.p}`], ['To', `${w.b.c}.${w.b.p}`], g && ['Type', tag(g.role)], g && ['Length', g.length.toFixed(1) + ' µm'], g && ['Route', w.path.length ? 'fixed' : g.routed ? 'automatic' : 'not found'], c && ['Coupling J', eng(c.j_hz, 'Hz')], c && ['Residual ZZ', eng(c.zz_hz, 'Hz')], c && ['Detuning', eng(c.detuning_hz, 'Hz')]])),
      h('div', { class: 'cd-sec row wrap' }, w.path.length ? btn('Route automatically', { icon: 'wand', sm: true, onClick: () => edit(d => { d.wires.find(x => x.id === w.id).path = []; }) }) : btn('Edit waypoints', { icon: 'edit', sm: true, disabled: !g, onClick: () => waypoints(w, g) })), issuesOf(w.id)];
  }
  function waypoints(w, g) {
    const t = h('textarea', { class: 'input mono', rows: 8, style: 'width:100%' }, (w.path.length ? w.path : g.points.slice(1, -1)).map(p => p.map(v => Number(v.toFixed(3))).join(', ')).join('\n'));
    modal({ title: 'Waypoints of ' + w.id, body: field('One point per line, x, y in µm. The line runs straight between them, with rounded bends.', t), actions: [{ label: 'Cancel' }, { label: 'Fix this route', kind: 'primary', onClick: (close) => {
      const path = t.value.split('\n').filter(l => l.trim()).map(l => l.split(',').map(Number)); if (path.some(p => p.length !== 2 || !p.every(Number.isFinite))) return toast('Each line needs two numbers', 'err');
      edit(d => { d.wires.find(x => x.id === w.id).path = path; }); close();
    } }] });
  }
  const issuesOf = (id) => { const i = (S.report?.issues || S.geo?.issues || []).filter(x => x.objects.includes(id)); return i.length ? h('div', { class: 'cd-sec' }, i.slice(0, 8).map(x => alertBox(x.severity === 'error' ? 'err' : 'warn', x.message))) : null; };
  function rename(from, to) {
    if (from === to) return;
    if (!/^[A-Za-z0-9_-]{1,64}$/.test(to) || [...S.design.components, ...S.design.wires].some(x => x.id === to)) { toast('Names must be unique and use letters, digits, - and _', 'err'); return drawInspector(); }
    edit(d => { d.components.find(c => c.id === from).id = to; d.wires.forEach(w => [w.a, w.b].forEach(p => { if (p.c === from) p.c = to; })); }); select([to]);
  }

  // ── redraw ──
  const drawStatus = () => {
    const r = S.report;
    mount(status, S.busy ? [spinner(), S.busy + '…'] : S.error ? [h('span', { class: 'dot err' }), 'Not built'] : r ? h('a', { href: '#/checks', class: 'row gap4' }, h('span', { class: ['dot', r.errors ? 'err' : r.warnings ? 'warn' : 'ok'] }), r.errors || r.warnings ? `${r.errors} errors, ${r.warnings} warnings` : 'All checks pass') : null,
      h('span', { class: 'grow' }), h('span', `${S.design.components.reduce((n, c) => n + qubitCount(c), 0)} qubits`), h('span', `${S.design.components.length} components`), xy);
    mount(banner, S.error ? alertBox('err', S.error) : !S.design.components.length ? alertBox('', 'Drag a component from the left to start. A qubit offers “Add readout” and “Add drive line” once it is placed.') : null);
  };
  const off = on((w) => {
    if (!S.design) return;
    if (w === 'geo') view.geometryChanged();
    if (w === 'open') { view.fitted = false; view.paths = null; view.resize(); }
    if (w !== 'status') { drawInspector(); drawBar(); view.draw(); }
    drawStatus();
  });
  if (S.geo) view.geometryChanged();
  drawBar(); drawInspector(); drawStatus();
  requestAnimationFrame(() => { view.resize(); if (S.focus) view.centre(S.focus); });
  root.view = view;
  return () => { off(); view.destroy(); removeEventListener('keydown', key); removeEventListener('keyup', key); };
}

/** Headline numbers of any part that is not a transmon. */
export function deviceRows(x) {
  const m = x.model;
  if (m) return [['Qubits', x.qubits.length], ['Frequency', eng(m.f_hz, 'Hz', 5)], ['T1', time(m.t1_s)], ['T2*', time(m.t2_star_s)], ['T2 with echo', time(m.t2_s)], ['One-qubit gate', `${eng(m.gate1_s, 's')}, error ${pct(m.gate1_error, 3)}`], ['Two-qubit gate', `${eng(m.gate2_s, 's')}, error ${pct(m.gate2_error, 2)}`], ['Readout', `${eng(m.readout_s, 's')}, error ${pct(m.readout_error, 2)}`]];
  return x.part.values.map(v => [v.label, value(v)]);
}
export const time = (s) => !Number.isFinite(s) || s === null || s > 3.2e9 ? 'no limit found' : s > 86400 * 365 ? (s / 86400 / 365).toFixed(0) + ' years' : s > 7200 ? (s / 3600).toFixed(0) + ' h' : s > 120 ? (s / 60).toFixed(0) + ' min' : eng(s, 's');
export const value = (v) => v.unit === '' ? (Math.abs(v.value) >= 1e5 || (v.value && Math.abs(v.value) < 1e-3) ? v.value.toExponential(1) : String(Number(v.value.toPrecision(3)))) : ['dB', 'photons', '1/s', 'K', 'eV'].includes(v.unit) && Math.abs(v.value) >= 1e-3 && Math.abs(v.value) < 1e3 ? Number(v.value.toPrecision(3)) + ' ' + v.unit : v.unit === '1/s' ? eng(v.value, '', 3) + '/s' : eng(v.value, v.unit);

export async function saveRevision() {
  const note = await promptDialog('Save revision', 'What changed? (optional)', '', 'Save'); if (note === null) return;
  try { const { flush } = await import('/state.js'); await flush(); const r = await api(`projects/${S.design.project_id}/revisions`, { note }); toast(`Revision ${r.number} saved`, 'ok'); }
  catch (e) { toast(e.message, 'err', 5000); }
}
