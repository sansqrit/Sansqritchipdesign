//! Cells for technologies other than transmon circuits. Each block sits in an opening of the base metal; its own
//! structures are on the optional layers. All dimensions in micrometres. Shapes are typical published layouts, simplified.
use crate::cells::{junction, param, Cell, JjSite, Pin, Poly};
use crate::geom::rect;
use chip_core::{bad, Component, Kind, Options, Purpose, Result};
use serde::Serialize;
use std::collections::BTreeSet;

/// Conditions a component can work in.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Environment {
    pub max_temperature_k: f64,
    pub min_field_t: f64,
    pub max_field_t: f64,
    /// Sends or needs laser light at the chip, which breaks Cooper pairs in nearby superconductors.
    pub light: bool,
    pub vacuum: bool,
}
pub fn environment(kind: Kind, metal_tc_k: f64) -> Environment {
    let e = |t, b0, b1, light, vacuum| Environment { max_temperature_k: t, min_field_t: b0, max_field_t: b1, light, vacuum };
    use Kind::*;
    match kind {
        Xmon | Pocket | Coupler | Fluxonium | CatQubit | Concentric | JjTest => e(0.1, 0.0, 0.01, false, false),
        // thin high-Tc films keep working in the in-plane field that spin qubits need
        Resonator | Feedline | Capacitor | Shape => e(metal_tc_k * 0.4, 0.0, if metal_tc_k > 8.0 { 6.0 } else { 0.01 }, false, false),
        SpinArray => e(1.5, 0.02, 3.0, false, false),
        Donor => e(1.0, 0.1, 5.0, false, false),
        Tetron => e(0.1, 1.0, 4.0, false, false),
        IonTrap => e(320.0, 0.0, 6.0, true, true),
        AtomArray => e(320.0, 0.0, 0.5, true, true),
        ColorCenter => e(320.0, 0.0, 3.0, true, false),
        PhotonSource => e(100.0, 0.0, 10.0, false, false),
        PairSource => e(320.0, 0.0, 10.0, true, false),
        Mzi | Grating => e(320.0, 0.0, 10.0, false, false),
        Snspd => e(4.5, 0.0, 0.5, false, false),
        Transducer => e(1.0, 0.0, 0.5, true, false),
        ControlCpu | PulseDriver | Digitizer => e(400.0, 0.0, 5.0, false, false),
        Launchpad | Bump | Mark => e(400.0, 0.0, 20.0, false, false),
    }
}
/// Pins that carry light in a waveguide, and pins through which ions move. All others are electrical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Medium { Electrical, Optical, Transport }
pub fn medium(kind: Kind, pin: &str) -> Medium {
    use Kind::*;
    match kind {
        PairSource | Mzi | Grating => Medium::Optical,
        PhotonSource | Snspd | Transducer | ColorCenter if pin == "opt" => Medium::Optical,
        IonTrap if pin == "a" || pin == "b" => Medium::Transport,
        _ => Medium::Electrical,
    }
}

struct B { c: Cell, w: f64, h: f64, cw: f64, cg: f64, open: bool }
impl B {
    /// Opening of half-size `w` by `h`.
    fn new(w: f64, h: f64, o: &Options) -> B {
        let mut c = Cell::default();
        c.gap.push(rect(-w, -h, w, h));
        B { c, w, h, cw: o.cpw_width / 2.0, cg: o.cpw_gap, open: true }
    }
    /// Footprint that leaves the ground plane in place and only opens it around the lines.
    fn footprint(w: f64, h: f64, o: &Options) -> B {
        let mut b = B::new(w, h, o);
        b.c.outline = b.c.gap.pop();
        b.open = false;
        b
    }
    fn add(&mut self, p: Purpose, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.c.extra.push((p, rect(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1))));
    }
    fn poly(&mut self, p: Purpose, q: Poly) { self.c.extra.push((p, q)); }
    fn disc(&mut self, p: Purpose, x: f64, y: f64, r: f64, n: usize) {
        self.poly(p, (0..n).map(|i| { let a = i as f64 / n as f64 * std::f64::consts::TAU; [x + r * a.cos(), y + r * a.sin()] }).collect());
    }
    /// Electrical pin on the edge of the opening: the line continues `len` inwards and ends on a contact pad.
    fn pin(&mut self, used: &BTreeSet<String>, name: &'static str, dir: i32, pos: f64, len: f64) -> [f64; 2] {
        let (ux, uy) = match dir { 0 => (1.0, 0.0), 90 => (0.0, 1.0), 180 => (-1.0, 0.0), _ => (0.0, -1.0) };
        let e = if ux != 0.0 { self.w } else { self.h };
        let at = if ux != 0.0 { [ux * e, pos] } else { [pos, uy * e] };
        let end = [at[0] - ux * len, at[1] - uy * len];
        if used.contains(name) {
            let c = self.cw;
            self.c.metal.push(rect((at[0].min(end[0])) - uy.abs() * c, at[1].min(end[1]) - ux.abs() * c, at[0].max(end[0]) + uy.abs() * c, at[1].max(end[1]) + ux.abs() * c));
            self.c.metal.push(rect(end[0] - 8.0, end[1] - 8.0, end[0] + 8.0, end[1] + 8.0));
            if !self.open {
                let (g, c) = (self.cg, self.cw + self.cg);
                self.c.gap.push(rect(at[0].min(end[0]) - uy.abs() * c, at[1].min(end[1]) - ux.abs() * c, at[0].max(end[0]) + uy.abs() * c, at[1].max(end[1]) + ux.abs() * c));
                self.c.gap.push(rect(end[0] - 8.0 - g, end[1] - 8.0 - g, end[0] + 8.0 + g, end[1] + 8.0 + g));
            }
            self.c.pins.push(Pin { name, at, dir });
            self.c.probes.push((name.into(), end));
        }
        end
    }
    fn optical(&mut self, used: &BTreeSet<String>, name: &'static str, dir: i32, pos: f64) {
        let at = if dir == 0 { [self.w, pos] } else { [-self.w, pos] };
        if used.contains(name) { self.c.pins.push(Pin { name, at, dir }); }
    }
    /// Row of contacts between chip levels.
    fn vias(&mut self, n: usize, pitch: f64, y: f64, s: f64) -> Vec<f64> {
        let xs: Vec<f64> = (0..n).map(|i| (i as f64 - (n as f64 - 1.0) / 2.0) * pitch).collect();
        for x in &xs { self.add(Purpose::Via, x - s / 2.0, y - s / 2.0, x + s / 2.0, y + s / 2.0); }
        xs
    }
}
/// Polygon band along a polyline.
fn band(path: &[[f64; 2]], w: f64) -> Poly {
    let n = path.len();
    let side = |s: f64| -> Vec<[f64; 2]> { (0..n).map(|i| {
        let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(n - 1)]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        [path[i][0] - s * (b[1] - a[1]) / l, path[i][1] + s * (b[0] - a[0]) / l]
    }).collect() };
    let mut p = side(w / 2.0);
    p.extend(side(-w / 2.0).into_iter().rev());
    p
}
fn arc(x: f64, y: f64, r: f64, a0: f64, a1: f64, n: usize) -> Vec<[f64; 2]> {
    (0..=n).map(|i| { let a = (a0 + (a1 - a0) * i as f64 / n as f64).to_radians(); [x + r * a.cos(), y + r * a.sin()] }).collect()
}

/// Guide width used for all optical wires, um.
pub const GUIDE: f64 = 1.0;

/// Edges of the RF rails (inner, outer) that put the ion at height `h` above the surface. For two symmetric strips the
/// field null lies at sqrt(x1 x2).
pub fn rf_rails(h: f64) -> (f64, f64) { (h / 1.6, h * 1.6) }

pub fn block(c: &Component, o: &Options, used: &BTreeSet<String>) -> Result<Cell> {
    use Purpose::*;
    let q = |k| param(c, k);
    let int = |k| param(c, k).round() as usize;
    match c.kind {
        Kind::SpinArray => {
            let n = int("dots");
            let p = q("pitch_nm").round() / 1000.0;
            let (vp, vs) = (8.0, 4.0);
            let half = (n + 1) as f64 / 2.0 * vp;
            let mut b = B::new((half + 30.0).max(110.0), 130.0, o);
            let (len, x) = (n as f64 * p, |i: f64| (i - (n as f64 - 1.0) / 2.0) * p);
            b.add(Epitaxy, -len / 2.0 - 2.0, -0.6, len / 2.0 + 2.0, 0.6);
            b.add(Implant, -len / 2.0 - 6.0, -1.0, -len / 2.0 - 1.0, 1.0);
            b.add(Implant, len / 2.0 + 1.0, -1.0, len / 2.0 + 6.0, 1.0);
            // plungers fan out to the north, barriers to the south
            let g = (0.55 * p * 1000.0).round() / 1000.0;
            let xs = b.vias(n, vp, 60.0, vs);
            for (i, vx) in xs.iter().enumerate() {
                let x = x(i as f64);
                b.poly(Gate, vec![[x - g / 2.0, -0.05], [x + g / 2.0, -0.05], [x + g / 2.0, 0.4], [vx + 2.0, 50.0], [vx + 2.0, 62.0], [vx - 2.0, 62.0], [vx - 2.0, 50.0], [x - g / 2.0, 0.4]]);
            }
            let g = (0.36 * p * 1000.0).round() / 1000.0;
            let xs = b.vias(n + 1, vp, -60.0, vs);
            for (i, vx) in xs.iter().enumerate() {
                let x = x(i as f64 - 0.5);
                b.poly(Barrier, vec![[x - g / 2.0, 0.05], [x - g / 2.0, -0.4], [vx - 2.0, -50.0], [vx - 2.0, -62.0], [vx + 2.0, -62.0], [vx + 2.0, -50.0], [x + g / 2.0, -0.4], [x + g / 2.0, 0.05]]);
            }
            if q("gradient_mt_nm") > 0.0 {
                b.add(Micromagnet, -len / 2.0 - 3.0, 0.7, len / 2.0 + 3.0, 6.0);
                b.add(Micromagnet, -len / 2.0 - 3.0, -6.0, len / 2.0 + 3.0, -0.7);
            }
            b.pin(used, "ro", 90, 90.0, 24.0);
            b.pin(used, "drive", 270, -90.0, 24.0);
            b.pin(used, "e", 0, 0.0, 20.0);
            b.pin(used, "w", 180, 0.0, 20.0);
            Ok(b.c)
        }
        Kind::Donor => {
            let n = int("donors");
            let p = q("pitch_nm").round() / 1000.0;
            let mut b = B::new(110.0, 110.0, o);
            for i in 0..n { let x = (i as f64 - (n as f64 - 1.0) / 2.0) * p; b.disc(Implant, x, 0.0, 0.005, 8); }
            let xs = b.vias(4, 14.0, 50.0, 4.0);
            for (i, vx) in xs.iter().enumerate() {
                let x = (i as f64 - 1.5) * 0.12;
                b.poly(Gate, vec![[x - 0.02, 0.04], [x + 0.02, 0.04], [x + 0.02, 0.3], [vx + 2.0, 44.0], [vx + 2.0, 52.0], [vx - 2.0, 52.0], [vx - 2.0, 44.0], [x - 0.02, 0.3]]);
            }
            b.pin(used, "ro", 90, 80.0, 22.0);
            b.pin(used, "drive", 270, -60.0, 40.0);
            Ok(b.c)
        }
        Kind::Tetron => {
            // two proximitized nanowires joined by a trivial backbone, quantum dots at the ends for the readout loops
            let l = q("wire_um");
            let mut b = B::new(110.0, 110.0, o);
            for s in [-1.0, 1.0] {
                b.add(Epitaxy, -l - 1.0, s * 0.5 - 0.03, l + 1.0, s * 0.5 + 0.03);
                for e in [-1.0, 1.0] {
                    b.add(Gate, e * (l + 1.1), s * 0.5 - 0.1, e * (l + 1.5), s * 0.5 + 0.1);
                    b.add(Via, e * 30.0 - 2.0, s * 20.0 - 2.0, e * 30.0 + 2.0, s * 20.0 + 2.0);
                    b.poly(Gate, vec![[e * (l + 1.5), s * 0.45], [e * (l + 1.5), s * 0.55], [e * (l + 1.8), s * 0.55], [e * 28.0, s * 21.0], [e * 32.0, s * 21.0], [e * 32.0, s * 19.0], [e * 28.0, s * 19.0], [e * (l + 1.8), s * 0.45]]);
                }
            }
            b.add(Epitaxy, -0.05, -0.5, 0.05, 0.5);
            b.add(Barrier, -l - 0.9, -0.2, -l - 0.7, 0.2);
            b.add(Barrier, l + 0.7, -0.2, l + 0.9, 0.2);
            b.pin(used, "ro", 90, 80.0, 22.0);
            b.pin(used, "e", 0, 0.0, 22.0);
            b.pin(used, "w", 180, 0.0, 22.0);
            Ok(b.c)
        }
        Kind::IonTrap => {
            let (zones, h) = (int("zones"), q("ion_height_um"));
            let (x1, x2) = rf_rails(h);
            let pitch = (2.0 * h).max(80.0);
            let w = zones as f64 * pitch / 2.0;
            let dc = 3.0 * h;
            let mut b = B::new(w + 40.0, x2 + dc + 60.0, o);
            for s in [-1.0, 1.0] {
                b.add(Electrode, -w - 40.0, s * x1, w + 40.0, s * x2);
                for i in 0..zones {
                    for k in 0..2 {
                        let x = -w + (i as f64 + k as f64 / 2.0) * pitch;
                        b.add(Electrode, x + 2.5, s * (x2 + 5.0), x + pitch / 2.0 - 2.5, s * (x2 + dc));
                        let (vx, vy) = (x + pitch / 4.0, s * (x2 + dc - 12.0));
                        b.add(Via, vx - 5.0, vy - 5.0, vx + 5.0, vy + 5.0);
                    }
                }
            }
            if q("slot") >= 0.5 && x1 > 12.0 {
                b.add(Trench, -w, -x1 / 3.0, w, x1 / 3.0);
            } else {
                b.add(Electrode, -w - 40.0, -x1 + 5.0, w + 40.0, x1 - 5.0);
            }
            let e = b.pin(used, "rf", 270, 0.0, 25.0);
            b.add(Via, e[0] - 4.0, e[1] - 4.0, e[0] + 4.0, e[1] + 4.0);
            if used.contains("a") { b.c.pins.push(Pin { name: "a", at: [-w - 40.0, 0.0], dir: 180 }); }
            if used.contains("b") { b.c.pins.push(Pin { name: "b", at: [w + 40.0, 0.0], dir: 0 }); }
            Ok(b.c)
        }
        Kind::AtomArray => {
            let (nx, ny, s) = (int("columns"), int("rows"), q("spacing_um"));
            let (w, h) = ((nx as f64 - 1.0) * s / 2.0, (ny as f64 - 1.0) * s / 2.0);
            let mut b = B::new(w + 60.0, h + 60.0, o);
            b.add(Trench, -w - 30.0, -h - 30.0, w + 30.0, h + 30.0);
            let r = (s * 0.3).min(1.5);
            for j in 0..ny { for i in 0..nx { b.disc(Emitter, i as f64 * s - w, j as f64 * s - h, r, 8); } }
            Ok(b.c)
        }
        Kind::ColorCenter => {
            let mut b = B::new(110.0, 80.0, o);
            b.add(Epitaxy, -12.0, -0.3, 12.0, 0.3);
            b.disc(Emitter, 0.0, 0.0, 0.05, 8);
            b.poly(Waveguide, vec![[10.0, -0.1], [10.0, 0.1], [40.0, GUIDE / 2.0], [110.0, GUIDE / 2.0], [110.0, -GUIDE / 2.0], [40.0, -GUIDE / 2.0]]);
            b.pin(used, "drive", 270, 0.0, 60.0);
            b.optical(used, "opt", 0, 0.0);
            Ok(b.c)
        }
        Kind::PhotonSource => {
            let mut b = B::new(80.0, 80.0, o);
            b.disc(Epitaxy, 0.0, 0.0, 6.0, 48);
            b.disc(Emitter, 0.0, 0.0, 0.05, 8);
            b.poly(Waveguide, vec![[2.0, -0.15], [2.0, 0.15], [30.0, GUIDE / 2.0], [80.0, GUIDE / 2.0], [80.0, -GUIDE / 2.0], [30.0, -GUIDE / 2.0]]);
            b.add(Via, -14.0, -4.0, -6.5, 4.0);
            b.pin(used, "bias", 270, 0.0, 40.0);
            b.optical(used, "opt", 0, 0.0);
            Ok(b.c)
        }
        Kind::PairSource => {
            let r = q("radius_um");
            let mut b = B::new(r + 40.0, r + 30.0, o);
            let (w, h) = (b.w, b.h);
            let y = -h + 20.0;
            b.add(Waveguide, -w, y - GUIDE / 2.0, w, y + GUIDE / 2.0);
            let cy = y + GUIDE + 0.3 + r;
            let mut ring = arc(0.0, cy, r + GUIDE / 2.0, 0.0, 360.0, 96);
            ring.extend(arc(0.0, cy, r - GUIDE / 2.0, 360.0, 0.0, 96));
            b.poly(Waveguide, ring);
            b.poly(Heater, band(&arc(0.0, cy, r, 30.0, 150.0, 40), 2.0));
            for a in [30.0f64, 150.0] { let (x, z) = (r * a.to_radians().cos(), cy + r * a.to_radians().sin()); b.add(Via, x - 3.0, z - 3.0, x + 3.0, z + 3.0); }
            b.optical(used, "in", 180, y);
            b.optical(used, "opt", 0, y);
            Ok(b.c)
        }
        Kind::Mzi => {
            let l = q("arm_um") / 2.0;
            let (sep, dc, bend) = (20.0, 20.0, 50.0);
            let w = l + dc + 2.0 * bend + dc;
            let mut b = B::new(w, 50.0, o);
            // two guides approach each other, couple, separate over the arms, and couple again
            let near = GUIDE / 2.0 + 0.15;
            let s = |x0: f64, y0: f64, x1: f64, y1: f64| -> Vec<[f64; 2]> { (0..=24).map(|i| { let t = i as f64 / 24.0; [x0 + (x1 - x0) * t, y0 + (y1 - y0) * (0.5 - 0.5 * (std::f64::consts::PI * t).cos())] }).collect() };
            for sg in [-1.0, 1.0] {
                // straight ends that reach into the neighbouring guide, so that no wedge opens where they join
                let mut p = vec![[-w - 0.5, sg * sep]];
                p.extend(s(-w, sg * sep, -l - bend - dc, sg * near));
                p.extend(s(-l - bend, sg * near, -l, sg * sep));
                p.extend(s(l, sg * sep, l + bend, sg * near));
                p.extend(s(l + bend + dc, sg * near, w, sg * sep));
                p.push([w + 0.5, sg * sep]);
                b.poly(Waveguide, band(&p, GUIDE));
            }
            b.add(Heater, -l, sep - 1.0, l, sep + 1.0);
            b.add(Via, -l - 3.0, sep - 3.0, -l + 3.0, sep + 3.0);
            b.add(Via, l - 3.0, sep - 3.0, l + 3.0, sep + 3.0);
            b.optical(used, "in1", 180, sep);
            b.optical(used, "in2", 180, -sep);
            b.optical(used, "out1", 0, sep);
            b.optical(used, "out2", 0, -sep);
            Ok(b.c)
        }
        Kind::Snspd => {
            let (l, wn) = (q("length_um"), q("width_nm") / 1000.0);
            let mut b = B::new(l + 60.0, 70.0, o);
            let w = b.w;
            b.add(Waveguide, -w, -GUIDE / 2.0, -w + l + 40.0, GUIDE / 2.0);
            // hairpin on top of the guide
            let (x0, x1) = (-w + 30.0, -w + 30.0 + l);
            let y = 0.25;
            b.add(Nanowire, x0, y - wn / 2.0, x1, y + wn / 2.0);
            b.add(Nanowire, x0, -y - wn / 2.0, x1, -y + wn / 2.0);
            b.add(Nanowire, x1, -y - wn / 2.0, x1 + 0.3, y + wn / 2.0);
            // one lead runs to the ground plane, the other to the readout line
            b.add(Nanowire, x0 - 10.0, y - wn / 2.0, x0, 74.0);
            b.add(Nanowire, x0 - 10.0, -46.0, x0, -y + wn / 2.0);
            b.pin(used, "ro", 270, x0 - 5.0, 30.0);
            b.optical(used, "opt", 180, 0.0);
            Ok(b.c)
        }
        Kind::Grating => {
            let mut b = B::new(40.0, 30.0, o);
            let pitch = q("wavelength_nm") / 1000.0 / 1.8;
            b.poly(Waveguide, vec![[40.0, -GUIDE / 2.0], [40.0, GUIDE / 2.0], [4.0, 6.0], [4.0, -6.0]]);
            for i in 0..20 { let x = 3.0 - (i as f64 + 1.0) * pitch; b.add(Waveguide, ((x) * 1e3).round() / 1e3, -6.0, ((x + pitch * 0.5) * 1e3).round() / 1e3, 6.0); }
            b.optical(used, "opt", 0, 0.0);
            Ok(b.c)
        }
        Kind::Transducer => {
            let mut b = B::new(110.0, 90.0, o);
            // microwave capacitor, piezoelectric block and optomechanical beam in a row
            b.add(Epitaxy, -20.0, -4.0, 0.0, 4.0);
            b.add(Waveguide, 0.5, -0.25, 25.0, 0.25);
            b.poly(Waveguide, vec![[25.0, -0.25], [25.0, 0.25], [50.0, GUIDE / 2.0], [110.0, GUIDE / 2.0], [110.0, -GUIDE / 2.0], [50.0, -GUIDE / 2.0]]);
            b.add(Trench, -22.0, 8.0, 28.0, 14.0);
            b.add(Trench, -22.0, -14.0, 28.0, -8.0);
            b.pin(used, "mw", 180, 0.0, 88.0);
            b.optical(used, "opt", 0, 0.0);
            Ok(b.c)
        }
        Kind::CatQubit => {
            // storage island grounded through an asymmetric pair of junctions that make the two-photon exchange
            let l = q("size_um") / 2.0;
            let mut b = B::new(l + 60.0, 110.0, o);
            b.c.metal.push(rect(-l, -30.0, l, 30.0));
            b.c.probes.push(("island".into(), [0.0, 0.0]));
            let side = (q("ats_ic_na") * 1e-3).sqrt();
            for x in [-20.0, 20.0] { junction(&mut b.c, JjSite { at: [x, -30.0], dir: [0.0, -1.0], gap: 80.0 }, side, ["island".into(), String::new()]); }
            b.pin(used, "ro", 90, 60.0, 40.0);
            b.pin(used, "drive", 270, -60.0, 40.0);
            b.pin(used, "e", 0, 0.0, 30.0);
            b.pin(used, "w", 180, 0.0, 30.0);
            Ok(b.c)
        }
        Kind::ControlCpu | Kind::PulseDriver | Kind::Digitizer => {
            // footprint of a bonded chiplet; the die below carries only its bumps
            let s = q("side_um") / 2.0;
            let mut b = B::footprint(s, s, o);
            b.add(Chiplet, -s + 5.0, -s + 5.0, s - 5.0, s - 5.0);
            let names: &[(&'static str, i32, f64)] = match c.kind {
                Kind::ControlCpu => &[("p1", 90, -0.4), ("p2", 90, 0.4), ("p3", 270, -0.4), ("p4", 270, 0.4), ("bus", 0, 0.0), ("host", 180, 0.0)],
                Kind::PulseDriver => &[("p1", 90, -0.6), ("p2", 90, -0.2), ("p3", 90, 0.2), ("p4", 90, 0.6), ("bus", 180, 0.0)],
                _ => &[("in", 180, 0.0), ("bus", 0, 0.0)],
            };
            for (n, d, f) in names {
                let e = b.pin(used, n, *d, f * s, 60.0);
                if used.contains(*n) { b.disc(BumpPad, e[0], e[1], 6.0, 24); }
            }
            Ok(b.c)
        }
        _ => bad(format!("{}: not a block", c.id)),
    }
}
