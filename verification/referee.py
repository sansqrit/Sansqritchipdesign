"""Second opinions on a release package and on the physics, from programs that share no code with this project.

  python verification/referee.py package.zip reference.json

klayout, gdstk: mask file, rule checks, connectivity.   scqubits, qutip: qubit spectrum, dispersive shift, ZZ, pulse.
"""
import csv, io, json, sys, tempfile, os, zipfile
import numpy as np, klayout.db as kdb, gdstk, scqubits as scq, qutip as qt

ok = True
def show(what, ours, theirs, tol, unit=""):
    global ok
    err = abs(ours - theirs) / max(abs(theirs), 1e-30) if tol < 1 and theirs else abs(ours - theirs)
    good = err <= tol; ok &= bool(good)
    print(f"{'ok  ' if good else 'FAIL'} {what:<52} tool {ours:<12.6g} other {theirs:<12.6g} {unit} diff {err:.2e} (limit {tol:g})")

z = zipfile.ZipFile(sys.argv[1]); ref = json.load(open(sys.argv[2], encoding="utf-8-sig"))
layers = list(csv.DictReader(io.StringIO(z.read("layer_map.csv").decode())))
rules = json.loads(z.read("process.json"))["rules"]
rep = json.loads(z.read("reports/rules_and_connections.json")); ana = json.loads(z.read("reports/device_analysis.json"))
tmp = tempfile.mkdtemp(); path = os.path.join(tmp, "layout.gds"); open(path, "wb").write(z.read("layout.gds"))

print("— mask file —")
ly = kdb.Layout(); ly.read(path); top = ly.top_cell(); lib = gdstk.read_gds(path); gt = lib.top_level()[0]
assert ly.dbu == 0.001 and len(ly.top_cells()) == 1
R = {}
for l in layers:
    k = (int(l["layer"]), int(l["datatype"]))
    R[l["purpose"]] = kdb.Region(top.begin_shapes_rec(ly.layer(*k)))
    polys = gt.get_polygons(layer=k[0], datatype=k[1])
    if polys and l["purpose"] != "label":
        a = sum(p.area() for p in gdstk.boolean(polys, [], "or", layer=1, precision=1e-4)) if len(polys) < 4000 else sum(p.area() for p in polys)
        show(f"area of {l['name']} (KLayout / gdstk), um2", R[l["purpose"]].merged().area() * 1e-6, a, 1e-5)
die = R["die"]; etch = R["base_etch"].merged(); um = lambda v: int(round(v * 1000))
show("etched fraction", rep["etched_fraction"], etch.area() / die.area(), 1e-5)

print("— rules in KLayout —")
proj = dict(metrics=kdb.Region.Projection)
# tolerance: facing chords of a drawn arc are up to 6 nm closer than the design value
w = lambda reg, v: reg.width_check(um(v) - 6, False, kdb.Region.Projection, 60).count()
s = lambda reg, v: reg.space_check(um(v) - 6, False, kdb.Region.Projection, 60).count()
show("etched gap below limit", 0, w(etch, rules["min_etch_width"]), 0)
show("metal below limit", 0, s(etch, rules["min_metal_width"]), 0)
print("     (same checks with limits of 7 um, which the lines do violate:", w(etch, 7), "and", s(etch, 7), "hits)")
c = um(rules["edge_clearance"])
show("shapes too close to the die edge", 0, (sum((R[k] for k in ("base_etch", "jj_bottom", "jj_top", "bridge_pad", "bridge_span", "bump_pad")), kdb.Region()) - die.sized(-c)).count(), 0)

print("— connectivity in KLayout —")
l2n = kdb.LayoutToNetlist(top.name, ly.dbu)
metal = die - etch - R["lvs_cut"]; pad = R["bridge_pad"].merged(); span = R["bridge_span"].merged()
for r, n in ((metal, "metal"), (pad, "pad"), (span, "span")): l2n.register(r, n)
l2n.connect(metal); l2n.connect(pad); l2n.connect(span); l2n.connect(metal, pad); l2n.connect(pad, span)
l2n.extract_netlist()
nets = [n for n in l2n.netlist().circuit_by_name(top.name).each_net()]
show("nets, ground included", rep["nets"] + 1, len(nets), 0)
at = lambda x, y: l2n.probe_net(metal, kdb.DPoint(x, y))
gnd = max(nets, key=lambda n: l2n.shapes_of_net(n, metal, True).area())
pads = list(csv.DictReader(io.StringIO(z.read("pads.csv").decode())))
ids = [at(float(p["x_um"]), float(p["y_um"])) for p in pads]
signals = {}
for p, n in zip(pads, ids): signals.setdefault(n.cluster_id, []).append(p["pad"])
show("pads shorted to ground", 0, sum(n.cluster_id == gnd.cluster_id for n in ids), 0)
feeds = sum(p["signal"] == "readout" for p in pads) // 2
show("separate signals at the pads", len(pads) - feeds, len(signals), 0)

print("— qubits in scqubits —")
worst = {}
for q in ana["qubits"]:
    t = scq.Transmon(EJ=q["ej_hz"] / 1e9, EC=q["ec_hz"] / 1e9, ng=0.25, ncut=30, truncated_dim=6)
    e = t.eigenvals(6); worst.setdefault("f01", []).append((q["f01_hz"] / 1e9, e[1] - e[0])); worst.setdefault("anharmonicity", []).append((q["alpha_hz"] / 1e9, e[2] - 2 * e[1] + e[0]))
    if q["readout"]:
        # full two-mode diagonalisation with the same g between lowest levels
        r = q["readout"]; n = np.abs(t.matrixelement_table("n_operator", evals_count=6)); n = n / n[0, 1]
        N = 8; a = qt.destroy(N); H = qt.tensor(qt.Qobj(np.diag(e - e[0])), qt.qeye(N)) + r["f_hz"] / 1e9 * qt.tensor(qt.qeye(6), a.dag() * a) + r["g_hz"] / 1e9 * qt.tensor(qt.Qobj(n), a + a.dag())
        ev, st = H.eigenstates()
        def lev(i, k): return ev[int(np.argmax([abs(v.full()[i * N + k, 0]) for v in st]))]
        worst.setdefault("2 chi", []).append((r["two_chi_hz"] / 1e6, ((lev(1, 1) - lev(1, 0)) - (lev(0, 1) - lev(0, 0))) * 1e3))
        if q is ana["qubits"][0]: print(f"     reference case: EJ {q['ej_hz']:.6e} EC {q['ec_hz']:.6e} g {r['g_hz']:.6e} fr {r['f_hz']:.6e} exact 2 chi {worst['2 chi'][0][1]:.4f} MHz")
for k, tol in (("f01", 1e-6), ("anharmonicity", 1e-5), ("2 chi", 0.05)):
    if k in worst:
        a, b = max(worst[k], key=lambda x: abs(x[0] / x[1] - 1)); show(f"worst {k} of {len(worst[k])} qubits", a, b, tol, "MHz" if k == "2 chi" else "GHz")

print("— two-qubit ZZ and pulse in QuTiP —")
a = qt.destroy(8); I = qt.qeye(8); duff = lambda f, al: f * a.dag() * a + al / 2 * a.dag() ** 2 * a ** 2
x = 1j * (a.dag() - a)
H = qt.tensor(duff(5.0, -.25), I) + qt.tensor(I, duff(5.06, -.26)) + 2.5e-3 * qt.tensor(x, x)
ev, st = H.eigenstates(); lev = lambda i, k: ev[int(np.argmax([abs(v.full()[i * 8 + k, 0]) for v in st]))]
show("ZZ, kHz", ref["zz_hz"] / 1e3, (lev(1, 1) - lev(1, 0) - lev(0, 1) + lev(0, 0)) * 1e6, 0.01)
T, al, det = 20e-9, 2 * np.pi * -250e6, 2 * np.pi * 2e6; sg = T / 4; edge = np.exp(-2)
env = lambda t: (np.exp(-.5 * ((t - T / 2) / sg) ** 2) - edge) / (1 - edge)
denv = lambda t: -(t - T / 2) / sg ** 2 * np.exp(-.5 * ((t - T / 2) / sg) ** 2) / (1 - edge)
ts = np.array(ref["pulse"]["t"]); fine = np.linspace(0, T, 20001); amp = np.pi / np.trapezoid(env(fine), fine)
b = qt.destroy(4); n = b.dag() * b; t1, t2, nth = 5e-6, 4e-6, .02
u = 1e-9  # work in ns so that the integrator sees numbers near one
H = [(-det * n + al / 2 * b.dag() ** 2 * b ** 2) * u, [(b + b.dag()) / 2, lambda t: u * amp * env(t * u)], [1j * (b.dag() - b) / 2, lambda t: -u * amp * denv(t * u) / al]]
g = 1 / t2 - .5 / t1
c_ops = [np.sqrt(u * (nth + 1) / t1 / (1 + 2 * nth)) * b, np.sqrt(u * nth / t1 / (1 + 2 * nth)) * b.dag(), np.sqrt(2 * u * g) * n]
r = qt.mesolve(H, qt.Qobj(np.diag([.99, .01, 0, 0])), ts / u, c_ops, options=dict(atol=1e-11, rtol=1e-9, max_step=.05, store_states=True))
P = np.array([np.real(np.diag(s.full())) for s in r.states]); D = np.abs(P - np.array(ref["pulse"]["p"])).max()
show("largest population difference during a pi pulse", D, 0.0, 1e-4)
print("ALL AGREE" if ok else "DISAGREEMENT"); sys.exit(not ok)
