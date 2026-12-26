//! Create a disposable negative control with intact indexes and run IDs.
//! Pass the original publication and a new output directory.
use llmlang_spg::{load, save, LoadOptions, SaveOptions};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let source = args.next().unwrap();
    let out = args.next().unwrap();
    assert!(!out.exists() && args.next().is_none());
    let mut package = load(&source, &["2.5.8.1.1"], LoadOptions::default()).unwrap();
    let runs = package.tables.get_mut("verification_runs").unwrap();
    let ids: Vec<_> = runs
        .iter()
        .filter(|(_, r)| r["certificate"]["format"] == "llmlang-sequence-valuation/v1")
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(ids.len(), 27);
    // One exact wire has two run rows. Damage only singletons so all
    // three changed rows must independently fall back to proof search.
    let ids: Vec<_> = ids
        .iter()
        .filter(|a| {
            ids.iter()
                .filter(|b| runs[*a]["certificate"] == runs[*b]["certificate"])
                .count()
                == 1
        })
        .cloned()
        .collect();
    assert_eq!(ids.len(), 25);
    // Exchange two complete proofs and invalidate the first witness of
    // a third while retaining its exact query prefix.
    let a = runs[&ids[0]]["certificate"].clone();
    let b = runs[&ids[1]]["certificate"].clone();
    assert_ne!(a, b);
    runs.get_mut(&ids[0]).unwrap()["certificate"] = b;
    runs.get_mut(&ids[1]).unwrap()["certificate"] = a;
    let payload = &mut runs.get_mut(&ids[2]).unwrap()["certificate"]["payload"];
    let mut encoded = payload.as_str().unwrap().to_owned();
    // The first witness starts at byte 65. Base64 positions 87 and 88
    // cover its low 6 and high 6 bits, leaving the prefix intact.
    encoded.replace_range(87..89, "//");
    *payload = encoded.into();
    save(&out, &package, SaveOptions::default()).unwrap();
    std::fs::copy(source.join("package.pb"), out.join("package.pb")).unwrap();
    std::fs::copy(
        source.join("function_features.pb"),
        out.join("function_features.pb"),
    )
    .unwrap();
    for id in &ids[..3] {
        println!("{id}")
    }
}
