"""Total capacitance of the default cross-shaped qubit with a three-dimensional finite-volume solver (one quadrant, ground
plane to the edge of a distant box), against the moment-method value.   python verification/xmon_fd.py reference.json"""
import json, sys, numpy as np, scipy.sparse as sp, scipy.sparse.linalg as sl
L, W, G, ER, E0 = 150.0, 12.0, 24.0, 11.9, 8.8541878128e-12
def solve(h, far=700.0):
    def axis(n0):
        v = list(h * np.arange(n0 + 1)); s = h
        while v[-1] < far: s *= 1.25; v.append(v[-1] + s)
        return np.array(v)
    x = axis(int((L + G + 12) / h)); z = axis(int(12 / h)); nx, nz = len(x), len(z)
    X, Y = np.meshgrid(x, x, indexing="ij"); e = 1e-6
    cross = lambda l, w, t: ((X <= l + t) & (Y <= w + t)) | ((X <= w + t) & (Y <= l + t))
    isl = cross(L, W, e); gap = cross(L + G, W + G, -e) & ~isl
    fixed = np.zeros((nx, nx, nz), bool); fixed[-1] = True; fixed[:, -1] = True; fixed[:, :, -1] = True; fixed[:, :, 0] = ~gap
    val = np.zeros((nx, nx, nz)); val[:, :, 0][isl] = 1
    dx, dz = np.diff(x), np.diff(z); c = lambda d: np.concatenate([[d[0] / 2], (d[1:] + d[:-1]) / 2, [d[-1] / 2]]); cx, cz = c(dx), c(dz)
    idx = np.arange(nx * nx * nz).reshape(nx, nx, nz); r, k, v = [], [], []
    B = np.broadcast_to
    for a, b, q in ((idx[:-1], idx[1:], B(cx[None, :, None] * cz[None, None] / dx[:, None, None], (nx - 1, nx, nz))),
                    (idx[:, :-1], idx[:, 1:], B(cx[:, None, None] * cz[None, None] / dx[None, :, None], (nx, nx - 1, nz))),
                    (idx[:, :, :-1], idx[:, :, 1:], B(cx[:, None, None] * cx[None, :, None] / dz[None, None], (nx, nx, nz - 1)))):
        a, b, q = a.ravel(), b.ravel(), np.ascontiguousarray(q).ravel(); r += [a, b, a, b]; k += [a, b, b, a]; v += [q, q, -q, -q]
    A = sp.csr_matrix((np.concatenate(v), (np.concatenate(r), np.concatenate(k))), (idx.size,) * 2)
    F = np.flatnonzero(~fixed.ravel()); u = val.ravel().copy(); b = -(A @ u)[F]; M = A[F][:, F]
    s, info = sl.cg(M, b, rtol=1e-7, maxiter=4000, M=sp.diags(1 / M.diagonal())); assert info == 0
    u[F] = s
    return 4 * (1 + ER) * E0 * 1e-6 * (u @ (A @ u)) * 1e15, idx.size
if __name__ == "__main__":
    tool = json.load(open(sys.argv[1], encoding="utf-8-sig"))["xmon_ff"]; v = {}
    for h in (6.0, 3.0, 2.0):
        v[h], n = solve(h); print(f"h = {h} um, {n} nodes: {v[h]:.3f} fF", flush=True)
    a, b = v[3.0] - 0, v[2.0]; ext = b + (b - a) * 2.0   # error falls linearly with h at metal edges
    print(f"extrapolated {ext:.2f} fF, tool {tool:.2f} fF, difference {100*(tool/ext-1):+.2f} %"); sys.exit(int(abs(tool / ext - 1) > 0.03))
