//! Exchange witnesses across two real initializers, leaving each obligation intact.
use llmlang_spg::{load, save, LoadOptions, SaveOptions};
use std::path::PathBuf;
fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let src = args.next().unwrap();
    let dst = args.next().unwrap();
    let mode = args.next();
    assert!(args.next().is_none() && !dst.exists());
    let mut package = load(&src, &["2.5.8.1.1"], LoadOptions::default()).unwrap();
    let runs = package.tables.get_mut("verification_runs").unwrap();
    if let Some(mode) = mode {
        let keys = |format: &str| {
            runs.iter()
                .filter(|(_, r)| r["certificate"]["format"] == format)
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>()
        };
        let equations = keys("llmlang-sequence-valuation/v1");
        let state = keys("alethe/carcara-qf-lia-v1");
        assert_eq!((equations.len(), state.len()), (2, 6));
        let mut swap = |a: &str, b: &str| {
            let rows = &mut *runs;
            let first = rows[a]["certificate"].clone();
            let second = rows[b]["certificate"].clone();
            assert_ne!(first, second);
            rows.get_mut(a).unwrap()["certificate"] = second;
            rows.get_mut(b).unwrap()["certificate"] = first;
        };
        match mode.to_str().unwrap() {
            "roles" => swap(&equations[0], &state[0]),
            "stale" => swap(&equations[0], &equations[1]),
            "damaged" => {
                for id in state.iter().chain(&equations) {
                    let payload = &mut runs.get_mut(id).unwrap()["certificate"]["payload"];
                    let text = payload.as_str().unwrap();
                    *payload = text[..text.len() - 16].into();
                }
            }
            "large" => {
                for id in state {
                    let payload = &mut runs.get_mut(&id).unwrap()["certificate"]["payload"];
                    // Prefix complete proof text with 12 KiB of valid whitespace.
                    *payload =
                        format!("{}{}", "ICAg".repeat(4096), payload.as_str().unwrap()).into();
                }
            }
            _ => unreachable!(),
        }
    } else {
        let mut proofs = runs.values_mut().filter(|r| r.get("certificate").is_some());
        let a = proofs.next().unwrap();
        let b = proofs.next().unwrap();
        assert!(proofs.next().is_none());
        assert_ne!(a["obligation_hash"], b["obligation_hash"]);
        assert_ne!(a["certificate"], b["certificate"]);
        std::mem::swap(&mut a["certificate"], &mut b["certificate"]);
    }
    save(&dst, &package, SaveOptions::default()).unwrap();
    for name in ["package.pb", "function_features.pb"] {
        std::fs::copy(src.join(name), dst.join(name)).unwrap();
    }
    assert_eq!(
        load(&dst, &["2.5.8.1.1"], LoadOptions::default())
            .unwrap()
            .tables,
        package.tables
    );
}
