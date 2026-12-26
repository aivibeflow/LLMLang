//! Damage all old copies of one equation while leaving its sibling intact.
use llmlang_spg::{load, save, LoadOptions, SaveOptions};
use std::path::PathBuf;

fn main() {
    let mut paths = std::env::args_os().skip(1).map(PathBuf::from);
    let src = paths.next().unwrap();
    let dest = paths.next().unwrap();
    assert!(paths.next().is_none() && !dest.exists());
    let mut pkg = load(&src, &["2.5.8.1.1"], LoadOptions::default()).unwrap();
    let runs = pkg.tables.get_mut("verification_runs").unwrap();
    let wrong = runs
        .values()
        .find(|r| r["certificate"]["format"] == "llmlang-u64-decimal/v1")
        .unwrap()["certificate"]
        .clone();
    let mut count = 0;
    for row in runs.values_mut().filter(|r| {
        r["obligation_hash"] == "aa053cbfe0bb30792e22344f48c351885b3a5a04ec93be5c31d2d9ff71d12359"
            && r.get("certificate").is_some()
    }) {
        match count % 3 {
            0 => row["certificate"] = wrong.clone(),
            1 => {
                row["certificate"]["format"] = "third-party/v1".into();
                row["certificate"]["payload"] = "AQID".repeat(4096).into();
            }
            _ => {
                let text = row["certificate"]["payload"].as_str().unwrap();
                row["certificate"]["payload"] = text[..text.len() - 4].into();
            }
        }
        count += 1;
    }
    assert_eq!(count, 6);
    save(&dest, &pkg, SaveOptions::default()).unwrap();
    for name in ["package.pb", "function_features.pb"] {
        std::fs::copy(src.join(name), dest.join(name)).unwrap();
    }
    assert_eq!(
        load(&dest, &["2.5.8.1.1"], LoadOptions::default())
            .unwrap()
            .tables,
        pkg.tables
    );
}
