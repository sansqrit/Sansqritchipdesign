//! Puts the icon into the Windows program. The linker takes compiled resources (.res) directly, so no resource compiler is needed.
use std::{env, fs, path::PathBuf};

/// Appends one resource. The first entry of a file is empty and has the number 0 for both type and name.
fn entry(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for id in [kind, name] {
        out.extend(0xffffu16.to_le_bytes());
        out.extend(id.to_le_bytes());
    }
    out.extend([0; 4]);
    if kind == 0 {
        out.extend([0; 12]);
        return;
    }
    out.extend(0x1010u16.to_le_bytes()); // may be moved and discarded
    out.extend(0x0409u16.to_le_bytes()); // language
    out.extend([0; 8]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

fn main() {
    let icon = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../assets/icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let ico = fs::read(&icon).expect("assets/icon.ico");
    let n = u16::from_le_bytes([ico[4], ico[5]]);
    let mut res = vec![];
    entry(&mut res, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for i in 0..n {
        // an entry ends with the position in the file; in a program it ends with the number of the picture
        let e = &ico[6 + 16 * i as usize..][..16];
        let word = |k: usize| u32::from_le_bytes(e[k..k + 4].try_into().unwrap()) as usize;
        entry(&mut res, 3, i + 1, &ico[word(12)..word(12) + word(8)]);
        group.extend(&e[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    entry(&mut res, 14, 1, &group);
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("icon.res");
    fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
