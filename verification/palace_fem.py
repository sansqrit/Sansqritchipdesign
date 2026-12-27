"""Independent check of the capacitances and of the Palace export.

Reads the exported mesh and configuration exactly as Palace would, solves the electrostatic problem with trilinear finite
elements written here (numpy and scipy only), and compares with the matrix of the built-in solver.

    python verification/palace_fem.py PROGRAM DESIGN.sqc PART [CELL_UM]

Two meshes, one with half the cell size, remove the first-order error at the metal edges.
"""
import io, json, subprocess, sys, tempfile, zipfile
from pathlib import Path
import numpy as np
import scipy.sparse as sp
import scipy.sparse.linalg as la

E0 = 8.8541878128e-12


def solve(archive, part):
    z = zipfile.ZipFile(archive)
    conf = json.loads(z.read(part + ".json"))
    lines = z.read(conf["Model"]["Mesh"]).decode().split("\n")
    at = lines.index("$Nodes")
    n = int(lines[at + 1])
    xyz = np.loadtxt(io.StringIO("\n".join(lines[at + 2:at + 2 + n])), usecols=(1, 2, 3)) * conf["Model"]["L0"]
    at = lines.index("$Elements")
    rows = lines[at + 2:at + 2 + int(lines[at + 1])]
    split = next(i for i, r in enumerate(rows) if r.split(" ", 2)[1] == "5")
    quads = np.loadtxt(io.StringIO("\n".join(rows[:split])), dtype=np.int64)
    hexes = np.loadtxt(io.StringIO("\n".join(rows[split:])), dtype=np.int64)
    assert (quads[:, 1] == 3).all() and (hexes[:, 1] == 5).all()
    er = np.zeros(int(hexes[:, 3].max()) + 1)
    for m in conf["Domains"]["Materials"]:
        er[m["Attributes"]] = m["Permittivity"]
    corner = hexes[:, 5:] - 1
    d = xyz[corner[:, 6]] - xyz[corner[:, 0]]
    assert (d > 0).all(), "a cell is turned inside out"
    # trilinear brick: products of the 1D stiffness and mass matrices, nodes in Gmsh order
    s1, m1 = np.array([[1, -1], [-1, 1.0]]), np.array([[2, 1], [1, 2.0]]) / 6
    order = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]
    form = lambda a, b, c: np.array([[a[p[0], q[0]] * b[p[1], q[1]] * c[p[2], q[2]] for q in order] for p in order])
    kx, ky, kz = form(s1, m1, m1), form(m1, s1, m1), form(m1, m1, s1)
    e = E0 * er[hexes[:, 3]]
    w = [e * d[:, 1] * d[:, 2] / d[:, 0], e * d[:, 0] * d[:, 2] / d[:, 1], e * d[:, 0] * d[:, 1] / d[:, 2]]
    v = w[0][:, None, None] * kx + w[1][:, None, None] * ky + w[2][:, None, None] * kz
    A = sp.csr_matrix((v.ravel(), (np.repeat(corner, 8, 1).ravel(), np.tile(corner, (1, 8)).ravel())), (n, n))
    tag = np.zeros(n, int)
    for q in quads:
        pass_through = q[3] in conf["Boundaries"]["ZeroCharge"]["Attributes"]
        if not pass_through:
            tag[q[5:] - 1] = q[3]
    terminals = [t["Attributes"][0] for t in conf["Boundaries"]["Terminal"]]
    free = tag == 0
    K, B = A[free][:, free], A[free][:, ~free]
    pre = sp.diags(1 / K.diagonal())
    C = np.zeros((len(terminals),) * 2)
    for j, t in enumerate(terminals):
        u = (tag == t).astype(float)
        x, info = la.cg(K, -(B @ u[~free]), rtol=1e-8, maxiter=20000, M=pre)
        assert info == 0
        u[free] = x
        charge = A @ u
        for i, s in enumerate(terminals):
            C[i, j] = charge[tag == s].sum()
    return C, len(hexes)


if __name__ == "__main__":
    program, design, part = sys.argv[1:4]
    cell = float(sys.argv[4]) if len(sys.argv) > 4 else 4.0
    info = json.loads(subprocess.run([program, "circuit", design, "--json"], check=True, capture_output=True).stdout)
    p = next(p for p in info["parts"] if p["id"] == part)
    with tempfile.TemporaryDirectory() as t:
        out = []
        for h in (cell, cell / 2):
            f = Path(t) / f"{h}.zip"
            subprocess.run([program, "palace", design, part, str(f), "--cell", str(h)], check=True, capture_output=True)
            out.append(solve(f, part))
    ref = 2 * out[1][0] - out[0][0]
    own = np.array(p["maxwell_f"])
    np.set_printoptions(precision=3, suppress=True, linewidth=160)
    print(f"{part} ({p['kind']}): pieces {', '.join(p['nodes'])}; {out[0][1]} and {out[1][1]} cells")
    print("built-in solver, fF\n", own * 1e15)
    print("finite elements, fF\n", ref * 1e15)
    big = np.abs(ref) > 0.01 * np.abs(ref).max()
    worst = np.abs(own / ref - 1)[big].max()
    print(f"largest difference among elements above 1 % of the largest one: {100 * worst:.1f} %; mesh step of the reference {100 * np.abs(out[1][0] / ref - 1)[big].max():.1f} %")
    sys.exit(0 if worst < 0.06 else 1)
