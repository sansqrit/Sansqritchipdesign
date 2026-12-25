//! GDSII stream format: the subset needed for mask data (boundary, text, sref and aref without rotation).
use crate::geom::{Contour, P};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Default)]
pub struct GdsCell {
    pub name: String,
    pub polygons: Vec<(i16, i16, Contour)>,
    pub texts: Vec<(i16, i16, P, String)>,
    /// (cell, origin, columns, column pitch); a run of equal cells along x.
    pub rows: Vec<(String, P, u16, i32)>,
}

fn rec(out: &mut Vec<u8>, kind: u8, dtype: u8, data: &[u8]) {
    let odd = data.len() % 2;
    out.extend(((4 + data.len() + odd) as u16).to_be_bytes());
    out.extend([kind, dtype]);
    out.extend(data);
    out.extend(std::iter::repeat_n(0u8, odd));
}
fn i16s(v: &[i16]) -> Vec<u8> { v.iter().flat_map(|x| x.to_be_bytes()).collect() }
fn xy(v: &[P]) -> Vec<u8> { v.iter().flat_map(|p| [p.x.to_be_bytes(), p.y.to_be_bytes()].concat()).collect() }
/// Excess-64 base-16 real used by GDSII.
fn real8(v: f64) -> [u8; 8] {
    if v == 0.0 {
        return [0; 8];
    }
    let (mut m, mut e) = (v.abs(), 64i32);
    while m >= 1.0 { m /= 16.0; e += 1; }
    while m < 0.0625 { m *= 16.0; e -= 1; }
    let mut b = ((m * 2f64.powi(56)).round() as u64).to_be_bytes();
    b[0] = e as u8 | if v < 0.0 { 0x80 } else { 0 };
    b
}
fn from_real8(b: &[u8]) -> f64 {
    let m = u64::from_be_bytes([0, b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f64 / 2f64.powi(56);
    m * 16f64.powi((b[0] & 0x7f) as i32 - 64) * if b[0] & 0x80 != 0 { -1.0 } else { 1.0 }
}

/// Timestamps are fixed so the same design always gives the same bytes. The last cell is the top.
pub fn write(lib: &str, cells: &[GdsCell]) -> Vec<u8> {
    let stamp = i16s(&[2000, 1, 1, 0, 0, 0, 2000, 1, 1, 0, 0, 0]);
    let mut o = vec![];
    rec(&mut o, 0x00, 2, &i16s(&[600]));
    rec(&mut o, 0x01, 2, &stamp);
    rec(&mut o, 0x02, 6, lib.as_bytes());
    rec(&mut o, 0x03, 5, &[real8(1e-3), real8(1e-9)].concat());
    for c in cells {
        rec(&mut o, 0x05, 2, &stamp);
        rec(&mut o, 0x06, 6, c.name.as_bytes());
        for (l, d, p) in &c.polygons {
            assert!(p.len() < 8190, "caller splits large polygons");
            rec(&mut o, 0x08, 0, &[]);
            rec(&mut o, 0x0D, 2, &i16s(&[*l]));
            rec(&mut o, 0x0E, 2, &i16s(&[*d]));
            let mut q = p.clone();
            q.push(p[0]);
            rec(&mut o, 0x10, 3, &xy(&q));
            rec(&mut o, 0x11, 0, &[]);
        }
        for (name, at, n, pitch) in &c.rows {
            let single = *n == 1;
            rec(&mut o, if single { 0x0A } else { 0x0B }, 0, &[]);
            rec(&mut o, 0x12, 6, name.as_bytes());
            if single {
                rec(&mut o, 0x10, 3, &xy(&[*at]));
            } else {
                rec(&mut o, 0x13, 2, &i16s(&[*n as i16, 1]));
                rec(&mut o, 0x10, 3, &xy(&[*at, P::new(at.x + *n as i32 * pitch, at.y), P::new(at.x, at.y + pitch)]));
            }
            rec(&mut o, 0x11, 0, &[]);
        }
        for (l, d, at, s) in &c.texts {
            rec(&mut o, 0x0C, 0, &[]);
            rec(&mut o, 0x0D, 2, &i16s(&[*l]));
            rec(&mut o, 0x16, 2, &i16s(&[*d]));
            rec(&mut o, 0x10, 3, &xy(&[*at]));
            rec(&mut o, 0x19, 6, s.as_bytes());
            rec(&mut o, 0x11, 0, &[]);
        }
        rec(&mut o, 0x07, 0, &[]);
    }
    rec(&mut o, 0x04, 0, &[]);
    o
}

#[derive(Debug, Clone)]
pub struct Stream {
    pub dbu_m: f64,
    pub top: String,
    /// Flattened polygons by layer and datatype.
    pub layers: BTreeMap<(i16, i16), Vec<Contour>>,
}

/// Read a stream back and flatten it. Rejects anything this program would not write.
pub fn read(data: &[u8]) -> Result<Stream, String> {
    let (mut pos, mut dbu) = (0usize, 0.0);
    let mut cells: Vec<GdsCell> = vec![];
    let (mut el, mut layer, mut dt, mut name, mut cr, mut pts) = (0u8, 0i16, 0i16, String::new(), [1i16, 1], Vec::<P>::new());
    let mut ended = false;
    while pos + 4 <= data.len() && !ended {
        let n = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if n < 4 || pos + n > data.len() {
            return Err(format!("damaged record at byte {pos}"));
        }
        let (kind, d) = (data[pos + 2], &data[pos + 4..pos + n]);
        let int16 = |i: usize| -> Result<i16, String> { d.get(2 * i..2 * i + 2).map(|b| i16::from_be_bytes([b[0], b[1]])).ok_or_else(|| "short record".to_string()) };
        let text = || String::from_utf8_lossy(d).trim_end_matches('\0').to_string();
        match kind {
            0x03 if d.len() == 16 => dbu = from_real8(&d[8..]),
            0x05 => cells.push(GdsCell::default()),
            0x06 => cells.last_mut().ok_or("name outside a cell")?.name = text(),
            0x08 | 0x0A | 0x0B | 0x0C => { el = kind; cr = [1, 1]; pts.clear(); }
            0x09 | 0x15 | 0x2D => return Err("path, node and box elements are not supported".into()),
            0x1A | 0x1B | 0x1C => return Err("transformed references are not supported".into()),
            0x0D => layer = int16(0)?,
            0x0E | 0x16 => dt = int16(0)?,
            0x12 => name = text(),
            0x13 => cr = [int16(0)?, int16(1)?],
            0x10 => pts = d.chunks_exact(8).map(|b| P::new(i32::from_be_bytes([b[0], b[1], b[2], b[3]]), i32::from_be_bytes([b[4], b[5], b[6], b[7]]))).collect(),
            0x11 => {
                let c = cells.last_mut().ok_or("element outside a cell")?;
                match el {
                    0x08 => {
                        if pts.len() < 4 || pts.first() != pts.last() {
                            return Err("open or empty boundary".into());
                        }
                        pts.pop();
                        c.polygons.push((layer, dt, std::mem::take(&mut pts)));
                    }
                    0x0A => c.rows.push((name.clone(), *pts.first().ok_or("reference without position")?, 1, 0)),
                    0x0B => {
                        if pts.len() != 3 || cr[0] < 1 || cr[1] != 1 {
                            return Err("unsupported array".into());
                        }
                        c.rows.push((name.clone(), pts[0], cr[0] as u16, (pts[1].x - pts[0].x) / cr[0] as i32));
                    }
                    _ => {}
                }
                el = 0;
            }
            0x04 => ended = true,
            _ => {}
        }
        pos += n;
    }
    if !ended {
        return Err("stream ends early".into());
    }
    let used: Vec<&String> = cells.iter().flat_map(|c| c.rows.iter().map(|r| &r.0)).collect();
    let tops: Vec<&GdsCell> = cells.iter().filter(|c| !used.contains(&&c.name)).collect();
    if tops.len() != 1 {
        return Err(format!("expected one top cell, found {}", tops.len()));
    }
    let by: HashMap<&str, &GdsCell> = cells.iter().map(|c| (c.name.as_str(), c)).collect();
    let mut layers: BTreeMap<(i16, i16), Vec<Contour>> = BTreeMap::new();
    for (l, d, p) in &tops[0].polygons {
        layers.entry((*l, *d)).or_default().push(p.clone());
    }
    for (name, at, n, pitch) in &tops[0].rows {
        let c = by.get(name.as_str()).ok_or_else(|| format!("missing cell {name}"))?;
        if !c.rows.is_empty() {
            return Err("deeper hierarchy is not supported".into());
        }
        for i in 0..*n as i32 {
            for (l, d, p) in &c.polygons {
                layers.entry((*l, *d)).or_default().push(p.iter().map(|q| P::new(q.x + at.x + i * pitch, q.y + at.y)).collect());
            }
        }
    }
    Ok(Stream { dbu_m: dbu, top: tops[0].name.clone(), layers })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        for v in [1e-3, 1e-9, 1.0, -2.5, 0.1] {
            assert!((from_real8(&real8(v)) / v - 1.0f64).abs() < 1e-15);
        }
        let sq = vec![P::new(-5, -5), P::new(5, -5), P::new(5, 5), P::new(-5, 5)];
        let cells = [
            GdsCell { name: "HOLE".into(), polygons: vec![(1, 1, sq.clone())], ..Default::default() },
            GdsCell { name: "TOP".into(), polygons: vec![(1, 0, sq.clone())], texts: vec![(61, 0, P::new(1, 2), "Q1".into())], rows: vec![("HOLE".into(), P::new(100, 200), 3, 50), ("HOLE".into(), P::new(0, 0), 1, 0)] },
        ];
        let b = write("LIB", &cells);
        let s = read(&b).unwrap();
        assert_eq!((s.top.as_str(), s.layers[&(1, 1)].len()), ("TOP", 4));
        assert_eq!(s.layers[&(1, 1)][2][0], P::new(195, 195));
        assert!((s.dbu_m - 1e-9).abs() < 1e-20);
        assert_eq!(b, write("LIB", &cells));
        assert!(read(&b[..b.len() - 6]).is_err());
        let mut broken = b.clone();
        broken[1] = 0;
        assert!(read(&broken).is_err());
    }
}
