//! Negative controls. Preserve role, obligation, ID and all other rows.
use llmlang_spg::{load, save, LoadOptions, SaveOptions};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let source = args.next().unwrap();
    let out = args.next().unwrap();
    let swap = args
        .next()
        .is_some_and(|s| s == std::path::Path::new("--swap"));
    assert!(!out.exists() && args.next().is_none());
    let mut package = load(&source, &["2.5.8.1.1"], LoadOptions::default()).unwrap();
    let runs = package.tables.get_mut("verification_runs").unwrap();
    let ids: Vec<_> = runs
        .iter()
        .filter(|(_, r)| r["certificate"]["format"] == "llmlang-u64-decimal/v1")
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(ids.len(), 3);
    let a = runs[&ids[0]]["certificate"].clone();
    if swap {
        let b = runs[&ids[1]]["certificate"].clone();
        assert_ne!(a, b);
        runs.get_mut(&ids[0]).unwrap()["certificate"] = b;
        runs.get_mut(&ids[1]).unwrap()["certificate"] = a;
    } else {
        let mut text = a["payload"].as_str().unwrap().to_owned();
        // Byte 66 starts at base64 position 88, past the exact key.
        let digit = if text.as_bytes()[88] == b'A' {
            "B"
        } else {
            "A"
        };
        text.replace_range(88..89, digit);
        runs.get_mut(&ids[0]).unwrap()["certificate"]["payload"] = text.into();
    }
    save(&out, &package, SaveOptions::default()).unwrap();
    for name in ["package.pb", "function_features.pb"] {
        std::fs::copy(source.join(name), out.join(name)).unwrap();
    }
    for id in &ids[..if swap { 2 } else { 1 }] {
        println!("{id}")
    }
}
