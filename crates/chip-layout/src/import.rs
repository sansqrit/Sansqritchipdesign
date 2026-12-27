//! Reads mask files from other programs: GDSII with paths, boxes, arrays and turned or mirrored references.
//! The input is untrusted, so depth, size and coordinates are limited.
use crate::geom::{self, Contour, P};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

const MAX_POINTS: usize = 2_000_000;
const MAX_DEPTH: usize = 40;
/// Shapes further than this from the origin, nm, are refused.
const MAX_NM: f64 = 5e8;

struct Ref { cell: String, at: Vec<[f64; 2]>, columns: usize, rows: usize, mirror: bool, scale: f64, angle: f64 }
#[derive(Default)]
struct Cell { name: String, polygons: Vec<(i16, i16, Vec<[f64; 2]>)>, refs: Vec<Ref> }
pub struct Library { cells: Vec<Cell>, index: HashMap<String, usize>, nm: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct LayerInfo { pub layer: i16, pub datatype: i16, pub polygons: usize, pub width_um: f64, pub height_um: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct CellInfo { pub name: String, pub layers: Vec<LayerInfo> }

/// x' = a x + b y + e, y' = c x + d y + f
#[derive(Clone, Copy)]
struct Turn { a: f64, b: f64, c: f64, d: f64, e: f64, f: f64 }
impl Turn {
    fn on(&self, p: [f64; 2]) -> [f64; 2] { [self.a * p[0] + self.b * p[1] + self.e, self.c * p[0] + self.d * p[1] + self.f] }
    /// First `r` with its origin moved to `at`, then this one.
    fn then(&self, r: &Ref, at: [f64; 2]) -> Turn {
        // whole quarter turns stay exact
        let (s, c) = match r.angle.rem_euclid(360.0) { x if x == 0.0 => (0.0, 1.0), x if x == 90.0 => (1.0, 0.0), x if x == 180.0 => (0.0, -1.0), x if x == 270.0 => (-1.0, 0.0), x => x.to_radians().sin_cos() };
        let m = if r.mirror { -1.0 } else { 1.0 };
        let (a, b, cc, d) = (r.scale * c, -r.scale * s * m, r.scale * s, r.scale * c * m);
        let o = self.on(at);
        Turn { a: self.a * a + self.b * cc, b: self.a * b + self.b * d, c: self.c * a + self.d * cc, d: self.c * b + self.d * d, e: o[0], f: o[1] }
    }
}

/// Outline of a path: both sides offset by half the width, with mitred corners. `ends` lengthen the two ends.
fn outline(p: &[[f64; 2]], half: f64, ends: [f64; 2], round: bool) -> Option<Vec<[f64; 2]>> {
    let mut p: Vec<[f64; 2]> = p.to_vec();
    p.dedup();
    if p.len() < 2 || half <= 0.0 { return None; }
    let unit = |a: [f64; 2], b: [f64; 2]| { let d = [b[0] - a[0], b[1] - a[1]]; let l = d[0].hypot(d[1]); [d[0] / l, d[1] / l] };
    let n = p.len();
    let (u, v) = (unit(p[0], p[1]), unit(p[n - 2], p[n - 1]));
    p[0] = [p[0][0] - u[0] * ends[0], p[0][1] - u[1] * ends[0]];
    p[n - 1] = [p[n - 1][0] + v[0] * ends[1], p[n - 1][1] + v[1] * ends[1]];
    let mut side = [vec![], vec![]];
    for i in 0..n {
        let a = if i > 0 { unit(p[i - 1], p[i]) } else { u };
        let b = if i + 1 < n { unit(p[i], p[i + 1]) } else { v };
        let sum = [a[0] + b[0], a[1] + b[1]];
        let q = sum[0] * sum[0] + sum[1] * sum[1];
        // very sharp corners are cut off instead of running to infinity
        let k = if q > 0.3 { 2.0 * half / q } else { 0.0 };
        let normals = if k > 0.0 { vec![[-sum[1] * k, sum[0] * k]] } else { vec![[-a[1] * half, a[0] * half], [-b[1] * half, b[0] * half]] };
        for m in normals { side[0].push([p[i][0] + m[0], p[i][1] + m[1]]); side[1].push([p[i][0] - m[0], p[i][1] - m[1]]); }
    }
    let cap = |at: [f64; 2], d: [f64; 2]| -> Vec<[f64; 2]> { (1..12).map(|i| { let t = std::f64::consts::PI * (0.5 - i as f64 / 12.0); [at[0] + half * (t.cos() * d[0] - t.sin() * d[1]), at[1] + half * (t.cos() * d[1] + t.sin() * d[0])] }).collect() };
    let [mut out, mut back] = side;
    if round { out.extend(cap(p[n - 1], v)); }
    back.reverse();
    out.extend(back);
    if round { out.extend(cap(p[0], [-u[0], -u[1]])); }
    Some(out)
}
fn real8(b: &[u8]) -> f64 {
    let m = u64::from_be_bytes([0, b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f64 / 2f64.powi(56);
    m * 16f64.powi((b[0] & 0x7f) as i32 - 64) * if b[0] & 0x80 != 0 { -1.0 } else { 1.0 }
}

impl Library {
    pub fn read(data: &[u8]) -> Result<Library, String> {
        if data.len() < 6 || data[2] != 0 || data[3] != 2 { return Err("this is not a GDSII file".into()); }
        let (mut pos, mut nm, mut cells) = (0usize, 0.0, Vec::<Cell>::new());
        let (mut el, mut layer, mut dt, mut name, mut pts) = (0u8, 0i16, 0i16, String::new(), Vec::<[f64; 2]>::new());
        let (mut grid, mut mirror, mut scale, mut angle, mut width, mut kind, mut ext) = ([1i16; 2], false, 1.0, 0.0, 0.0, 0i16, [0.0f64; 2]);
        let mut total = 0usize;
        loop {
            if pos + 4 > data.len() { return Err("the file ends early".into()); }
            let n = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
            if n < 4 || pos + n > data.len() { return Err(format!("damaged record at byte {pos}")); }
            let (tag, d) = (data[pos + 2], &data[pos + 4..pos + n]);
            let short = || format!("short record at byte {pos}");
            let int = |i: usize| d.get(2 * i..2 * i + 2).map(|b| i16::from_be_bytes([b[0], b[1]])).ok_or_else(short);
            let long = || d.get(..4).map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64).ok_or_else(short);
            let real = || d.get(..8).map(real8).ok_or_else(short);
            let text = || String::from_utf8_lossy(d).trim_end_matches('\0').to_string();
            match tag {
                0x03 => nm = d.get(8..16).map(real8).ok_or_else(short)? / 1e-9,
                0x05 => cells.push(Cell::default()),
                0x06 => cells.last_mut().ok_or("name outside a cell")?.name = text(),
                0x08 | 0x09 | 0x0A | 0x0B | 0x0C | 0x15 | 0x2D => { el = tag; (grid, mirror, scale, angle, width, kind, ext) = ([1; 2], false, 1.0, 0.0, 0.0, 0, [0.0; 2]); pts.clear(); }
                0x0D => layer = int(0)?,
                0x0E | 0x2E => dt = int(0)?,
                0x0F => width = long()?.abs(),
                0x10 => pts.extend(d.chunks_exact(8).map(|b| [i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64, i32::from_be_bytes([b[4], b[5], b[6], b[7]]) as f64])),
                0x12 => name = text(),
                0x13 => grid = [int(0)?, int(1)?],
                0x1A => mirror = int(0)? as u16 & 0x8000 != 0,
                0x1B => scale = real()?,
                0x1C => angle = real()?,
                0x21 => kind = int(0)?,
                0x30 => ext[0] = long()?,
                0x31 => ext[1] = long()?,
                0x11 => {
                    let c = cells.last_mut().ok_or("element outside a cell")?;
                    total += pts.len();
                    if total > MAX_POINTS { return Err("the file holds too many points".into()); }
                    match el {
                        0x08 | 0x2D => { if pts.first() == pts.last() { pts.pop(); } if pts.len() >= 3 { c.polygons.push((layer, dt, std::mem::take(&mut pts))); } }
                        0x09 => {
                            let h = width / 2.0;
                            let ends = match kind { 2 => [h; 2], 4 => ext, _ => [0.0; 2] };
                            if let Some(p) = outline(&pts, h, ends, kind == 1) { c.polygons.push((layer, dt, p)); }
                        }
                        0x0A | 0x0B => {
                            let need = if el == 0x0A { 1 } else { 3 };
                            if pts.len() < need || grid[0] < 1 || grid[1] < 1 || !(scale.is_finite() && scale > 0.0 && angle.is_finite()) { return Err("damaged reference".into()); }
                            c.refs.push(Ref { cell: name.clone(), at: pts[..need].to_vec(), columns: grid[0] as usize, rows: grid[1] as usize, mirror, scale, angle });
                        }
                        _ => {}
                    }
                    el = 0;
                }
                0x04 => break,
                _ => {}
            }
            pos += n;
        }
        if !(nm.is_finite() && (1e-4..=1e6).contains(&nm)) { return Err("the file has no usable unit".into()); }
        if cells.is_empty() { return Err("the file has no cells".into()); }
        let index = cells.iter().enumerate().map(|(i, c)| (c.name.clone(), i)).collect();
        Ok(Library { cells, index, nm })
    }
    fn gather(&self, cell: usize, t: Turn, depth: usize, points: &mut usize, out: &mut BTreeMap<(i16, i16), Vec<Contour>>) -> Result<(), String> {
        if depth > MAX_DEPTH { return Err("the cells of this file are nested too deeply, or contain themselves".into()); }
        let c = &self.cells[cell];
        for (l, d, p) in &c.polygons {
            *points += p.len();
            if *points > MAX_POINTS { return Err("this cell holds too many points once its copies are placed; choose a smaller cell".into()); }
            let mut q: Contour = Vec::with_capacity(p.len());
            for x in p {
                let y = t.on(*x);
                if !(y[0].abs() < MAX_NM && y[1].abs() < MAX_NM) { return Err("a shape lies too far from the origin".into()); }
                q.push(P::new(y[0].round() as i32, y[1].round() as i32));
            }
            // one direction of rotation, so that overlapping polygons add up
            if geom::area2(&q) < 0 { q.reverse(); }
            out.entry((*l, *d)).or_default().push(q);
        }
        for r in &c.refs {
            let i = *self.index.get(&r.cell).ok_or_else(|| format!("the file refers to a missing cell '{}'", r.cell))?;
            let step = |k: usize, n: usize| if r.at.len() == 3 { [(r.at[k][0] - r.at[0][0]) / n as f64, (r.at[k][1] - r.at[0][1]) / n as f64] } else { [0.0; 2] };
            let (u, v) = (step(1, r.columns), step(2, r.rows));
            if r.columns * r.rows > MAX_POINTS { return Err("an array is too large".into()); }
            for a in 0..r.columns {
                for b in 0..r.rows {
                    // empty copies cost time too
                    *points += 1;
                    if *points > MAX_POINTS { return Err("this cell holds too many copies".into()); }
                    let at = [r.at[0][0] + u[0] * a as f64 + v[0] * b as f64, r.at[0][1] + u[1] * a as f64 + v[1] * b as f64];
                    self.gather(i, t.then(r, at), depth + 1, points, out)?;
                }
            }
        }
        Ok(())
    }
    /// All polygons of a cell and the cells inside it, nm. Without a name: the one cell that no other cell contains.
    pub fn flatten(&self, cell: Option<&str>) -> Result<(String, BTreeMap<(i16, i16), Vec<Contour>>), String> {
        let i = match cell {
            Some(n) => *self.index.get(n).ok_or_else(|| format!("the file has no cell '{n}'"))?,
            None => {
                let t = self.tops();
                match t[..] { [i] => i, [] => return Err("every cell of this file is inside another one".into()), _ => return Err(format!("the file has {} top cells; name one: {}", t.len(), t.iter().take(12).map(|i| self.cells[*i].name.as_str()).collect::<Vec<_>>().join(", "))) }
            }
        };
        let mut out = BTreeMap::new();
        self.gather(i, Turn { a: self.nm, b: 0.0, c: 0.0, d: self.nm, e: 0.0, f: 0.0 }, 0, &mut 0, &mut out)?;
        Ok((self.cells[i].name.clone(), out))
    }
    fn tops(&self) -> Vec<usize> {
        let inside: HashSet<&str> = self.cells.iter().flat_map(|c| c.refs.iter().map(|r| r.cell.as_str())).collect();
        (0..self.cells.len()).filter(|i| !inside.contains(self.cells[*i].name.as_str())).collect()
    }
    /// Cells to choose from, the outermost first, with the size of each layer.
    pub fn contents(&self) -> Vec<CellInfo> {
        let mut order = self.tops();
        order.extend((0..self.cells.len()).filter(|i| !order.contains(i)).collect::<Vec<_>>());
        order.into_iter().take(200).filter_map(|i| {
            let (name, layers) = self.flatten(Some(&self.cells[i].name)).ok()?;
            let layers: Vec<LayerInfo> = layers.iter().map(|((l, d), p)| { let b = geom::bbox(p.iter().flatten()); LayerInfo { layer: *l, datatype: *d, polygons: p.len(), width_um: (b[2] as f64 - b[0] as f64) / 1000.0, height_um: (b[3] as f64 - b[1] as f64) / 1000.0 } }).collect();
            (!layers.is_empty()).then_some(CellInfo { name, layers })
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rec(o: &mut Vec<u8>, tag: u8, ty: u8, d: &[u8]) { o.extend(((4 + d.len()) as u16).to_be_bytes()); o.extend([tag, ty]); o.extend(d); }
    fn xy(p: &[[i32; 2]]) -> Vec<u8> { p.iter().flatten().flat_map(|v| v.to_be_bytes()).collect() }
    const R90: [u8; 8] = [0x42, 0x5A, 0, 0, 0, 0, 0, 0];
    const TWO: [u8; 8] = [0x41, 0x20, 0, 0, 0, 0, 0, 0];
    /// Cell A: a box 10 x 20 at the origin and a path. Cell B: A mirrored, turned by 90 degrees and doubled, in a 2 x 3 array.
    fn sample(inside: &[u8]) -> Vec<u8> {
        let mut o = vec![];
        rec(&mut o, 0, 2, &600i16.to_be_bytes());
        // 1 database unit = 1 nm, taken from the writer of this program
        let w = crate::gds::write("L", &[]);
        let at = w.windows(4).position(|x| x == [0, 20, 3, 5]).unwrap();
        o.extend(&w[at..at + 20]);
        rec(&mut o, 5, 2, &[0; 24]); rec(&mut o, 6, 6, b"A\0");
        rec(&mut o, 8, 0, &[]); rec(&mut o, 0x0D, 2, &[0, 1]); rec(&mut o, 0x0E, 2, &[0, 0]); rec(&mut o, 0x10, 3, &xy(&[[0, 0], [0, 20], [10, 20], [10, 0], [0, 0]])); rec(&mut o, 0x11, 0, &[]);
        rec(&mut o, 9, 0, &[]); rec(&mut o, 0x0D, 2, &[0, 2]); rec(&mut o, 0x0E, 2, &[0, 0]); rec(&mut o, 0x21, 2, &[0, 2]); rec(&mut o, 0x0F, 3, &10i32.to_be_bytes()); rec(&mut o, 0x10, 3, &xy(&[[0, 0], [100, 0], [100, 50]])); rec(&mut o, 0x11, 0, &[]);
        rec(&mut o, 7, 0, &[]);
        rec(&mut o, 5, 2, &[0; 24]); rec(&mut o, 6, 6, b"B\0");
        rec(&mut o, 0x0B, 0, &[]); rec(&mut o, 0x12, 6, inside); rec(&mut o, 0x1A, 1, &[0x80, 0]); rec(&mut o, 0x1B, 5, &TWO); rec(&mut o, 0x1C, 5, &R90); rec(&mut o, 0x13, 2, &[0, 2, 0, 3]);
        rec(&mut o, 0x10, 3, &xy(&[[1000, 0], [1400, 0], [1000, 900]])); rec(&mut o, 0x11, 0, &[]);
        rec(&mut o, 7, 0, &[]); rec(&mut o, 4, 0, &[]);
        o
    }
    #[test]
    fn paths_arrays_and_turned_references() {
        let l = Library::read(&sample(b"A\0")).unwrap();
        let (name, a) = l.flatten(None).unwrap();
        assert_eq!((name.as_str(), a[&(1, 0)].len()), ("B", 6));
        // (x, y) becomes (2 y, 2 x): mirror at the x axis, turn by 90 degrees, double
        assert_eq!(geom::bbox(a[&(1, 0)][0].iter()), [1000, 0, 1040, 20]);
        assert_eq!(geom::bbox(a[&(1, 0)][5].iter()), [1200, 600, 1240, 620]);
        assert!(a[&(1, 0)].iter().all(|p| geom::area2(p) > 0));
        let (_, one) = l.flatten(Some("A")).unwrap();
        // the path is 10 wide and 5 longer at both ends: 105 x 10 + 55 x 10 less nothing at the mitred corner
        assert_eq!((geom::bbox(one[&(2, 0)][0].iter()), geom::area2(&one[&(2, 0)][0]) / 2), ([-5, -5, 105, 55], 1100 + 500));
        assert_eq!(l.contents()[0].name, "B");
    }
    #[test]
    fn bad_files_are_refused() {
        let good = sample(b"A\0");
        assert!(Library::read(b"PK\x03\x04 not a mask").is_err() && Library::read(&good[..good.len() - 6]).is_err());
        assert!(Library::read(&sample(b"B\0")).unwrap().flatten(Some("B")).unwrap_err().contains("deeply"));
        assert!(Library::read(&sample(b"Z\0")).unwrap().flatten(Some("B")).unwrap_err().contains("missing"));
        // no input may cause a crash
        let mut r = chip_physics::math::Rng(7);
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..3 { let i = (r.uniform() * b.len() as f64) as usize; b[i] = (r.uniform() * 256.0) as u8; }
            if let Ok(l) = Library::read(&b) { let _ = l.contents(); }
        }
    }
}
