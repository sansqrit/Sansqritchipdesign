// Application shell in the Sansqrit design: top bar, navigation, routing.
import { h, mount, $, btn, icon, installTooltips, toast, empty } from '/vendor/ui.js';
import { S, on, emit, api, openProject } from '/state.js';
import { designer } from '/designer.js';
import { projects, newProject, physics, checks, fabrication, processPage, help } from '/pages.js';
import { emulator, cooling, system } from '/emulator.js';
import { library, parts } from '/library.js';
import { learn } from '/learn.js';

document.documentElement.dataset.theme = localStorage.getItem('sq.theme') || 'light';
const ROUTES = {
  projects: ['Projects', 'folder', projects], library: ['Examples', 'catalog', library], learn: ['Tutorials', 'notebook', learn], design: ['Designer', 'chip', designer, true], physics: ['Device physics', 'chart', physics, true], emulator: ['Emulator', 'play', emulator, true], cooling: ['Cooling', 'gauge', cooling, true], system: ['Whole machine', 'compute', system, true],
  checks: ['Checks', 'shield', checks, true], fabrication: ['Fabrication', 'flask', fabrication, true], parts: ['Components', 'grid', parts], process: ['Process', 'layers', processPage], help: ['Help', 'book', help],
};
function brandMark() {
  const s = h('svg', { class: 'brand-mark', viewBox: '0 0 24 24', 'aria-hidden': 'true' });
  [0, 60, 120].forEach(a => s.append(h('ellipse', { cx: 12, cy: 12, rx: 10, ry: 4, fill: 'none', stroke: 'var(--primary)', 'stroke-width': 1.6, transform: `rotate(${a} 12 12)` })));
  s.append(h('circle', { cx: 12, cy: 12, r: 2.6, fill: 'var(--primary)' }));
  return s;
}
const route = () => { const [p, q] = location.hash.replace(/^#\//, '').split('?'); return [ROUTES[p] ? p : S.design ? 'design' : 'projects', new URLSearchParams(q)]; };
const SAVE = { saved: 'Saved', saving: 'Saving…', dirty: 'Saving…', error: 'Not saved', conflict: 'Changed in another window' };

function chrome() {
  const [cur] = route(), dark = document.documentElement.dataset.theme === 'dark';
  mount($('#topbar'), btn('', { icon: 'menu', kind: 'ghost', title: 'Show or hide navigation', onClick: () => $('#shell').classList.toggle('side-collapsed') }), h('div', { class: 'brand' }, brandMark(), h('span', 'Sansqrit Chip')),
    S.design ? [h('span', { class: 'cd-top-name ellipsis' }, S.design.name), h('span', { class: ['cd-save', ['error', 'conflict'].includes(S.save) && 'status-err'], role: 'status' }, SAVE[S.save]), S.save === 'conflict' ? btn('Reload', { sm: true, onClick: () => { S.save = 'saved'; openProject(S.design.project_id); } }) : null] : null,
    h('span', { class: 'grow' }), h('div', { class: 'top-actions' }, btn('', { icon: dark ? 'sun' : 'moon', kind: 'ghost', title: dark ? 'Light theme' : 'Dark theme', onClick: () => { const t = dark ? 'light' : 'dark'; document.documentElement.dataset.theme = t; localStorage.setItem('sq.theme', t); chrome(); emit('theme'); } }), btn('', { icon: 'help', kind: 'ghost', title: 'Help', onClick: () => { location.hash = '#/help'; } })));
  const errors = S.report?.errors;
  mount($('#sidebar'), h('button', { class: 'nav-new', type: 'button', onclick: newProject }, icon('plus'), h('span', 'New chip')),
    Object.entries(ROUTES).map(([k, [label, ic, , needs]]) => [k === 'design' ? h('div', { class: 'nav-group' }, 'Chip') : k === 'parts' ? h('div', { class: 'nav-group' }, 'Reference') : null,
      h('button', { class: ['nav-item', k === cur && 'active'], type: 'button', disabled: needs && !S.design, style: needs && !S.design ? 'opacity:.45' : null, 'aria-current': k === cur ? 'page' : null, title: label, onclick: () => { location.hash = '#/' + k; } }, icon(ic), h('span', label), k === 'checks' && errors ? h('span', { class: 'badge' }, errors) : null)]),
    h('div', { class: 'nav-foot small muted' }, h('div', { class: 'nav-group' }, S.lib ? 'Version ' + S.lib.version : '')));
}
let leave = null;
function show() {
  const [name, q] = route(), root = $('#content'), [label, , draw, needs] = ROUTES[name];
  if (leave) { leave(); leave = null; }
  document.title = label + ' · Sansqrit Chip';
  mount(root);
  if (needs && !S.design) mount(root, empty('chip', 'No chip is open', 'Open one from Projects or create a new one.', btn('Projects', { onClick: () => { location.hash = '#/projects'; } })));
  else leave = draw(root, q) || null;
  chrome();
}
addEventListener('hashchange', show);
addEventListener('beforeunload', (e) => { if (S.design && S.save !== 'saved' && S.save !== 'conflict') e.preventDefault(); });
on(w => { if (['status', 'open', 'results', 'design'].includes(w)) chrome(); });

installTooltips();
(async () => {
  try {
    S.lib = await api('library');
    const last = localStorage.getItem('sq.chip.last');
    if (last) await openProject(last).catch(() => localStorage.removeItem('sq.chip.last'));
    show();
  } catch (e) { mount($('#content'), empty('warn', 'Sansqrit Chip could not start', e.message, btn('Try again', { onClick: () => location.reload() }))); toast(e.message, 'err'); }
})();
