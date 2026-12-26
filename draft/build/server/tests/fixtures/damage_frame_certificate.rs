//! Isolated import controls. Keep the exact casing, obligation, run and all other rows.
use llmlang_spg::{load, save, LoadOptions, SaveOptions};
use std::path::PathBuf;
fn main() {
    let [archive, stdlib, bad, swap]: [PathBuf; 4] = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    let read = |path: &PathBuf| load(path, &["2.5.8.1.1"], LoadOptions::default()).unwrap();
    let mut package = read(&archive);
    let ids: Vec<_> = package.tables["verification_runs"]
        .iter()
        .filter(|(_, r)| r["certificate"]["format"] == "llmlang-frame-offsets/v1")
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(ids.len(), 1);
    let id = &ids[0];
    let mut cert = package.tables["verification_runs"][id]["certificate"].clone();
    let mut text = cert["payload"].as_str().unwrap().to_owned();
    // Keep the key intact. Flip a base64 digit inside the offset trace.
    let digit = if text.as_bytes()[168] == b'A' {
        "B"
    } else {
        "A"
    };
    text.replace_range(168..169, digit);
    cert["payload"] = text.into();
    let role = read(&stdlib).tables["verification_runs"]
        .values()
        .find(|r| r["certificate"]["format"] == "llmlang-u64-decimal/v1")
        .unwrap()["certificate"]
        .clone();
    for (dest, certificate) in [(bad, cert), (swap, role)] {
        assert!(!dest.exists());
        package
            .tables
            .get_mut("verification_runs")
            .unwrap()
            .get_mut(id)
            .unwrap()["certificate"] = certificate;
        save(&dest, &package, SaveOptions::default()).unwrap();
        for name in ["package.pb", "function_features.pb"] {
            if archive.join(name).exists() {
                std::fs::copy(archive.join(name), dest.join(name)).unwrap();
            }
        }
    }
}
