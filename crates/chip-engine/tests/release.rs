use chip_core::*;
use chip_engine::release::*;
use chip_engine::store::*;
use chip_engine::templates::*;
use std::io::{Cursor, Read, Write};

fn build(d: &Design, p: &Pdk, q: &Request) -> Result<Package> {
    let l = chip_layout::elaborate(d, p)?;
    let r = chip_verify::verify(d, p, &l);
    package(d, p, &l, &r, &chip_engine::analyze(d, p, &l), q)
}
fn repack(z: &[u8], f: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>, extra: Option<&str>) -> Vec<u8> {
    let mut a = zip::ZipArchive::new(Cursor::new(z)).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(vec![]));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..a.len() {
        let mut e = a.by_index(i).unwrap();
        let (n, mut v) = (e.name().unwrap().to_string(), vec![]);
        e.read_to_end(&mut v).unwrap();
        if let Some(v) = f(&n, v) { w.start_file(n.as_str(), o).unwrap(); w.write_all(&v).unwrap(); }
    }
    if let Some(n) = extra { w.start_file(n, o).unwrap(); }
    w.finish().unwrap().into_inner()
}

#[test]
fn package_is_reproducible_and_tamper_evident() {
    let (d, p) = (lattice("pair", "Pair", Lattice::Chain, 2, true).unwrap(), Pdk::demo());
    let a = build(&d, &p, &Request::review()).unwrap();
    assert_eq!(a.zip, build(&d, &p, &Request::review()).unwrap().zip);
    let c = check_package(&a.zip, true).unwrap();
    assert!(c.ok && c.rebuilt_identical == Some(true), "{c:?}");
    let bad = repack(&a.zip, |n, mut v| { if n == "layout.gds" { let k = v.len() / 2; v[k] ^= 1; } Some(v) }, None);
    assert!(check_package(&bad, false).unwrap().problems[0].contains("layout.gds"));
    assert!(!check_package(&repack(&a.zip, |n, v| (n != "pads.csv").then_some(v), None), false).unwrap().ok);
    assert!(!check_package(&repack(&a.zip, |_, v| Some(v), Some("extra.txt")), false).unwrap().ok);
    assert!(check_package(b"nope", false).is_err());
}

#[test]
fn gates_hold() {
    let d = lattice("one", "One", Lattice::Chain, 1, false).unwrap();
    let demo = Pdk::demo();
    let deck = "ab".repeat(32);
    let full = Request { stage: Stage::SubmissionApproved, run_id: "MPW-7".into(), deck_digest: deck.clone(), approval_reference: "CR-12".into(), foundry_receipt_reference: String::new() };
    // a demonstration process never leaves review, whatever is typed in
    assert!(build(&d, &demo, &full).is_err());
    let mut real = demo.clone();
    real.kind = PdkKind::Authorized;
    real.authorization = Some(Authorization { foundry: "Test fab".into(), agreement_reference: "A-1".into(), deck_sha256: deck });
    let ok = build(&d, &real, &full).unwrap();
    assert_eq!(ok.manifest["stage"], "submission_approved");
    for f in [|q: &mut Request| q.run_id.clear(), |q: &mut Request| q.deck_digest = "cd".repeat(32), |q: &mut Request| q.approval_reference = " ".into(), |q: &mut Request| q.stage = Stage::FoundryAccepted] {
        let mut q = full.clone();
        f(&mut q);
        assert!(build(&d, &real, &q).is_err());
    }
    // a design with an error can be packaged for review but not approved
    let mut broken = d.clone();
    broken.components.iter_mut().find(|c| c.id == "R1").unwrap().y -= 100.0;
    assert!(build(&broken, &real, &full).is_err());
    assert!(build(&broken, &real, &Request::review()).is_ok());
    // and the design must name the process it is built with
    real.revision = "2".into();
    assert!(build(&d, &real, &Request::review()).is_err());
}

#[test]
fn store_keeps_revisions_and_rejects_conflicts() {
    let root = std::env::temp_dir().join(format!("sansqrit-chip-test-{}", std::process::id()));
    let s = Store::open(&root).unwrap();
    let mut d = Design::blank("demo", "Demo", 5000.0, 5000.0);
    let a = s.save(&d, None).unwrap();
    assert!(matches!(s.save(&d, None), Err(StoreError::Conflict(_))));
    s.commit("demo", "first").unwrap();
    assert!(matches!(s.commit("demo", "again"), Err(StoreError::Conflict(_))));
    d.name = "Changed".into();
    let b = s.save(&d, Some(&a)).unwrap();
    assert!(matches!(s.save(&d, Some(&a)), Err(StoreError::Conflict(_))));
    assert_eq!(s.commit("demo", "").unwrap().number, 2);
    assert_eq!((s.list().unwrap()[0].revisions, s.load("demo").unwrap().digest()), (2, b));
    for id in ["..", "a/b", "_pdk", "", "c:x"] { assert!(matches!(s.load(id), Err(StoreError::Bad(_)))); }
    s.remove("demo").unwrap();
    assert!(s.list().unwrap().is_empty() && root.join("_trash").read_dir().unwrap().count() == 1);
    std::fs::remove_dir_all(&root).unwrap();
}