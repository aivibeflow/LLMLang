//! Exchange witnesses across two real initializers, leaving each obligation intact.
use llmlang_spg::{load, save, LoadOptions, SaveOptions};
use std::path::PathBuf;
fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let src = args.next().unwrap();
    let dst = args.next().unwrap();
    assert!(args.next().is_none() && !dst.exists());
    let mut package = load(&src, &["2.5.8.1.1"], LoadOptions::default()).unwrap();
    let runs = package.tables.get_mut("verification_runs").unwrap();
    let mut proofs = runs.values_mut().filter(|r| r.get("certificate").is_some());
    let a = proofs.next().unwrap();
    let b = proofs.next().unwrap();
    assert!(proofs.next().is_none());
    assert_ne!(a["obligation_hash"], b["obligation_hash"]);
    assert_ne!(a["certificate"], b["certificate"]);
    std::mem::swap(&mut a["certificate"], &mut b["certificate"]);
    save(&dst, &package, SaveOptions::default()).unwrap();
    for name in ["package.pb", "function_features.pb"] {
        std::fs::copy(src.join(name), dst.join(name)).unwrap();
    }
    assert_eq!(load(&dst, &["2.5.8.1.1"], LoadOptions::default()).unwrap().tables, package.tables);
}
