// Projects, physics, cryostat, checks, fabrication, process and help pages.
import { h, mount, btn, icon, field, select as pick, seg, toggle, toast, tabs, table, tag, alertBox, empty, modal, confirmDialog, spinner, download, timeAgo, markdown, fmtBytes, menu } from '/vendor/ui.js';
import { lineChart } from '/vendor/charts.js';
import { S, on, api, edit, openProject, closeProject, select, eng, pct, process, isQubit, flush, entry, HYBRID, kelvin } from '/state.js';
import { deviceRows, time, value } from '/designer.js';

export const page = (root, title, sub, actions, ...body) => mount(root, h('div', { class: 'page' }, h('div', { class: 'page-head' }, h('div', h('h1', title), sub && h('div', { class: 'sub' }, sub)), h('span', { class: 'grow' }), actions), body));
export const card = (title, ...body) => h('div', { class: 'card' }, h('div', { class: 'card-head' }, title), h('div', { class: 'card-body' }, body));
export const waiting = () => S.error ? empty('warn', 'The chip could not be built', S.error, btn('Back to the designer', { onClick: () => { location.hash = '#/design'; } })) : empty('chip', 'Calculating…', 'The first build of a new shape takes a few seconds.', spinner());
export const stat = (k, v) => h('div', { class: 'stat' }, h('span', { class: 'v' }, v), h('span', { class: 'k' }, k));
/** Rebuild a page when results change, but not under the user's hands. */
export const live = (draw, what = ['results', 'geo']) => { draw(); return on(w => what.includes(w) && draw()); };

// ── projects ──
const slug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 48) || 'chip';
export function newProject() {
  const v = { name: 'My quantum chip', shape: 'grid', qubits: 9, tunable: false, program: '' };
  const prog = field('OpenQASM program', h('textarea', { class: 'input mono', rows: 7, style: 'width:100%', placeholder: 'qubit[4] q;\ncx q[0], q[3];', oninput: (e) => { v.program = e.target.value; } }), 'Qubits that interact often become neighbours. Up to 200 qubits. The result says how many swaps the program still needs.');
  const n = h('input', { class: 'input', type: 'number', min: 1, max: 2000, value: v.qubits, oninput: (e) => { v.qubits = Number(e.target.value); } });
  const count = field('Number of qubits', n, '1 to 2000. One exposure field of the demonstration process holds a chain of about 30 or a lattice of about 240 to 350.'), tune = h('label', { class: 'check' }, toggle(false, x => { v.tunable = x; }), 'Flux-tunable qubits, each with a flux line');
  prog.classList.add('hidden');
  const show = () => { tune.classList.toggle('hidden', ['blank', 'hybrid'].includes(v.shape)); count.classList.toggle('hidden', ['blank', 'hybrid', 'program'].includes(v.shape)); prog.classList.toggle('hidden', v.shape !== 'program'); };
  modal({ title: 'New chip', body: h('div', { class: 'col gap16' }, field('Name', h('input', { class: 'input', value: v.name, maxlength: 80, oninput: (e) => { v.name = e.target.value; } })),
    field('Start from', pick([['grid', 'Square grid'], ['heavy_hex', 'Heavy hexagon'], ['heavy_square', 'Heavy square'], ['chain', 'Chain, wired from the die edge'], ['program', 'Arrangement for my program'], ['blank', 'Empty chip, superconducting'], ['hybrid', 'Empty chip, any technology']], v.shape, x => { v.shape = x; show(); }), 'Lattices come complete: couplers, readout, control lines and collision-free frequencies. For ready-made spin, ion, atom, photonic and hybrid chips, see Examples.'), count, prog, tune),
  actions: [{ label: 'Cancel' }, { label: 'Create', kind: 'primary', onClick: async (close) => {
    if (!v.name.trim()) return toast('The chip needs a name', 'err');
    try {
      const taken = new Set((await api('projects')).map(p => p.id)); let id = slug(v.name), k = 2; while (taken.has(id)) id = slug(v.name).slice(0, 44) + '-' + k++;
      const own = v.shape === 'program'; if (own && !v.program.trim()) return toast('Paste a program first', 'err');
      const r = await api('template', { id, name: v.name.trim(), program: own ? v.program : null, shape: ['blank', 'hybrid', 'program'].includes(v.shape) ? null : v.shape, hybrid: v.shape === 'hybrid', qubits: v.qubits, tunable: v.tunable });
      const d = own ? r.design : r; if (own) toast(`${r.two_qubit_gates} two-qubit gates, ${r.swaps} swaps needed (${r.swaps_plain_grid} on a plain lattice). Program qubit k is Q(k+1).`, 'ok', 9000);
      await api('projects/' + id, { design: d, base: null }, { method: 'PUT' }); close(); await openProject(id); location.hash = '#/design';
    } catch (e) { toast(e.message, 'err', 6000); }
  } }] });
}
export async function exportSqc(id) { try { if (S.design?.project_id === id) await flush(); download(id + '.sqc', await api(`projects/${id}/sqc`, undefined, { raw: true })); } catch (e) { toast(e.message, 'err', 6000); } }
export function projects(root) {
  const body = h('div', { class: 'page-scroll' }, h('div', { class: 'empty' }, spinner()));
  const file = h('input', { type: 'file', accept: '.sqc,.json', class: 'hidden', onchange: async () => {
    try { const r = await api('import', file.files[0]); S.lib = await api('library'); await openProject(r.id); location.hash = '#/design'; } catch (e) { toast('Import failed: ' + e.message, 'err', 6000); } file.value = '';
  } });
  page(root, 'Projects', 'Saved on this computer', [file, btn('Examples', { icon: 'catalog', onClick: () => { location.hash = '#/library'; } }), btn('Open .sqc file', { icon: 'upload', onClick: () => file.click() }), btn('New chip', { icon: 'plus', kind: 'primary', onClick: newProject })], body);
  const load = async () => {
    try {
      const l = await api('projects');
      mount(body, l.length ? h('div', { class: 'grid auto' }, l.map(p => h('div', { class: 'card pad hover', role: 'button', tabindex: 0, onclick: () => open(p.id), onkeydown: (e) => e.key === 'Enter' && open(p.id) },
        h('div', { class: 'row' }, icon('chip'), h('b', { class: 'grow ellipsis' }, p.name), btn('', { icon: 'more', kind: 'ghost', sm: true, title: 'More', onClick: (e) => { e.stopPropagation(); more(e.currentTarget, p); } })),
        h('div', { class: 'small muted', style: 'margin-top:8px' }, `${p.qubits} qubits · ${p.components} components · ${p.revisions} revisions`), h('div', { class: 'small muted' }, 'Changed ' + timeAgo(p.modified * 1000)))))
        : empty('chip', 'No chips yet', 'Start from a finished lattice, an empty die or a real-world example. The tutorials show how.', h('div', { class: 'row' }, btn('New chip', { icon: 'plus', kind: 'primary', onClick: newProject }), btn('Examples', { onClick: () => { location.hash = '#/library'; } }), btn('Tutorials', { onClick: () => { location.hash = '#/learn'; } }))));
    } catch (e) { mount(body, alertBox('err', e.message)); }
  };
  const open = async (id) => { try { await openProject(id); location.hash = '#/design'; } catch (e) { toast(e.message, 'err', 6000); } };
  const more = (el, p) => menu(el, [{ label: 'Revisions', icon: 'history', onClick: () => revisions(p) }, { label: 'Export as .sqc', icon: 'download', onClick: () => exportSqc(p.id) }, '-',
    { label: 'Delete', icon: 'trash', danger: true, onClick: async () => { if (await confirmDialog('Delete project', `“${p.name}” moves to the _trash folder of your data directory, where you can still restore it by hand.`, 'Delete', true)) { try { if (S.design?.project_id === p.id) { await flush().catch(() => {}); closeProject(); } await api('projects/' + p.id, undefined, { method: 'DELETE' }); load(); } catch (e) { toast(e.message, 'err'); } } } }]);
  const revisions = async (p) => {
    const l = await api(`projects/${p.id}/revisions`);
    const m = modal({ title: 'Revisions of ' + p.name, wide: true, body: table([{ label: 'No.', key: 'number' }, { label: 'Saved', render: r => new Date(r.saved * 1000).toLocaleString() }, { label: 'Note', key: 'note' }, { label: 'Digest', mono: true, render: r => r.digest.slice(0, 12) }, { label: '', render: r => btn('Restore', { sm: true, onClick: async () => { try { await openProject(p.id); edit(() => { S.design = r.design; }); m.close(); location.hash = '#/design'; toast(`Revision ${r.number} restored. Undo brings back the previous state.`, 'ok', 5000); } catch (e) { toast(e.message, 'err'); } } }) }], [...l].reverse(), { empty: 'No revisions yet. Use “Save revision” in the designer.' }) });
  };
  load();
}

// ── physics ──
export function physics(root, query) {
  let tab = query.get('tab') || '', sel = query.get('q');
  return live(() => {
    const a = S.analysis; if (!a) return page(root, 'Device physics', null, null, waiting());
    const body = h('div', { class: 'page-scroll' }), views = { qubits, devices, couplings, collisions, readout, circuit }; if (!views[tab]) tab = a.qubits.length || !a.devices.length ? 'qubits' : 'devices';
    page(root, 'Device physics', 'Predicted from the drawn shapes; measured devices scatter around these values', tag('Estimate', 'orange'), tabs([['qubits', 'Transmons', a.qubits.length], ['devices', 'Other devices', a.devices.length], ['couplings', 'Couplings', a.couplings.length], ['collisions', 'Frequencies and yield'], ['readout', 'Readout'], ['circuit', 'Circuit']], tab, t => { tab = t; mount(body, views[t](a)); }), body);
    mount(body, views[tab](a));
  });
  function qubits(a) {
    const box = h('div'); const show = (q) => { sel = q.id; mount(box, detail(q)); };
    const t = table([{ label: 'Qubit', render: q => h('b', q.id) }, { label: 'f01', num: true, render: q => eng(q.f01_hz, 'Hz', 5) }, { label: 'Anharmonicity', num: true, render: q => eng(q.alpha_hz, 'Hz') }, { label: 'EJ/EC', num: true, render: q => q.ej_ec.toFixed(0) }, { label: 'T1', num: true, render: q => eng(q.t1_s, 's') }, { label: 'T2', num: true, render: q => eng(q.t2_s, 's') },
      { label: 'Excited at rest', num: true, render: q => pct(q.excited_population, 2) }, { label: 'Gate error', num: true, render: q => pct(q.gate_error, 3) }, { label: 'Readout error', num: true, render: q => q.readout ? pct(q.readout.error, 2) : '–' }], a.qubits, { compact: true, onRow: show, empty: a.devices.length ? 'No transmons on this chip. See “Other devices”.' : 'No qubits on this chip yet.' });
    const first = a.qubits.find(q => q.id === sel) || a.qubits[0]; if (first) show(first);
    return [h('div', { class: 'card', style: 'max-height:320px;overflow:auto;margin-bottom:20px' }, t), box];
  }
  function circuit() {
    const box = h('div', waiting()), design = S.design;
    api('circuit', { design }).then(c => {
      const ff = (v) => (v * 1e15).toFixed(Math.abs(v) < 1e-15 ? 3 : 2);
      const part = c.parts.find(p => p.id === sel) || c.parts[0], out = h('div');
      const show = (p) => { sel = p.id; const j = p.junction; mount(out, h('h2', { style: 'margin-bottom:12px' }, p.id, ' ', h('span', { class: 'muted', style: 'font-weight:400' }, entry(p.kind).name)), h('div', { class: 'cd-two' },
        card('Capacitances in fF', h('div', { style: 'overflow:auto' }, table([{ label: '', render: r => h('b', r.n) }, { label: 'to ground', num: true, render: r => ff(p.mutual_f[r.i][r.i]) }, ...p.nodes.map((n, k) => ({ label: 'to ' + n, num: true, render: r => k === r.i ? '–' : ff(p.mutual_f[r.i][k]) }))], p.nodes.map((n, i) => ({ n, i })), { compact: true })), h('p', { class: 'small muted' }, `Changed by ${pct(p.mesh_change)} in the last mesh refinement, before extrapolation.`)),
        j ? card('Junction', h('dl', { class: 'kv' }, [['Between', `${j.from} and ${j.to}`], ['Critical current', eng(j.ic_a, 'A')], ['EJ', eng(j.ej_hz, 'Hz', 4)], ['Inductance', eng(j.lj_h, 'H')], j.shunt_h && ['Shunt inductance', eng(j.shunt_h, 'H')], ['Total capacitance', eng(p.c_sigma_f, 'F', 4)], ['EC', eng(p.ec_hz, 'Hz', 4)]].filter(Boolean).flatMap(([k, v]) => [h('dt', k), h('dd', v)]))) : null)); };
      mount(box, h('div', { class: 'row', style: 'margin-bottom:12px' }, h('span', { class: 'muted grow' }, `The chip as an electrical circuit. Lines have ${c.z0_ohm.toFixed(1)} Ω.`), btn('SPICE netlist', { icon: 'download', onClick: async () => { try { download(S.design.project_id + '.cir', await api('netlist', { design: S.design }, { raw: true })); } catch (e) { toast(e.message, 'err', 6000); } } })),
        c.parts.length ? [h('div', { class: 'card', style: 'max-height:260px;overflow:auto;margin-bottom:20px' }, table([{ label: 'Part', render: p => h('b', p.id) }, { label: 'Type', render: p => entry(p.kind).name }, { label: 'Pieces of metal', num: true, render: p => p.nodes.length }, { label: 'Total capacitance', num: true, render: p => p.c_sigma_f ? eng(p.c_sigma_f, 'F') : '–' }, { label: 'Junction inductance', num: true, render: p => p.junction ? eng(p.junction.lj_h, 'H') : '–' }], c.parts, { compact: true, onRow: show })), out] : empty('chip', 'No parts with solved capacitances', 'Transmons, couplers, finger capacitors and own shapes appear here.'),
        c.resonators.length ? h('div', { class: 'card', style: 'margin-top:20px' }, table([{ label: 'Resonator', render: r => h('b', r.id) }, { label: 'Frequency', num: true, render: r => eng(r.f_hz, 'Hz', 5) }, { label: 'L', num: true, render: r => eng(r.l_h, 'H') }, { label: 'C', num: true, render: r => eng(r.c_f, 'F') }, { label: 'Impedance', num: true, render: r => eng(r.z_ohm, 'Ω') }], c.resonators, { compact: true })) : null);
      if (part) show(part);
    }).catch(e => mount(box, alertBox('err', e.message)));
    return box;
  }
  function devices(a) {
    const box = h('div'), f = (k, u, d) => x => x.model ? eng(x.model[k], u, d) : '–', p = (k, d) => x => x.model ? pct(x.model[k], d) : '–';
    const show = (x) => { sel = x.id; const m = x.model || x.part; mount(box, h('h2', { style: 'margin-bottom:12px' }, x.id, ' ', h('span', { class: 'muted', style: 'font-weight:400' }, entry(x.kind).name)), h('div', { class: 'cd-two' },
      card(x.model ? 'As a qubit' : 'Performance', h('dl', { class: 'kv' }, deviceRows(x).flatMap(([k, v]) => [h('dt', k), h('dd', v)]))),
      x.model ? card('What limits it', bars(m.limits)) : null, x.model && m.values.length ? card('Behind the numbers', h('dl', { class: 'kv' }, m.values.flatMap(v => [h('dt', v.label), h('dd', value(v))]))) : null,
      card('Worth knowing', m.notes.length ? h('ul', { style: 'margin:0;padding-left:18px' }, m.notes.map(n => h('li', n))) : 'Nothing unusual at these settings.', h('p', { class: 'small muted' }, `Works up to ${kelvin(entry(x.kind).environment.max_temperature_k)}, in fields of ${entry(x.kind).environment.min_field_t} to ${entry(x.kind).environment.max_field_t} T.`)))); };
    const t = table([{ label: 'Part', render: x => h('b', x.id) }, { label: 'Type', render: x => entry(x.kind).name }, { label: 'Qubits', num: true, render: x => x.qubits.length || '–' }, { label: 'T1', num: true, render: x => x.model ? time(x.model.t1_s) : '–' }, { label: 'T2', num: true, render: x => x.model ? time(x.model.t2_s) : '–' }, { label: 'Gate errors, one and two qubits', num: true, render: x => x.model ? `${pct(x.model.gate1_error, 3)}, ${pct(x.model.gate2_error, 2)}` : '–' }, { label: 'Readout error', num: true, render: p('readout_error', 2) }, { label: 'Heat', num: true, render: x => x.power_w ? eng(x.power_w, 'W') : '–' }], a.devices, { compact: true, onRow: show, empty: 'Only transmon circuits on this chip.' });
    const first = a.devices.find(x => x.id === sel) || a.devices[0]; if (first) show(first);
    return [h('div', { class: 'card', style: 'max-height:320px;overflow:auto;margin-bottom:20px' }, t), box];
  }
  function bars(list, unit = 's') { const m = Math.min(...list.map(c => c.limit_s)); return h('div', { class: 'cd-bars' }, list.flatMap(c => [h('span', c.name), h('div', { class: 'track' }, h('i', { style: `width:${Math.max(1, 100 * m / c.limit_s)}%` })), h('span', { class: 'cd-num-v' }, c.limit_s > 1 ? 'negligible' : eng(c.limit_s, unit))])); }
  function detail(q) {
    const r = q.readout, kv = (rows) => h('dl', { class: 'kv' }, rows.filter(Boolean).flatMap(([k, v]) => [h('dt', k), h('dd', v)]));
    const out = [h('h2', { style: 'margin-bottom:12px' }, q.id), h('div', { class: 'cd-two' },
      card('Circuit', kv([['Capacitance', eng(q.c_sigma_f, 'F', 4)], ['EC / EJ', `${eng(q.ec_hz, 'Hz', 4)} / ${eng(q.ej_hz, 'Hz', 4)}`], ['Critical current', eng(q.ic_a, 'A')], ['Junction', `${q.junctions} × ${(q.jj_side_um * 1000).toFixed(0)} nm square, ${eng(q.rn_ohm, 'Ω')} at room temperature`], ['Charge dispersion', eng(q.charge_dispersion_hz, 'Hz')], ['Pi pulse at the chip', q.pi_pulse_v ? eng(q.pi_pulse_v, 'V') + ' peak, 30 ns' : 'no drive line'], ['Effective temperature', eng(q.effective_temperature_k, 'K')], q.flux_period_a && ['Flux period', eng(q.flux_period_a, 'A')]])),
      r ? card('Readout', kv([['Resonator', `${r.resonator} at ${eng(r.f_hz, 'Hz', 5)}`], ['Coupling g', eng(r.g_hz, 'Hz')], ['Shift 2χ', eng(r.two_chi_hz, 'Hz')], ['Linewidth κ', eng(r.kappa_hz, 'Hz')], ['Qc / Qi', `${eng(r.qc, '')} / ${eng(r.qi, '')}`], ['Critical photons', r.n_crit.toFixed(0)], ['Thermal photons', r.n_thermal.toExponential(1)], ['Assignment error', pct(r.error, 2) + ' in 600 ns']])) : card('Readout', 'No resonator is connected.'),
      card('What limits T1: ' + eng(q.t1_s, 's'), h('p', { class: 'small muted' }, 'Lifetime if this were the only loss. Longest bar limits most.'), bars(q.t1_channels)), card('What limits T2: ' + eng(q.t2_s, 's'), h('p', { class: 'small muted' }, 'Pure dephasing from each source, on top of T1.'), bars(q.dephasing_channels)),
      pulseCard(q), q.tunable ? tuneCard(q) : null)];
    return out;
  }
  function pulseCard(q) {
    const v = { duration: 30, angle: 180, drag: 1, detuning: 0, square: false }, out = h('div');
    const num = (k, label, step) => h('label', { class: 'cd-num' }, h('span', label), h('input', { class: 'input sm', type: 'number', step, value: v[k], onchange: (e) => { v[k] = Number(e.target.value); run(); } }));
    async function run() {
      try {
        const t = await api('pulse', { design: S.design, qubit: q.id, pulse: { duration: v.duration * 1e-9, angle: v.angle * Math.PI / 180, drag: v.drag, detuning: v.detuning * 1e6, square: v.square } }), last = t.p.at(-1);
        mount(out, lineChart([0, 1, 2].map(k => ({ name: `|${k}⟩`, points: t.t.map((x, i) => ({ x: x * 1e9, y: t.p[i][k] })) })), { width: 460, height: 210, xLabel: 'Time (ns)', yLabel: 'Population', yMin: 0, yMax: 1 }), h('div', { class: 'small muted' }, `End: |0⟩ ${pct(last[0], 2)}, |1⟩ ${pct(last[1], 2)}, leakage ${pct(t.leakage, 3)}`));
      } catch (e) { mount(out, alertBox('err', e.message)); }
    }
    run();
    return card('Drive pulse', h('div', { style: 'display:grid;grid-template-columns:1fr 1fr;gap:4px 16px;margin-bottom:8px' }, num('duration', 'Length (ns)', 1), num('angle', 'Angle (°)', 5), num('drag', 'DRAG', 0.1), num('detuning', 'Detuning (MHz)', 1)), h('label', { class: 'check small' }, toggle(false, x => { v.square = x; run(); }), 'Square envelope'), out);
  }
  function tuneCard(q) {
    const out = h('div', spinner());
    api('tuning', { design: S.design, qubit: q.id }).then(t => mount(out, lineChart([{ name: 'f01', points: t.flux.map((x, i) => ({ x, y: t.f01_hz[i] / 1e9 })) }], { width: 460, height: 210, xLabel: 'Flux (flux quanta)', yLabel: 'f01 (GHz)' }), h('div', { class: 'small muted' }, `At 0.2 flux quanta, flux noise alone limits dephasing to ${eng(t.t_phi_s[40], 's')}.`)), e => mount(out, alertBox('err', e.message)));
    return card('Flux tuning', out);
  }
  function couplings(a) {
    return h('div', { class: 'card' }, table([{ label: 'Wire', mono: true, key: 'wire' }, { label: 'Between', render: c => `${c.a} – ${c.b}` }, { label: 'J', num: true, render: c => eng(c.j_hz, 'Hz') }, { label: 'Residual ZZ', num: true, render: c => eng(c.zz_hz, 'Hz') }, { label: 'Detuning', num: true, render: c => eng(c.detuning_hz, 'Hz') }, { label: 'Lowest bus mode', num: true, render: c => eng(c.bus_mode_hz, 'Hz') }, { label: 'Length', num: true, render: c => c.length_um.toFixed(0) + ' µm' }], a.couplings, { compact: true, empty: 'No qubits are coupled. Drag between two coupler pins in the designer.' }));
  }
  function collisions(a) {
    const y = (t, v, hint) => card(t, v ? [stat(`of chips have no collision (${v.good} of ${v.samples} simulated)`, pct(v.fraction, v.fraction < 0.01 ? 2 : 1)), h('div', { class: 'small muted', style: 'margin-top:8px' }, `95 % interval ${pct(v.low, 2)} to ${pct(v.high, 2)}. Frequency scatter ${eng(v.sigma_f_hz, 'Hz')} (one sigma). ${hint}`)] : 'Needs at least two coupled qubits.');
    return [h('div', { class: 'cd-two', style: 'margin-bottom:20px' }, y('Straight from fabrication', a.yield_as_made, 'Set by the junction resistance spread in the process file.'), y('After laser tuning', a.yield_tuned, 'Uses the 14 MHz scatter published for annealed junctions.')),
      h('p', { class: 'muted' }, a.couplings.length ? `Closest approach of the design targets to any collision: ${eng(a.worst_margin_hz, 'Hz')}. The conditions describe cross-resonance gates between fixed-frequency qubits; tunable qubits can move away from them.` : ''),
      h('div', { class: 'card' }, table([{ label: 'Type', key: 'kind' }, { label: 'Qubits', render: c => c.qubits.join(', ') }, { label: 'Condition', key: 'meaning' }, { label: 'Distance', num: true, render: c => eng(c.distance_hz, 'Hz') }, { label: 'Must exceed', num: true, render: c => c.bound_hz ? eng(c.bound_hz, 'Hz') : '–' }], a.collisions, { compact: true, empty: 'No collisions at the design targets.' }))];
  }
  function readout(a) { return a.feeds.length ? a.feeds.map(f => h('div', { style: 'margin-bottom:16px' }, card(`Feedline ${f.id}`, lineChart([{ name: 'S21', points: f.f_hz.map((x, i) => ({ x: x / 1e9, y: f.s21_db[i] })) }], { width: 900, height: 220, xLabel: 'Frequency (GHz)', yLabel: 'S21 (dB)', yMax: 0, yMin: Math.min(-10, 10 * Math.floor(Math.min(...f.s21_db) / 10)) }), h('div', { class: 'small muted' }, 'Resonators: ' + f.resonators.join(', '))))) : empty('noise', 'No readout yet', 'Place a resonator beside a feedline.'); }
}

// ── checks ──
export function checks(root) {
  let only = 'all';
  const draw = () => {
    const r = S.report; if (!r) return page(root, 'Checks', null, null, waiting());
    const go = (i) => { S.focus = i.at; select(i.objects); location.hash = '#/design'; };
    const rows = r.issues.filter(i => only === 'all' || i.severity === only).slice(0, 500);
    const list = h('div', { class: 'card' }, table([{ label: '', render: i => tag(i.severity, i.severity === 'error' ? 'red' : 'orange') }, { label: 'Rule', mono: true, key: 'rule' }, { label: 'Finding', key: 'message' }, { label: 'Place', num: true, render: i => i.at ? i.at.map(v => v.toFixed(0)).join(', ') + ' µm' : '' }], rows, { compact: true, onRow: go, empty: 'Nothing to fix.' }));
    page(root, 'Checks', 'Run on the finished polygons, not on the drawing instructions', seg([['all', `All ${r.issues.length}`], ['error', `Errors ${r.errors}`], ['warning', `Warnings ${r.warnings}`]], only, v => { only = v; draw(); }), h('div', { class: 'page-scroll' },
      r.errors ? alertBox('err', `${r.errors} errors must be fixed before the chip can be submitted. Click one to see it on the chip.`) : alertBox('ok', 'No errors. These rules come from the selected process file; a foundry’s own sign-off deck still has the last word.'),
      h('div', { class: 'section-title' }, 'Findings'), list, h('div', { class: 'section-title' }, 'Rules'),
      h('div', { class: 'card' }, table([{ label: '', width: '32px', render: c => h('span', { class: c.count ? 'status-err' : 'status-ok' }, icon(c.count ? 'x' : 'check')) }, { label: 'Rule', mono: true, key: 'rule' }, { label: 'What it checks', key: 'what' }, { label: 'Limit', key: 'limit' }, { label: 'Findings', num: true, key: 'count' }], r.checks, { compact: true })),
      h('p', { class: 'small muted', style: 'margin-top:12px' }, `${r.nets} nets on ${r.islands} pieces of metal, ${r.junctions} junctions, ${r.crossovers} signal crossovers, ${r.ground_bridges} ground bridges, ${pct(r.etched_fraction)} of the base metal etched.`)));
  };
  return live(draw);
}

// ── fabrication ──
export function fabrication(root) {
  const q = { stage: 'review', run_id: '', deck_digest: '', approval_reference: '', foundry_receipt_reference: '' };
  let info = null, token = 0;
  const body = h('div', { class: 'page-scroll' });
  page(root, 'Fabrication', 'Release the chip as mask data with its evidence', null, body);
  const load = async () => {
    const t = ++token; if (!S.report) return mount(body, waiting());
    if (!info) mount(body, h('div', { class: 'empty' }, spinner(), 'Writing the mask file and reading it back…'));
    try { const r = await api('gates', { design: S.design, release: q }); if (t !== token) return; info = r; draw(); } catch (e) { if (t === token) mount(body, alertBox('err', e.message)); }
  };
  const text = (k, label, hint) => field(label, h('input', { class: 'input mono', value: q[k], onchange: (e) => { q[k] = e.target.value.trim(); load(); } }), hint);
  function draw() {
    const p = process(), need = q.stage === 'review' ? 2 : info.gates.length, open = info.gates.slice(0, need).filter(g => !g.ok);
    mount(body, p.kind === 'synthetic' ? h('div', { style: 'margin-bottom:16px' }, alertBox('warn', h('b', 'Demonstration process. '), 'You can export a complete package for review and practice, but not a submission. For a real run, get the process file, rule deck and design kit under agreement from your foundry, and import them under Process.')) : null,
      h('div', { class: 'cd-two' },
        card('Release', h('div', { class: 'col gap12' }, field('Stage', pick([['review', 'Review: share and inspect'], ['submission_approved', 'Approved for submission to the foundry'], ['foundry_accepted', 'Accepted by the foundry']], q.stage, v => { q.stage = v; load(); })),
          q.stage !== 'review' ? [text('run_id', 'Run ID', 'From the foundry’s shuttle or lot booking'), text('deck_digest', 'SHA-256 of the foundry rule deck', 'Of the exact deck that passed your layout'), text('approval_reference', 'Approval reference', 'Ticket or document that records who approved'), q.stage === 'foundry_accepted' ? text('foundry_receipt_reference', 'Foundry receipt reference') : null] : null,
          h('div', { class: 'row' }, btn('Export .sqc', { icon: 'download', onClick: () => exportSqc(S.design.project_id) }), btn('Export package', { icon: 'download', kind: 'primary', disabled: open.length > 0, onClick: exportZip }), h('span', { class: 'small muted' }, `Mask file ${fmtBytes(info.gds_bytes)}`)), h('div', { class: 'small muted mono', style: 'overflow-wrap:anywhere' }, 'layout.gds sha256 ' + info.gds_sha256))),
        card('Conditions', info.gates.map((g, i) => h('div', { class: ['cd-gate', g.ok ? 'ok' : 'no'] }, icon(g.ok ? 'check' : i < need ? 'x' : 'dot'), h('div', h('b', g.name), h('div', { class: 'small muted' }, g.detail + (i >= need && !g.ok ? ' (needed for submission)' : '')))))),
        card(`Wafer: ${info.wafer.sites.length} dies`, wafer(info.wafer)),
        card('In the package', h('dl', { class: 'kv' }, [['layout.gds', 'mask data, 1 nm grid'], ['circuit.cir', 'the chip as a SPICE netlist'], ['layers.lyp, layer_map.csv', 'layer colours for KLayout, layer numbers and polarity'], ['junctions.csv', 'size, critical current and expected resistance of every junction'], ['pads.csv', 'bond or bump list with signals'], ['wafer_map.csv, traveler.md', 'die positions and process steps'], ['reports/', 'rule checks, device analysis, release conditions'], ['sparameters/*.s2p', 'expected feedline response for the network analyser'], ['device_profile.json', 'predicted qubits for circuit simulators'], ['chip.sqc', 'the whole chip in one file, to open it here again'], ['design.json, process.json', 'everything needed to rebuild the layout'], ['manifest.json', 'stage and SHA-256 of each file']].flatMap(([a, b]) => [h('dt', { class: 'mono' }, a), h('dd', b)]))),
        card('Check a package', h('p', 'Confirms that no file changed since release and that the mask file follows from the design inside.'), checkForm())));
  }
  async function exportZip(e) {
    const b = e.currentTarget; b.disabled = true;
    try { await flush(); download(`${S.design.project_id}-${q.stage}.zip`, await api('export', { design: S.design, release: q }, { raw: true })); toast('Package exported', 'ok'); } catch (x) { toast(x.message, 'err', 7000); } b.disabled = false;
  }
  function checkForm() {
    const out = h('div', { style: 'margin-top:10px' }), f = h('input', { type: 'file', accept: '.zip', 'aria-label': 'Package file', onchange: async () => {
      if (!f.files[0]) return; mount(out, spinner());
      try { const r = await api('check-package', f.files[0]); mount(out, r.ok ? alertBox('ok', `${r.project}: ${r.files} files, stage ${r.stage}. All digests match and the layout rebuilds byte for byte.`) : alertBox('err', r.problems.map(p => h('div', p)))); } catch (x) { mount(out, alertBox('err', x.message)); }
    } });
    return [f, out];
  }
  load();
  return on(w => { if (w === 'results') { info = null; load(); } });
}
function wafer(w) {
  const R = w.diameter_mm / 2, svg = h('svg', { viewBox: `${-R - 2} ${-R - 2} ${2 * R + 4} ${2 * R + 4}`, style: 'width:100%;max-height:340px', role: 'img', 'aria-label': 'Wafer map' });
  svg.append(h('circle', { cx: 0, cy: 0, r: R, fill: 'var(--bg3)', stroke: 'var(--border-strong)', 'stroke-width': 0.6 }), h('circle', { cx: 0, cy: 0, r: w.usable_mm / 2, fill: 'none', stroke: 'var(--text3)', 'stroke-width': 0.3, 'stroke-dasharray': '2 2' }));
  const path = w.sites.map(([x, y]) => `M${x} ${-y}h${w.die_mm[0]}v${-w.die_mm[1]}h${-w.die_mm[0]}z`).join('');
  svg.append(h('path', { d: path, fill: 'var(--primary)', 'fill-opacity': 0.55 }));
  return h('div', svg, h('div', { class: 'small muted' }, `${w.diameter_mm} mm wafer, die ${w.die_mm.join(' × ')} mm, dicing street ${((w.step_mm[0] - w.die_mm[0]) * 1000).toFixed(0)} µm`));
}

// ── process ──
export function processPage(root) {
  const file = h('input', { type: 'file', accept: '.json', class: 'hidden', onchange: async () => {
    try { const r = await api('process', await file.files[0].text()); S.lib = await api('library'); toast(`Process ${r.id} revision ${r.revision} installed`, 'ok'); draw(); } catch (e) { toast(e.message, 'err', 7000); } file.value = '';
  } });
  const draw = () => {
    const p = S.design ? process() : S.lib.processes[0], use = S.design && S.lib.processes.length > 1;
    const s = p.stack, r = p.rules, kv = (rows) => h('dl', { class: 'kv' }, rows.flatMap(([k, v]) => [h('dt', k), h('dd', v)]));
    page(root, 'Process', p.name, [file, use ? pick(S.lib.processes.map(x => [x.id + '@' + x.revision, `${x.name} (rev. ${x.revision})`]), p.id + '@' + p.revision, v => { const [id, revision] = v.split('@'); edit(d => { d.process = { id, revision }; }); draw(); }) : null, btn('Export file', { icon: 'download', onClick: () => download(`${p.id}@${p.revision}.json`, JSON.stringify(p, null, 2), 'application/json') }), btn('Import process', { icon: 'upload', onClick: () => file.click() })], h('div', { class: 'page-scroll' },
      h('div', { style: 'margin-bottom:16px' }, alertBox(p.kind === 'synthetic' ? 'warn' : 'ok', h('b', p.kind === 'synthetic' ? 'Demonstration process' : `Authorized by ${p.authorization.foundry}, agreement ${p.authorization.agreement_reference}`), p.notes.map(n => h('div', { class: 'small' }, n)))),
      h('div', { class: 'cd-two' }, card('Materials', kv([['Substrate', `${s.substrate}, εr ${s.substrate_er}, ${s.substrate_thickness_um} µm`], ['Metal', `${s.metal}, ${s.metal_thickness_nm} nm, Tc ${s.metal_tc_k} K, λ ${s.metal_lambda0_nm} nm`], ['Junctions', `Jc ${s.jc_ua_um2} µA/µm², ${s.jj_cap_ff_um2} fF/µm², Tc ${s.jj_tc_k} K`], ['Resistance spread', pct(s.sigma_rn) + ' (one sigma)'], ['Surface loss at 10 µm gap', s.surface_loss_10um.toExponential(1)], ['Substrate loss tangent', s.substrate_tan_delta.toExponential(1)], ['Quasiparticle density', s.xqp.toExponential(1)], ['Flux noise', s.flux_noise_uphi0 + ' µΦ₀ at 1 Hz']])),
        card('Design rules', kv([['Metal width', `≥ ${r.min_metal_width} µm`], ['Etched gap', `≥ ${r.min_etch_width} µm`], ['Junction finger', `≥ ${r.min_jj_width * 1000} nm`], ['Junction contact', `≥ ${r.jj_contact_overlap} µm`], ['Die edge', `≥ ${r.edge_clearance} µm`], ['Airbridge span', `${r.bridge_span_min} to ${r.bridge_span_max} µm`], ['Airbridge pad', `≥ ${r.bridge_pad_min} µm`], ['Bend radius', `≥ ${r.min_bend_radius} µm`], ['Line without ground bridge', `≤ ${r.max_unbridged_cpw} µm`], ['Largest die', `${r.max_die_width / 1000} × ${r.max_die_height / 1000} mm`]])),
        card('Mask layers', table([{ label: 'Layer', render: l => h('span', h('i', { class: 'cd-swatch', style: `background:${l.color}` }), l.name) }, { label: 'Number', mono: true, render: l => `${l.layer}/${l.datatype}` }, { label: 'Drawn shapes', render: l => ({ dark: 'are removed', clear: 'remain', none: 'are notes only' })[l.polarity] || l.polarity }, { label: 'Mask', render: l => l.mask ? 'yes' : 'no' }], p.layers, { compact: true })),
        card('Steps', h('ol', { style: 'margin:0;padding-left:20px' }, p.steps.map(x => h('li', { style: 'margin-bottom:8px' }, h('b', x.name), h('div', { class: 'small muted' }, x.detail))))))));
  };
  draw();
}

// ── help ──
export function help(root) {
  page(root, 'Help', null, null, h('div', { class: 'page-scroll' }, markdown(`## Six steps to a chip
New here? The [tutorials](#/learn) walk through real chips, and [Examples](#/library) opens one with a click.

1. **New chip**: pick a lattice and the number of qubits, or an empty die.
2. **Designer**: drag components from the left. Drag from pin to pin to connect them. Select a qubit to add its readout, drive and flux lines with one click.
3. **Device physics**: check frequencies, lifetimes, couplings and the share of chips without frequency collisions.
4. **Checks**: fix anything red. A click on a finding shows it on the chip.
5. **Emulator**: run programs with the predicted noise, and change the temperature.
6. **Fabrication**: export the package with mask data and reports.

## More ways to build
- **From a program**: *New chip*, *Arrangement for my program*, paste OpenQASM. Qubits that interact often become neighbours.
- **Own shape**: double-click it in the Designer and choose a GDSII file. Lines that reach the edge of the drawing become pins.
- **Flip chip**: click the empty chip and switch it on. Bond pads must stay in the uncovered rim.
- **Circuit**: *Device physics*, tab *Circuit*, lists capacitances and junctions and writes a SPICE netlist.
- **Palace**: select a qubit, coupler, capacitor or own shape and press *Export for Palace* for a finite-element mesh.

## Mouse and keyboard
| Action | How |
|---|---|
| Move the view | right or middle button, or Space and drag |
| Zoom | wheel, + and - |
| Fit the chip | F |
| Select several | Shift+click, or drag a box |
| Rotate | R |
| Nudge | arrow keys, with Shift by 100 µm |
| Undo, redo | Ctrl+Z, Ctrl+Y |
| Copy, paste | Ctrl+C, Ctrl+V |
| Delete | Del |

## What the numbers mean
- **f01** follows from the target you set: the tool sizes the junction so that the drawn shape reaches it.
- **T1 and T2** combine the loss values in the process file with the coupling of the drawn lines. Replace the demonstration values with your own measurements.
- **2χ and κ**: readout is fast when the two are similar.
- **Collision-free chips** repeats the chip many times with random junction scatter.

## Limits
Results are quasi-static estimates. Box modes, chip packaging, crosstalk between distant lines and wave effects inside components need a full-wave solver before a real run. No demonstration process is approved by a foundry.`)));
}
