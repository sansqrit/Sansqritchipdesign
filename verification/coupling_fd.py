"""Independent check of the feedline coupling coefficient: finite volumes for Laplace's equation in the half space above
two coplanar lines, on a graded grid with a distant boundary, against the moment-method value used by the tool."""
import numpy as np, scipy.sparse as sp, scipy.sparse.linalg as sl

def coupling(w, g, web, h, far=3000.0):
    c = (w + 2 * g + web) / 2
    n = int(round((c + w / 2 + g + 6) / h))
    inner = h * np.arange(n + 1)
    def grow(v):
        v, s = list(v), h
        while v[-1] < far: s *= 1.12; v.append(v[-1] + s)
        return np.array(v)
    half = grow(inner); x = np.concatenate([-half[:0:-1], half]); y = grow(h * np.arange(int(12 / h) + 1))
    nx, ny = len(x), len(y)
    e, kind = 1e-6, np.full(nx, 3)
    for k, s in ((1, -c), (2, c)):
        d = np.abs(x - s)
        kind[d < w / 2 + g - e] = 0; kind[d <= w / 2 + e] = k
    idx = np.arange(nx * ny).reshape(ny, nx)
    fixed = np.zeros((ny, nx), bool); fixed[:, 0] = fixed[:, -1] = fixed[-1] = True; fixed[0] = kind > 0
    dx, dy = np.diff(x), np.diff(y)
    cx = np.concatenate([[dx[0] / 2], (dx[1:] + dx[:-1]) / 2, [dx[-1] / 2]])
    cy = np.concatenate([[dy[0] / 2], (dy[1:] + dy[:-1]) / 2, [dy[-1] / 2]])
    r, cc, v = [], [], []
    for a, b, q in ((idx[:, :-1], idx[:, 1:], cy[:, None] / dx[None]), (idx[:-1], idx[1:], cx[None] / dy[:, None])):
        a, b, q = a.ravel(), b.ravel(), q.ravel()
        r += [a, b, a, b]; cc += [a, b, b, a]; v += [q, q, -q, -q]
    A = sp.csr_matrix((np.concatenate(v), (np.concatenate(r), np.concatenate(cc))), (nx * ny,) * 2)
    F, D = np.flatnonzero(~fixed.ravel()), np.flatnonzero(fixed.ravel())
    lu = sl.splu(A[F][:, F].tocsc()); C = np.zeros((2, 2)); cond = {k: idx[0][kind == k] for k in (1, 2)}
    for k in (1, 2):
        u = np.zeros(nx * ny); u[cond[k]] = 1; u[F] = lu.solve(-(A[F][:, D] @ u[D])); q = A @ u
        for m in (1, 2): C[m - 1, k - 1] = q[cond[m]].sum()
    return -C[0, 1] / np.sqrt(C[0, 0] * C[1, 1])

if __name__ == "__main__":
    for web, tool in ((5.0, 0.0921), (10.0, 0.0598), (20.0, 0.0321)):
        a, b = coupling(10, 6, web, 0.5), coupling(10, 6, web, 0.25)
        print(f"web {web:4} um: h=0.5 {a:.4f}  h=0.25 {b:.4f}  extrapolated {2*b-a:.4f}  tool {tool}  boundary/3 {coupling(10,6,web,0.5,1000.0):.4f}")
