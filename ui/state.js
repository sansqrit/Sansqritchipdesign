// Shared state, server calls, undo history, autosave and the build loop.
import { toast, debounce } from '/vendor/ui.js';

export const S = { lib: null, design: null, base: null, geo: null, report: null, analysis: null, sel: new Set(), busy: '', error: null, save: 'saved', undo: [], redo: [], version: 0, focus: null };
const subs = new Set();
export const on = (f) => { subs.add(f); return () => subs.delete(f); };
export const emit = (what) => [...subs].forEach(f => f(what));

export async function api(path, body, { method, raw } = {}) {
  let r;
  try {
    r = await fetch('/api/' + path, body === undefined && !method ? {} : { method: method || 'POST', headers: { 'X-Sansqrit': '1' }, body: body === undefined ? undefined : typeof body === 'string' || body instanceof Blob ? body : JSON.stringify(body) });
  } catch { throw Object.assign(new Error('The local server does not answer. Is sansqrit-chip still running?'), { status: 0 }); }
  if (!r.ok) {
    let m = r.statusText;
    try { m = (await r.json()).error || m; } catch { /* not JSON */ }
    throw Object.assign(new Error(m), { status: r.status });
  }
  return raw ? r.blob() : r.json();
}

// ── components ──
export const entry = (kind) => S.lib.components.find(e => e.kind === kind);
export const param = (c, key) => c.params[key] ?? entry(c.kind).params.find(p => p.key === key).default;
export const comp = (id) => S.design.components.find(c => c.id === id);
/** Transmons: the qubits whose wiring the designer can complete by itself. */
export const isQubit = (c) => ['xmon', 'pocket', 'concentric'].includes(c.kind);
const COUNT = { spin_array: ['dots'], donor: ['donors'], ion_trap: ['zones', 'ions'], atom_array: ['columns', 'rows'] };
export const qubitCount = (c) => !entry(c.kind).holds_qubits ? 0 : c.kind === 'color_center' ? 1 + Math.round(param(c, 'nuclei')) : (COUNT[c.kind] || []).reduce((n, k) => n * Math.round(param(c, k)), 1);
/** What a pin carries: metal, light or ions. Only equal pins connect. */
export const carries = (c, pin) => { const e = entry(c.kind); return e.carries[e.pins.findIndex(p => p[0] === pin)]; };
export const HYBRID = 'sansqrit-demo-hybrid', FLIP = 'sansqrit-demo-flip';
/** Move to a bundled process that has the layers a new part or option needs. Processes of the user stay as they are. */
export function useProcess(d, id) {
  if (d.process.id === id || !['sansqrit-demo-al', HYBRID].includes(d.process.id)) return false;
  const p = S.lib.processes.find(x => x.id === id); d.technology = 'hybrid'; d.process = { id: p.id, revision: p.revision }; return true;
}
export const MODALITY = { superconducting: 'Superconducting', support: 'Bumps, pads and marks', spin: 'Spins in silicon', topological: 'Topological', ion: 'Trapped ions', atom: 'Neutral atoms', defect: 'Diamond defects', photonic: 'Photonic and quantum LED', control: 'Cold control electronics', hybrid: 'Hybrid' };
/** Kelvin, as a person would say it. */
export const kelvin = (t) => t < 1 ? Number((t * 1000).toPrecision(3)) + ' mK' : Number(t.toPrecision(3)) + ' K';
export const process = () => S.lib.processes.find(p => p.id === S.design.process.id && p.revision === S.design.process.revision);
export function newId(prefix, taken = new Set([...S.design.components, ...S.design.wires].map(x => x.id))) {
  let n = 1;
  while (taken.has(prefix + n)) n++;
  taken.add(prefix + n);
  return prefix + n;
}

// ── edits ──
let lastKey = null;
/** Change the design. Edits with the same key right after each other undo as one. */
export function edit(change, key = null) {
  const before = JSON.stringify(S.design);
  if (change(S.design) === false) return;
  if (JSON.stringify(S.design) === before) return;
  if (!key || key !== lastKey) { S.undo.push(before); if (S.undo.length > 200) S.undo.shift(); }
  lastKey = key;
  S.redo = [];
  changed();
}
function changed() {
  const ids = new Set([...S.design.components, ...S.design.wires].map(x => x.id));
  S.sel.forEach(id => ids.has(id) || S.sel.delete(id));
  S.version++;
  S.save = 'dirty';
  emit('design');
  build(); save();
}
export function undo() { if (!S.undo.length) return; S.redo.push(JSON.stringify(S.design)); S.design = JSON.parse(S.undo.pop()); lastKey = null; changed(); }
export function redo() { if (!S.redo.length) return; S.undo.push(JSON.stringify(S.design)); S.design = JSON.parse(S.redo.pop()); lastKey = null; changed(); }
export function removeSelected() {
  const gone = new Set(S.sel);
  if (!gone.size) return;
  edit(d => {
    d.components = d.components.filter(c => !gone.has(c.id));
    d.wires = d.wires.filter(w => !gone.has(w.id) && !gone.has(w.a.c) && !gone.has(w.b.c));
  });
}
export function select(ids, add) {
  if (!add) S.sel.clear();
  ids.forEach(i => add && S.sel.has(i) ? S.sel.delete(i) : S.sel.add(i));
  emit('sel');
}
export const wireAt = (c, p) => S.design.wires.find(w => (w.a.c === c && w.a.p === p) || (w.b.c === c && w.b.p === p));
export function connect(d, a, b, id) { d.wires.push({ id: id || newId('w'), a, b, path: [] }); }

// ── autosave: one request at a time, each based on the digest the last one returned ──
let saving = false;
const save = debounce(async function run() {
  if (saving || !S.design || S.save === 'conflict') return;
  saving = true;
  const v = S.version, d = S.design;
  S.save = 'saving'; emit('status');
  try {
    const r = await api('projects/' + d.project_id, { design: d, base: S.base }, { method: 'PUT' });
    if (S.design?.project_id === d.project_id) { S.base = r.digest; S.save = v === S.version ? 'saved' : 'dirty'; }
  } catch (e) {
    S.save = e.status === 409 ? 'conflict' : 'error';
    S.saveError = e.message;
    toast('Not saved: ' + e.message, 'err', 6000);
  }
  saving = false;
  emit('status');
  if (S.save === 'dirty') save();
}, 500);
export async function flush() {
  for (let i = 0; i < 100 && S.save !== 'saved'; i++) {
    if (S.save === 'conflict' || S.save === 'error') throw new Error('The design is not saved: ' + S.saveError);
    await new Promise(r => setTimeout(r, 100));
  }
}

// ── build loop: geometry first, then checks and physics for the newest version ──
let building = false;
const build = debounce(async function run() {
  if (building || !S.design) return;
  building = true;
  while (S.design) {
    const v = S.version, design = JSON.parse(JSON.stringify(S.design));
    const stale = () => v !== S.version;
    try {
      S.busy = 'Building layout'; emit('status');
      const geo = await api('build', { design });
      if (stale()) continue;
      Object.assign(S, { geo: { ...geo, version: v }, error: null }); emit('geo');
      S.busy = 'Checking rules and physics'; emit('status');
      const [report, analysis] = await Promise.all([api('check', { design }), api('analyze', { design })]);
      if (stale()) continue;
      Object.assign(S, { report, analysis }); emit('results');
    } catch (e) {
      if (stale()) continue;
      Object.assign(S, { error: e.message, report: null, analysis: null }); emit('geo'); emit('results');
    }
    break;
  }
  building = false; S.busy = ''; emit('status');
}, 120);

export async function openProject(id) {
  if (S.design && S.design.project_id !== id) await flush().catch(() => {});
  const r = await api('projects/' + id);
  Object.assign(S, { design: r.design, about: r.about, base: r.digest, geo: null, report: null, analysis: null, error: null, undo: [], redo: [], save: 'saved', focus: null });
  S.sel.clear(); S.version++; lastKey = null;
  localStorage.setItem('sq.chip.last', id);
  emit('open'); emit('design'); build();
}
export function closeProject() { Object.assign(S, { design: null, geo: null, report: null, analysis: null, save: 'saved' }); S.version++; localStorage.removeItem('sq.chip.last'); emit('open'); }

// ── formatting ──
const UNITS = [[1e9, 'G'], [1e6, 'M'], [1e3, 'k'], [1, ''], [1e-3, 'm'], [1e-6, 'µ'], [1e-9, 'n'], [1e-12, 'p'], [1e-15, 'f']];
export function eng(v, unit, digits = 3) {
  if (v === null || v === undefined || !Number.isFinite(v)) return '–';
  if (v === 0) return '0 ' + unit;
  const [s, p] = UNITS.find(([s]) => Math.abs(v) >= s * 0.99999) || UNITS.at(-1);
  return Number((v / s).toPrecision(digits)) + ' ' + p + unit;
}
export const pct = (v, d = 1) => v === null || v === undefined ? '–' : v < 1e-3 && v > 0 ? (v * 100).toPrecision(2) + ' %' : (v * 100).toFixed(d) + ' %';
