// Emulator, cooling and whole-machine pages.
import { h, mount, btn, field, select as pick, toggle, tabs, table, tag, alertBox, spinner, empty, debounce, download, fmtInt } from '/vendor/ui.js';
import { lineChart, barChart, blochSphere } from '/vendor/charts.js';
import { S, api, edit, eng, pct, kelvin, qubitCount } from '/state.js';
import { page, card, waiting, stat, live } from '/pages.js';
import { time } from '/designer.js';

const kv = (rows) => h('dl', { class: 'kv' }, rows.filter(Boolean).flatMap(([k, v]) => [h('dt', k), h('dd', v)]));
const num = (label, value, set, o = {}) => h('label', { class: 'cd-num', 'data-tip': o.help || null }, h('span', label), h('input', { class: 'input sm', type: 'number', step: 'any', min: o.min, max: o.max, value, 'aria-label': label, onchange: (e) => { const v = Number(e.target.value), ok = e.target.value !== '' && v >= (o.min ?? -Infinity) && v <= (o.max ?? Infinity); e.target.classList.toggle('bad', !ok); if (ok) set(v); } }), h('span', { class: 'cd-unit' }, o.unit || ''));
/** Slider on a logarithmic scale. */
function range(label, value, lo, hi, show, set) {
  const out = h('b', show(value)), at = (s) => Number((lo * (hi / lo) ** (s / 1000)).toPrecision(3));
  return h('div', { class: 'cd-range' }, h('span', label), out, h('input', { type: 'range', min: 0, max: 1000, 'aria-label': label, value: Math.round(1000 * Math.log(value / lo) / Math.log(hi / lo)), oninput: (e) => { out.textContent = show(at(e.target.value)); set(at(e.target.value)); } }));
}
/** Only the newest answer is drawn. A finished chip must not be asked about while it is still being rebuilt. */
function runner(box, call, draw) {
  let n = 0;
  return async () => {
    const me = ++n; box.style.opacity = 0.5; if (!box.firstChild) mount(box, spinner());
    try { const r = await call(); if (me === n) { mount(box, draw(r)); box.style.opacity = 1; } } catch (e) { if (me === n) { mount(box, alertBox('err', e.message)); box.style.opacity = 1; } }
  };
}
const csv = (name, head, rows) => btn('Data as CSV', { icon: 'download', sm: true, onClick: () => download(`${S.design.project_id}-${name}.csv`, [head, ...rows].map(r => r.map(v => /[",\n]/.test(String(v)) ? `"${String(v).replace(/"/g, '""')}"` : v).join(',')).join('\n') + '\n', 'text/csv') });

// ── emulator ──
const M = { tab: 'programs', program: 'bell', text: null, shots: 1000, seed: 1, qubits: '', t: null, on: { relaxation: true, dephasing: true, gates: true, readout: true, preparation: true }, kind: 't1', qubit: '', ctl: 'reset', ctlText: null, clock: 200 };
const SWITCH = { relaxation: ['Energy loss (T1)', 'The qubit falls to 0, or is heated to 1.'], dephasing: ['Phase noise (T2)', 'The qubit forgets the direction it points in around the axis.'], gates: ['Imperfect gates', 'Errors beyond what the gate time alone causes.'], readout: ['Readout mistakes', 'A 0 is reported as 1, or the other way round.'], preparation: ['Imperfect start', 'The qubit does not always begin in 0.'] };
const TABS = [['programs', 'Programs'], ['measure', 'Lab measurements'], ['warm', 'Temperature'], ['control', 'Controller'], ['light', 'Light'], ['film', 'Superconductor']];
const KINDS = [['rabi', 'Rabi: how far does a pulse turn it?'], ['t1', 'T1: how long does 1 survive?'], ['ramsey', 'Ramsey: how long does the phase last?'], ['echo', 'Echo: and with slow noise cancelled?'], ['rb', 'Randomized benchmarking: error per gate'], ['readout', 'Readout: how often is it wrong?'], ['ghz', 'GHZ: how many qubits stay entangled?']];
export function emulator(root, query) {
  M.t = null; if (query.get('tab')) M.tab = query.get('tab'); if (query.get('program')) { M.program = query.get('program'); M.text = null; }
  let sites = [];
  return live(() => {
    if (!S.analysis) return page(root, 'Emulator', null, null, waiting());
    const count = S.design.components.reduce((n, c) => n + qubitCount(c), 0), body = h('div', { class: 'page-scroll' });
    const show = () => mount(body, !count && ['programs', 'measure', 'warm', 'control'].includes(M.tab) ? empty('info', 'This chip has no qubits', 'Its parts make, guide or detect light. See the tab Light, or add a qubit in the Designer.', btn('Light', { onClick: () => { location.hash = '#/emulator?tab=light'; } })) : { programs, measure, warm, control, light, film }[M.tab]());
    page(root, 'Emulator', 'The chip as designed, with the noise its physics predicts', tag('Simulated', 'blue'), tabs(TABS, M.tab, t => { M.tab = t; show(); }), body);
    show();
    api('qubits', { design: S.design }).then(q => { sites = q; }).catch(() => {});
  }, ['results']);

  function heat(set) {
    const now = M.t ?? S.design.operating.stage_temperature_k;
    return range('Temperature of the finished chip', Math.max(0.005, Math.min(350, now)), 0.005, 350, kelvin, (t) => { M.t = t; set(); });
  }
  function programs() {
    const box = h('div'), p = S.lib.programs.find(x => x.id === M.program) || S.lib.programs[0];
    const single = S.design.components.reduce((n, c) => n + qubitCount(c), 0) === 1;
    if (single && (M.text === null || M.text === p.text)) M.text = 'qubit[1] q;\nbit[1] c;\n// this chip has a single qubit\nh q[0];\nc = measure q;\n';
    M.text ??= p.text;
    const run = runner(box, () => api('emulate', { design: S.design, temperature_k: M.t, job: { text: M.text, shots: M.shots, seed: M.seed, on: M.on, frames: true, qubits: M.qubits.split(/[\s,]+/).filter(Boolean) } }), result);
    const soon = debounce(run, 180), code = h('textarea', { class: 'input mono cd-code', spellcheck: 'false', 'aria-label': 'Program', oninput: (e) => { M.text = e.target.value; soon(); } }, M.text);
    const about = h('p', { class: 'small muted' }, p.about);
    run();
    return h('div', { class: 'cd-em' }, h('div', { class: 'col gap16' },
      card('Program', field('Example', pick(S.lib.programs.map(x => [x.id, x.name]), p.id, v => { const x = S.lib.programs.find(y => y.id === v); M.program = v; M.text = code.value = x.text; about.textContent = x.about; run(); })), about, code, h('div', { class: 'small muted', style: 'margin:6px 0 10px' }, 'OpenQASM. Up to 14 qubits; pairs that are not connected are joined with swaps.'),
        num('Runs', M.shots, v => { M.shots = Math.round(v); run(); }, { min: 1, max: 100000 }), num('Random seed', M.seed, v => { M.seed = Math.round(v); run(); }, { min: 0, max: 1e9 }),
        field('Qubits', h('input', { class: 'input mono', placeholder: 'best connected group', value: M.qubits, onchange: (e) => { M.qubits = e.target.value; run(); } }), sites.length ? `For example ${sites.slice(0, 2).map(s => s.name).join(', ')}` : 'Names, separated by commas')),
      card('Conditions', h('div', { class: 'col gap12' }, heat(soon), h('div', { class: 'cd-sw' }, Object.entries(SWITCH).flatMap(([k, [t, help]]) => [h('span', { 'data-tip': help }, t), toggle(M.on[k], v => { M.on[k] = v; run(); })]))))), box);
  }
  function result(r) {
    const o = r.outcome, ideal = Object.fromEntries(o.ideal || []), counts = Object.fromEntries(o.counts), keys = [...new Set([...Object.keys(ideal), ...Object.keys(counts)])].sort((a, b) => (counts[b] || 0) - (counts[a] || 0)).slice(0, 32).sort();
    const bars = keys.flatMap(k => [o.ideal && { label: k, value: ideal[k] || 0, color: 'var(--border-strong)', tip: `${k} without noise: ${pct(ideal[k] || 0)}` }, { label: o.ideal ? '' : k, value: (counts[k] || 0) / o.shots, tip: `${k} on this chip: ${counts[k] || 0} of ${o.shots}` }].filter(Boolean));
    const most = Math.max(...o.budget.map(b => b[1]), 1e-9), q = (i) => r.qubits[i].name, blind = r.qubits.filter(x => x.noise.readout_error > 0.45).map(x => x.name);
    return h('div', { class: 'col gap16' },
      card('Results', h('div', { class: 'cd-stats' }, stat('fidelity of the result', o.fidelity === null ? '–' : pct(o.fidelity)), stat('one run', eng(o.seconds, 's')), stat('one- and two-qubit gates', `${o.gates1} and ${o.gates2}`), stat('swaps added', r.swaps)), blind.length ? h('div', { class: 'cd-advice' }, `${blind.join(', ')} cannot be read: no readout resonator, or too warm. The result is random.`) : null,
        barChart(bars, { percent: true, height: 230, yLabel: 'Share of runs', rotate: keys[0].length > 3 }), h('div', { class: 'row small muted' }, h('span', { class: 'grow' }, o.ideal ? 'Grey: without noise. Blue: on this chip.' : 'This program decides while it runs, so there is no single noise-free answer to compare with.', counts && Object.keys(counts).length > 32 ? ' The 32 most frequent outcomes.' : ''), csv('results', ['outcome', 'count', 'ideal_probability'], keys.map(k => ["'" + k, counts[k] || 0, ideal[k] ?? ''])))),
      r.frames.length > 1 ? replay(r) : null,
      card('Where the errors come from', h('p', { class: 'small muted' }, 'Expected number of errors in one run.'), h('div', { class: 'cd-bars' }, o.budget.flatMap(([n, v]) => [h('span', n), h('div', { class: 'track' }, h('i', { style: `width:${100 * v / most}%` })), h('span', { class: 'cd-num-v' }, v.toPrecision(2))]))),
      card('Qubits used', table([{ label: 'In the program', render: x => 'q[' + x.i + ']' }, { label: 'On the chip', render: x => h('b', x.name) }, { label: 'T1', num: true, render: x => time(x.noise.t1) }, { label: 'T2', num: true, render: x => time(x.noise.t2) }, { label: 'Gate', num: true, render: x => `${eng(x.noise.gate1_s, 's')}, ${pct(x.noise.gate1_error, 3)}` }, { label: 'Readout', num: true, render: x => `${eng(x.noise.readout_s, 's')}, ${pct(x.noise.readout_error, 2)}` }, { label: 'Starts in 1', num: true, render: x => pct(x.noise.reset_error, 2) }], r.qubits.map((x, i) => ({ ...x, i })), { compact: true }),
        r.two_qubit_gates.length ? h('p', { class: 'small muted', style: 'margin-top:10px' }, 'Two-qubit gates: ' + r.two_qubit_gates.slice(0, 12).map(([a, b, p]) => `${q(a)}–${q(b)} ${eng(p.seconds, 's')}, error ${pct(p.error, 2)}`).join('; ')) : null));
  }
  function replay(r) {
    const f = r.frames, show = Math.min(6, r.qubits.length), box = h('div', { class: 'cd-blochs' }), what = h('span', { class: 'mono small' }); let timer = null;
    const slide = h('input', { type: 'range', min: 0, max: f.length - 1, value: f.length - 1, style: 'flex:1;accent-color:var(--primary)', 'aria-label': 'Step', oninput: () => { stop(); draw(); } });
    const len = (i) => Math.hypot(...f[slide.value].bloch[i]);
    const draw = () => { const x = f[slide.value]; what.textContent = `${eng(x.time_s, 's')}  ${x.what}`; mount(box, r.qubits.slice(0, show).map((q, i) => h('div', { style: 'text-align:center' }, blochSphere({ x: x.bloch[i][0], y: x.bloch[i][1], z: x.bloch[i][2] }, { size: 150, label: q.name }), h('div', { class: 'small muted' }, `length ${len(i).toFixed(2)}, ideal ${Math.hypot(...x.ideal[i]).toFixed(2)}`)))); };
    const stop = () => { clearInterval(timer); timer = null; };
    const play = btn('Play', { icon: 'play', sm: true, onClick: () => { stop(); slide.value = 0; draw(); timer = setInterval(() => { if (!slide.isConnected || Number(slide.value) >= f.length - 1) return stop(); slide.value = Number(slide.value) + 1; draw(); }, 700); } });
    draw();
    return card('Step by step', h('div', { class: 'row', style: 'margin-bottom:8px' }, play, slide, what), box, h('div', { class: 'small muted' }, 'A full-length arrow is a pure state. It shrinks when noise acts, and also when a qubit becomes entangled with another: compare with the ideal length.'));
  }

  function measure() {
    const box = h('div'), run = runner(box, () => api('experiment', { design: S.design, temperature_k: M.t, kind: M.kind, qubit: M.qubit, shots: 1000, seed: M.seed }), c => {
      const [s, u] = c.x_unit === 's' ? [[1, 's'], [1e3, 'ms'], [1e6, 'µs'], [1e9, 'ns']].find(k => Math.max(...c.x) * k[0] >= 1) || [1e9, 'ns'] : [1, c.x_unit];
      return card(KINDS.find(k => k[0] === c.kind)[1], lineChart([{ name: 'Measured', points: c.x.map((x, i) => ({ x: x * s, y: c.y[i] })) }, c.fit.length ? { name: 'Fit', points: c.x.map((x, i) => ({ x: x * s, y: c.fit[i] })), dash: '5 4' } : null].filter(Boolean), { width: 760, height: 280, xLabel: c.x_label + (u ? ` (${u})` : ''), yLabel: c.y_label }),
        table([{ label: 'Result', key: 'label' }, { label: 'Measured', num: true, render: f => show(f.measured, f.unit) }, { label: 'Predicted from the design', num: true, render: f => show(f.predicted, f.unit) }], c.found, { compact: true }), h('div', { class: 'row small muted', style: 'margin-top:8px' }, h('span', { class: 'grow' }, 'On ' + c.qubits.join(', ') + ', 1000 runs per point. The difference between the columns is the scatter you would see in the lab.'), csv(c.kind, [c.x_label + ' (' + c.x_unit + ')', c.y_label], c.x.map((x, i) => [x, c.y[i]]))));
    });
    const show = (v, u) => u === 's' ? time(v) : u ? eng(v, u) : v < 0.2 ? pct(v, 3) : Number(v.toPrecision(4));
    run();
    return h('div', { class: 'cd-em' }, card('Measurement', h('div', { class: 'col gap12' }, field('Kind', pick(KINDS, M.kind, v => { M.kind = v; run(); })), field('Qubit', h('input', { class: 'input mono', value: M.qubit, placeholder: 'the best one', onchange: (e) => { M.qubit = e.target.value.trim(); run(); } }), sites.length ? `${sites.length} on this chip, from ${sites[0].name} to ${sites.at(-1).name}` : null), heat(debounce(run, 180)), h('p', { class: 'small muted' }, 'These are the measurements every lab does first on a new chip. They run on the emulated noise, so you can see whether the noise you put in is the noise you get out.'))), box);
  }
  function warm() {
    const box = h('div'); runner(box, () => api('warm', { design: S.design }), w => {
      const ok = w.filter(x => x.works), pts = (k, f = 1) => ok.filter(x => x[k] !== null && x[k] > 0).map(x => ({ x: x.temperature_k, y: x[k] * f })), o = { width: 460, height: 230, xLog: true, xLabel: 'Temperature (K)' };
      const bell = ok.filter(x => x.bell !== null), best = bell.length ? Math.max(...bell.map(x => x.bell)) : 0, edge = bell.filter(x => x.bell > best - 0.05).at(-1);
      return [edge ? h('p', `The entangled pair stays within 5 points of its best quality up to about ${kelvin(edge.temperature_k)}.`) : null, h('div', { class: 'cd-two' },
        bell.length ? card('Quality of an entangled pair', lineChart([{ name: 'Fidelity', points: pts('bell') }], { ...o, yLabel: 'Fidelity', yMin: 0.4, yMax: 1 })) : null,
        card('Lifetimes', lineChart([{ name: 'T1', points: pts('t1_s') }, { name: 'T2', points: pts('t2_s') }], { ...o, yLog: true, yLabel: 'Seconds' })),
        card('Excited at rest', lineChart([{ name: 'Population of 1', points: pts('excited') }], { ...o, yLabel: 'Share', yMin: 0 })), card('Readout error', lineChart([{ name: 'Error', points: pts('readout_error') }], { ...o, yLabel: 'Share', yMin: 0 }))),
        w.length > ok.length ? h('p', { class: 'muted' }, `Above ${kelvin(ok.at(-1).temperature_k)} the superconductor is too close to its critical temperature to work.`) : null, csv('temperature', ['temperature_k', 't1_s', 't2_s', 'excited', 'readout_error', 'bell_fidelity'], w.map(x => [x.temperature_k, x.t1_s, x.t2_s, x.excited, x.readout_error, x.bell ?? '']))];
    })();
    return h('div', { class: 'col gap16' }, h('p', { class: 'muted', style: 'max-width:74ch;margin:0' }, 'The finished chip is warmed step by step. Nothing else changes: the junctions and shapes stay as they were made.'), box);
  }
  function control() {
    const box = h('div'), p = S.lib.controller.find(x => x.id === M.ctl), chip = S.design.components.find(c => c.kind === 'control_cpu'); M.ctlText ??= p.text;
    const run = runner(box, () => api('control', { design: S.design, temperature_k: M.t, text: M.ctlText, shots: 500, seed: M.seed, clock_hz: chip ? null : M.clock * 1e6 }), r => {
      const end = Math.max(...r.trace.map(e => e.start_s + e.seconds), 1e-12), color = (w) => /meas/.test(w) ? 'var(--series2)' : /wait/.test(w) ? 'var(--gray)' : 'var(--primary)';
      return h('div', { class: 'col gap16' }, card('Result', h('div', { class: 'cd-stats' }, stat('average time', eng(r.average_s, 's')), stat('instructions in the first run', fmtInt(r.instructions)), stat('answer to new pulse', eng(r.reaction_s, 's'))),
        barChart([...r.results].sort((x, y) => x[0] - y[0]).slice(0, 24).map(([v, n]) => ({ label: String(v), value: n / r.shots, tip: `${v}: ${n} of ${r.shots}` })), { percent: true, height: 200, yLabel: 'Share of runs' }), h('div', { class: 'small muted' }, 'Value left in register a0 at the end.')),
      card('What reached the qubits in the first run', r.trace.length ? [h('div', { class: 'cd-bars' }, r.trace.slice(0, 40).flatMap(e => [h('span', { class: 'mono' }, e.what), h('div', { class: 'track' }, h('i', { style: `margin-left:${100 * e.start_s / end}%;width:${Math.max(0.6, 100 * e.seconds / end)}%;background:${color(e.what)}` })), h('span', { class: 'cd-num-v' }, eng(e.start_s, 's'))])), h('div', { class: 'small muted', style: 'margin-top:8px' }, 'Start time on the right. Gaps are the processor thinking.')] : 'No quantum instruction was executed.'));
    });
    const code = h('textarea', { class: 'input mono cd-code', style: 'min-height:320px', spellcheck: 'false', 'aria-label': 'Controller program', oninput: debounce((e) => { M.ctlText = e.target.value; run(); }, 300) }, M.ctlText), about = h('p', { class: 'small muted' }, p.about);
    run();
    return h('div', { class: 'cd-em' }, card('RISC-V program', field('Example', pick(S.lib.controller.map(x => [x.id, x.name]), M.ctl, v => { const x = S.lib.controller.find(y => y.id === v); M.ctl = v; M.ctlText = code.value = x.text; about.textContent = x.about; run(); })), about, code,
      h('p', { class: 'small muted' }, 'RV32I with multiplication, plus q.x, q.y, q.z, q.h, q.sx, q.cx, q.cz, q.reset, q.meas, q.wait and q.time.'),
      chip ? h('p', { class: 'small' }, `Runs at the ${S.analysis.devices.find(x => x.id === chip.id) ? eng((chip.params.clock_mhz ?? 200) * 1e6, 'Hz') : ''} clock of ${chip.id}.`) : num('Clock', M.clock, v => { M.clock = v; run(); }, { min: 0.1, max: 10000, unit: 'MHz', help: 'This chip has no controller of its own; the clock is that of an imagined one.' }), heat(debounce(run, 180))), box);
  }
  function light() {
    const box = h('div'); runner(box, () => api('optics', { design: S.design }), o => {
      if (!o) return card('No light on this chip', h('p', 'Place a quantum LED, a pair source or a colour centre, and lead a waveguide from it to a detector or grating coupler. The quantum LED under Examples shows how.'));
      let left = 1; const steps = o.path.map(([n, e]) => { left *= e; return { n, e, left }; });
      return h('div', { class: 'cd-two' }, card(`Photons from ${o.source}`, h('div', { class: 'cd-stats' }, stat('photons counted', eng(o.clicks_per_s, '', 3) + ' per second'), stat('arrive per pulse', pct(o.efficiency)), stat('two photons look alike', pct(o.visibility))), table([{ label: 'On the way', key: 'n' }, { label: 'Passes', num: true, render: s => pct(s.e) }, { label: 'Left', num: true, render: s => pct(s.left) }], steps, { compact: true })),
        card('Two photons on a beam splitter', lineChart([{ name: 'Coincidences', points: o.delay_s.map((x, i) => ({ x: x * 1e9, y: o.coincidence[i] })) }], { width: 460, height: 220, xLabel: 'Delay between them (ns)', yLabel: 'Leave on different sides', yMin: 0, yMax: 0.55 }), h('p', { class: 'small muted' }, 'Equal photons always leave together, so the dip reaches zero for a perfect source (Hong, Ou and Mandel).')),
        card('Several photons at once', lineChart([{ name: 'Rate', points: o.multiphoton.map((y, i) => ({ x: i + 1, y })) }], { width: 460, height: 220, yLog: true, xLabel: 'Photons that must arrive together', yLabel: 'Per second' }), h('p', { class: 'small muted' }, 'Every loss counts once per photon. This is why photonic quantum computers fight for each tenth of a decibel.')));
    })();
    return box;
  }
  function film() {
    const s = { m: S.lib.materials.find(x => x.id === 'nb'), thickness_nm: 150, f: 6 }, box = h('div');
    const inputs = h('div'), run = runner(box, () => api('superconductor', { tc_k: s.tc, lambda_nm: s.lambda, thickness_nm: s.thickness_nm, field_t: s.b, er: 11.45, f_hz: s.f * 1e9 }), r => {
      const of = (k, f = 1) => r.temperature_k.map((x, i) => ({ x, y: r[k][i] * f })).filter(p => Number.isFinite(p.y)), o = { width: 460, height: 220, xLabel: 'Temperature (K)' }, w = r.quality.findIndex(q => q < 1e6);
      return [h('p', w < 0 ? 'Losses in the film stay small at every temperature shown.' : `Above ${kelvin(r.temperature_k[w])} heat alone holds a resonator at ${s.f} GHz below a quality factor of one million.`), h('div', { class: 'cd-two' }, card('Resonator quality from heat alone', lineChart([{ name: 'Q', points: of('quality') }], { ...o, yLog: true, yLabel: 'Q' })), card('Resonator frequency', lineChart([{ name: 'Shift', points: of('frequency_shift', 100) }], { ...o, yLabel: 'Shift (%)' })),
        card('Energy gap', lineChart([{ name: 'Gap', points: of('gap_ev', 1000) }], { ...o, yLabel: 'meV', yMin: 0 })), card('Broken electron pairs', lineChart([{ name: 'Share', points: of('broken_pairs').filter(p => p.y > 1e-15 && p.y <= 1) }], { ...o, yLog: true, yLabel: 'Share' })),
        card('Magnetic field it survives', lineChart([{ name: 'Field', points: of('field_t') }], { ...o, yLabel: 'Tesla', yMin: 0 })))];
    });
    const load = () => { Object.assign(s, { tc: s.m.tc_k, lambda: s.m.lambda_nm, b: s.m.field_t }); fill(); run(); };
    const fill = () => mount(inputs, h('p', { class: 'small muted' }, s.m.used_for), num('Critical temperature', s.tc, v => { s.tc = v; run(); }, { min: 0.1, max: 150, unit: 'K' }), num('Penetration depth', s.lambda, v => { s.lambda = v; run(); }, { min: 5, max: 5000, unit: 'nm' }), num('Critical field at 0 K', s.b, v => { s.b = v; run(); }, { min: 0, max: 100, unit: 'T' }), num('Thickness', s.thickness_nm, v => { s.thickness_nm = v; run(); }, { min: 5, max: 5000, unit: 'nm' }), num('Resonator', s.f, v => { s.f = v; run(); }, { min: 0.1, max: 100, unit: 'GHz' }));
    load();
    return h('div', { class: 'cd-em' }, card('Film', field('Material', pick(S.lib.materials.map(m => [m.id, m.name]), s.m.id, v => { s.m = S.lib.materials.find(m => m.id === v); load(); })), inputs, h('p', { class: 'small muted' }, 'Typical thin films on silicon. Films of the same metal differ by tens of percent, so measure your own.')), box);
  }
}

// ── cooling ──
const cool = { tab: 'method', mass: 10 };
export function cooling(root) {
  return live(() => {
    const a = S.analysis; if (!a) return page(root, 'Cooling', null, null, waiting());
    const c = a.cooling, body = h('div', { class: 'page-scroll' }), show = () => mount(body, { method, wiring, down }[cool.tab](a, c));
    page(root, 'Cooling', 'How to reach the working temperature, and what the chip adds to it', tag('Estimate', 'orange'), tabs([['method', 'Method'], ['wiring', 'Wiring and stages'], ['down', 'Cool-down']], cool.tab, t => { cool.tab = t; show(); }), body);
    show();
  });
  function method(a, c) {
    const hybrid = S.design.technology === 'hybrid', best = c.methods.find(m => m.id === c.choice);
    const later = debounce(t => edit(d => { d.operating.stage_temperature_k = t; }, 'temperature'), 400);
    return h('div', { class: 'col gap16' }, h('div', { class: 'cd-two' }, card('Working temperature', range('Used in every calculation', c.temperature_k, 0.005, hybrid ? 350 : 1, kelvin, later), h('p', { class: 'small muted' }, 'This changes the design. To see how a finished chip reacts to heat, use Emulator, Temperature.')),
      card(best ? best.name : 'Nothing standard removes this heat', h('div', { class: 'cd-stats' }, stat('made on the chip', eng(c.chip_heat_w, 'W')), best && stat('removed at ' + kelvin(c.temperature_k), eng(best.power_w, 'W'))), h('p', { class: 'small muted' }, best ? best.how + '. ' + best.note : 'Move the controllers to a warmer stage, lower their clock, or work at a higher temperature.'))),
      h('div', { class: 'card' }, table([{ label: '', width: '32px', render: m => h('span', { class: m.ok ? 'status-ok' : 'muted' }, m.ok ? '✓' : '–') }, { label: 'Method', render: m => h('b', m.name) }, { label: 'How it cools', key: 'how' }, { label: 'Coldest', num: true, render: m => kelvin(m.base_k) }, { label: 'Removes at ' + kelvin(c.temperature_k), num: true, render: m => m.power_w ? eng(m.power_w, 'W') : '–' }, { label: 'Good to know', key: 'note' }], c.methods, { compact: true })));
  }
  function wiring(a) {
    const c = a.cryostat;
    if (!c.drive_lines && !c.flux_lines && !c.readout_pairs) return card('No microwave lines', 'This chip has no drive, flux or readout line from room temperature, so there is no wiring heat to count.');
    return [h('div', { class: 'cd-two', style: 'margin-bottom:20px' }, card('Lines from room temperature', h('div', { class: 'row gap16' }, stat('drive', c.drive_lines), stat('flux', c.flux_lines), stat('readout in and out', c.readout_pairs * 2))), card('Coldest plate with this wiring', stat('reference refrigerator', kelvin(c.mixing_chamber_k)), h('p', { class: 'small muted' }, 'Attenuated lines still leave the qubits warmer than the plate: see “excited at rest” under Device physics.'))),
      card(c.fits ? 'Every stage can remove its heat' : 'At least one stage is overloaded', stages(c.stages)), h('p', { class: 'small muted', style: 'margin-top:12px' }, 'Stage powers, line loads and attenuation (0, 20, 0, 20, 20 dB) are those measured by Krinner et al. (2019) on a commercial refrigerator with 50 qubits’ worth of wiring. Your refrigerator will differ.')];
  }
  function down(a, c) {
    const box = h('div'), run = runner(box, () => api('cooldown', { target_k: Math.max(0.007, Math.min(300, c.temperature_k)), mass_kg: cool.mass, heat_w: Math.min(1000, c.chip_heat_w) }), r => {
      const k = r.curve, end = k.time_s.at(-1);
      return card(k.reached ? `Cold after ${(end / 3600).toFixed(1)} hours` : `It settles at ${kelvin(k.end_k)} and does not get colder`, lineChart([{ name: 'Plate', points: k.time_s.map((t, i) => ({ x: t / 3600, y: k.temperature_k[i] })) }], { width: 760, height: 300, yLog: true, xLabel: 'Hours', yLabel: 'Temperature (K)' }), h('p', { class: 'small muted' }, 'Copper of the given mass, cooled by a pulse tube (0.36 W per kelvin, at most 40 W) and below 4 K by a dilution unit. The heat a metal holds falls steeply when it gets cold, so the last kelvins go fast. Real refrigerators also wait for gas handling and thermal contacts, often overnight.'));
    });
    run();
    return h('div', { class: 'cd-em' }, card('What is cooled', range('Copper, sample holder and shields', cool.mass, 0.1, 1000, m => m + ' kg', debounce(m => { cool.mass = m; run(); }, 150)), h('p', { class: 'small muted' }, `Goal: ${kelvin(c.temperature_k)}. Heat from the chip: ${eng(c.chip_heat_w, 'W')}.`)), box);
  }
}
const stages = (l) => table([{ label: 'Stage', render: s => h('b', s.name) }, { label: 'Temperature', num: true, render: s => eng(s.temperature, 'K') }, { label: 'Cooling power', num: true, render: s => eng(s.cooling_w, 'W') }, { label: 'Conducted heat', num: true, render: s => eng(s.passive_w, 'W') }, { label: 'Signals and amplifiers', num: true, render: s => eng(s.active_w, 'W') }, { label: 'Used', width: '26%', render: s => h('div', { class: 'cd-bars', style: 'grid-template-columns:1fr 60px' }, h('div', { class: 'track' }, h('i', { class: s.used > 1 ? 'over' : '', style: `width:${Math.min(100, s.used * 100)}%` })), h('span', { class: 'cd-num-v' }, s.used > 10 ? s.used.toFixed(0) + ' ×' : pct(s.used))) }], l);

// ── whole machine ──
export function system(root) {
  return live(() => {
    if (!S.analysis) return page(root, 'Whole machine', null, null, waiting());
    const p = S.design.system, s = S.analysis.scale, set = (k) => (v) => edit(d => { d.system[k] = v; }, 'system' + k);
    if (!p || !s) return page(root, 'Whole machine', 'Many copies of this chip, working as one computer', null, h('div', { class: 'page-scroll' }, card('Plan a machine', h('p', { style: 'max-width:70ch' }, 'Say how many physical qubits the machine should have. The program works out how many chips, lines and refrigerators that takes, and how many error-corrected qubits you get out of it.'),
      btn('Start a plan', { kind: 'primary', icon: 'plus', onClick: () => edit(d => { d.system = { physical_qubits: 100000, wiring: 'multiplexed', gate_error: 0.001, logical_error: 1e-10 }; }) }))));
    page(root, 'Whole machine', `${fmtInt(s.physical_qubits)} qubits made of ${fmtInt(s.chips)} chips like this one`, [tag('Estimate', 'orange'), btn('Remove plan', { icon: 'trash', onClick: () => edit(d => { delete d.system; }) })], h('div', { class: 'page-scroll' }, h('div', { class: 'cd-em' },
      card('Plan', num('Physical qubits', p.physical_qubits, v => set('physical_qubits')(Math.round(v)), { min: 1, max: 1e8 }), num('Two-qubit gate error', p.gate_error, set('gate_error'), { min: 1e-7, max: 0.49, help: 'Error correction needs this well below 1 %.' }), num('Wanted logical error', p.logical_error, set('logical_error'), { min: 1e-29, max: 0.49, help: 'Per logical qubit and round of error correction.' }),
        field('Wiring', pick([['direct', 'Every line from room temperature'], ['multiplexed', 'Several signals share a line'], ['cryo_cmos', 'Control chips inside the refrigerator']], p.wiring, set('wiring'))), h('div', { style: 'margin-top:10px' }, s.notes.map(n => h('div', { class: 'cd-advice', style: 'margin-bottom:8px' }, n)))),
      h('div', { class: 'col gap16' }, card('What it takes', h('div', { class: 'cd-stats' }, stat('chips', fmtInt(s.chips)), s.wafers ? stat('wafers', fmtInt(s.wafers)) : null, stat('refrigerators', fmtInt(s.refrigerators)), stat('lines to room temperature', fmtInt(s.lines_to_room)), stat('lines per qubit on the chip', Number(s.lines_per_qubit.toFixed(2))), s.controller_power_w ? stat('cold controllers', eng(s.controller_power_w, 'W')) : null)),
        card('What you get', s.logical_qubits ? [h('div', { class: 'cd-stats' }, stat('error-corrected qubits', fmtInt(s.logical_qubits)), stat('physical qubits for each', fmtInt(s.qubits_per_logical)), stat('surface code distance', s.code_distance), stat('error per round', s.logical_error.toExponential(1)), stat('measurement data', eng(s.syndrome_bits_per_s, 'bit/s'))), codeChart(p)] : 'With this gate error, adding qubits makes the logical qubits worse. Gates must first get below the threshold of about 1 %.'),
        card('Heat, all refrigerators together', stages(s.stages), h('p', { class: 'small muted' }, 'Compared with one reference refrigerator. “12 ×” means that the heat of the whole machine is twelve times what one can remove at that stage.'))))));
  }, ['results']);
}
/** Logical error against size of the code, with the usual 0.1 (p / 1 %)^((d + 1) / 2). */
function codeChart(p) {
  const line = (e, name) => ({ name, points: Array.from({ length: 15 }, (_, i) => 3 + 2 * i).map(d => ({ x: d, y: 0.1 * (e / 0.01) ** ((d + 1) / 2) })) });
  return h('div', lineChart([line(p.gate_error, 'Your gates'), line(p.gate_error / 2, 'Half the error'), line(Math.min(0.0099, p.gate_error * 2), 'Twice the error')], { width: 620, height: 230, yLog: true, xLabel: 'Code distance', yLabel: 'Logical error per round' }), h('p', { class: 'small muted' }, 'A code of distance d uses 2d² − 1 qubits and survives (d − 1) / 2 errors at once.'));
}
