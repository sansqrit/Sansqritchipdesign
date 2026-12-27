//! Prints size and pin positions of every component at its default setting: useful when placing parts by hand.
use chip_core::{Component, Design, Kind, Options};

fn main() {
    for e in chip_layout::cells::LIBRARY {
        let c = Component { id: "X1".into(), kind: e.kind, x: 0.0, y: 0.0, rot: 0, shape: None, params: Default::default() };
        let mut d = Design::blank_hybrid("s", "s", 40_000.0, 40_000.0);
        d.components.push(Component { x: 20_000.0, y: 20_000.0, ..c.clone() });
        let size = chip_layout::elaborate(&d, &chip_core::Pdk::hybrid()).ok().and_then(|l| l.boxes.get("X1").copied()).unwrap_or_default().map(|v| v - 20_000.0);
        let pins: Vec<String> = chip_layout::possible_pins(&c, &Options::default()).iter().map(|p| format!("{}({:.0},{:.0},{})", p.p, p.at[0], p.at[1], p.dir)).collect();
        println!("{:?} box {:.0} {:.0} {:.0} {:.0}  {}", e.kind as Kind, size[0], size[1], size[2], size[3], pins.join(" "));
    }
}
