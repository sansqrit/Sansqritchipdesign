// Real-world example chips and the reference of all components.
import { h, mount, btn, modal, tag, table, toast, download, spinner, alertBox, select as pick, seg, fmtInt } from '/vendor/ui.js';
import { api, openProject, S, MODALITY, kelvin } from '/state.js';
import { page } from '/pages.js';

const COLOR = { superconducting: 'blue', spin: 'green', topological: 'purple', ion: 'orange', atom: 'orange', defect: 'red', photonic: 'red', control: '', hybrid: 'purple' };
let cards = null;
const seen = { q: '', m: 'all', by: 'all' };
export async function openExample(id) { const r = await api('catalogue/' + id, undefined, { method: 'POST' }); S.lib = await api('library'); await openProject(r.id); return r.id; }

export function library(root) {
  const list = h('div', { class: 'cd-cards' }), body = h('div', { class: 'page-scroll' }), count = h('span', { class: 'small muted' });
  const draw = () => {
    const l = cards.filter(c => (seen.m === 'all' || c.about.modality === seen.m) && (seen.by === 'all' || (c.about.origin === 'concept') === (seen.by === 'concept')) && (c.name + c.about.organization + c.about.summary + c.about.modality).toLowerCase().includes(seen.q.toLowerCase()));
    count.textContent = `${l.length} of ${cards.length}`;
    mount(list, l.length ? l.map(c => h('div', { class: 'card pad hover cd-example', role: 'button', tabindex: 0, onclick: () => detail(c), onkeydown: (e) => { if (e.key === 'Enter') detail(c); } },
      h('b', c.name), h('div', { class: 'small muted' }, `${c.about.organization}, ${c.about.year} · ${fmtInt(c.qubits)} qubits`), h('p', c.about.summary), h('div', { class: 'row' }, tag(MODALITY[c.about.modality] || c.about.modality, COLOR[c.about.modality]), c.about.origin === 'concept' ? tag('Concept') : null))) : h('p', { class: 'muted' }, 'Nothing matches. Clear the search or choose another technology.'));
  };
  page(root, 'Examples', 'Chips from around the world, rebuilt from what has been published', null, body);
  (async () => {
    try {
      cards ??= await api('catalogue'); const kinds = [...new Set(cards.map(c => c.about.modality))];
      mount(body, h('p', { class: 'muted', style: 'max-width:78ch;margin-top:0' }, 'These are estimates from public documents, not the exact chips: companies do not publish their mask files, and have not reviewed these designs. They follow the published qubit count, arrangement and method; shapes, wiring and process are this program’s own. Each card lists its sources and what differs. Opening one makes a copy that you can change, test and export.'),
        h('div', { class: 'row wrap', style: 'margin-bottom:16px' }, h('input', { class: 'input', type: 'search', placeholder: 'Search', 'aria-label': 'Search examples', value: seen.q, style: 'max-width:240px', oninput: (e) => { seen.q = e.target.value; draw(); } }), pick([['all', 'Every technology'], ...kinds.map(k => [k, MODALITY[k] || k])], seen.m, v => { seen.m = v; draw(); }), seg([['all', 'All'], ['real', 'Real chips'], ['concept', 'Concepts']], seen.by, v => { seen.by = v; draw(); }), count), list);
      draw();
    } catch (e) { mount(body, alertBox('err', e.message)); }
  })();
  const open = async (c, close) => { try { await openExample(c.id); close(); location.hash = '#/design'; } catch (e) { toast(e.message, 'err', 6000); } };
  const save = async (c) => { try { download(c.id + '.sqc', await api('catalogue/' + c.id, undefined, { raw: true })); } catch (e) { toast(e.message, 'err', 6000); } };
  const detail = (c) => modal({ title: c.name, wide: true, body: about(c.about, c.qubits), actions: [{ label: 'Download .sqc', onClick: () => save(c) }, { label: 'Open a copy', kind: 'primary', onClick: (close) => open(c, close) }] });
}
export const about = (a, qubits) => h('div', { class: 'col gap16' }, h('div', { class: 'small muted' }, [a.organization, a.year, MODALITY[a.modality] || a.modality, qubits && fmtInt(qubits) + ' qubits'].filter(Boolean).join(' · ')), h('p', { style: 'margin:0;max-width:74ch' }, a.summary),
  a.published.length ? h('div', h('h3', { style: 'margin:0 0 6px;font-size:14px' }, a.origin === 'concept' ? 'What it builds on' : 'Published'), table([{ label: 'What', key: 'what' }, { label: 'Value', key: 'value' }, { label: 'Source', render: f => h('a', { href: f.source, target: '_blank', rel: 'noopener' }, new URL(f.source).hostname.replace(/^www\./, '')) }], a.published, { compact: true })) : null,
  a.differences.length ? h('div', h('h3', { style: 'margin:0 0 6px;font-size:14px' }, 'What differs here'), h('ul', { style: 'margin:0;padding-left:18px' }, a.differences.map(d => h('li', d)))) : null);

// ── component reference ──
export function parts(root) {
  const unit = (u) => u === 'um' ? 'µm' : u, carry = { metal: 'electric', light: 'light', ions: 'ions' };
  page(root, 'Components', 'Every part you can place, with its limits', null, h('div', { class: 'page-scroll' }, Object.keys(MODALITY).map(m => { const of = S.lib.components.filter(e => e.modality === m); return of.length ? [h('div', { class: 'section-title' }, MODALITY[m]), of.map(e => h('details', { class: 'card', style: 'margin-bottom:8px;padding:10px 14px' }, h('summary', { style: 'cursor:pointer' }, h('b', e.name), h('span', { class: 'muted' }, '  ' + e.summary + '.')),
    h('p', { class: 'small' }, `Works up to ${kelvin(e.environment.max_temperature_k)}, in fields of ${e.environment.min_field_t} to ${e.environment.max_field_t} T.`, e.environment.light ? ' Uses light, which disturbs superconductors nearby.' : '', e.environment.vacuum ? ' Needs vacuum above it.' : '', h('span', { class: 'mono muted' }, '  ' + e.kind)),
    e.pins.length ? h('p', { class: 'small' }, 'Pins: ' + e.pins.map((p, i) => `${p[0]} (${p[1]}, ${carry[e.carries[i]]})`).join(', ')) : null,
    e.params.length ? table([{ label: 'Parameter', key: 'label' }, { label: 'Name in the file', mono: true, key: 'key' }, { label: 'Default', num: true, render: p => p.default + ' ' + unit(p.unit) }, { label: 'Range', num: true, render: p => `${p.min} to ${p.max}` }, { label: '', render: p => h('span', { class: 'small muted' }, p.help) }], e.params, { compact: true }) : null))] : null; })));
}
