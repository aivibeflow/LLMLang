//! Regenerate all SPG frames and indices for three untrusted evidence controls.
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
        .filter(|(_, r)| r["certificate"]["format"] == "llmlang-sequence-fragments/v1")
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(ids.len(), 12);
    let cert = |i: usize| runs[&ids[i]]["certificate"].clone();
    let mut damaged = cert(0);
    let mut payload = damaged["payload"].as_str().unwrap().to_owned();
    let replacement = if payload.as_bytes()[88] == b'A' {
        "B"
    } else {
        "A"
    };
    payload.replace_range(88..89, replacement);
    damaged["payload"] = payload.into();
    let mut opaque = cert(2);
    opaque["format"] = "third-party/v1".into();
    opaque["payload"] = "AQID".repeat(4096).into();
    for (id, evidence) in ids.iter().zip([damaged, cert(3), opaque]) {
        runs.get_mut(id).unwrap()["certificate"] = evidence;
        println!("{id}");
    }
    save(&out, &package, SaveOptions::default()).unwrap();
    let reloaded = load(&out, &["2.5.8.1.1"], LoadOptions::default()).unwrap();
    assert_eq!(reloaded.tables, package.tables);
    let exported = out.with_extension("reexport");
    assert!(!exported.exists());
    save(&exported, &reloaded, SaveOptions::default()).unwrap();
    assert_eq!(
        std::fs::read(out.join("verification_runs.dump")).unwrap(),
        std::fs::read(exported.join("verification_runs.dump")).unwrap()
    );
    // The historical snapshot serializer omits only these empty optional tables.
    package
        .tables
        .retain(|k, v| !(v.is_empty() && matches!(k.as_str(), "constants" | "exports")));
    println!("{}", serde_json::to_string(&package.tables).unwrap());
}
