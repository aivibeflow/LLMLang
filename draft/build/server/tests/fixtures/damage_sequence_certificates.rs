//! Create a disposable negative control with intact indexes and run IDs.
//! Pass the original publication and a new output directory.
use llmlang_spg::{load, save, LoadOptions, SaveOptions};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let source = args.next().unwrap();
    let out = args.next().unwrap();
    let flag = args.next();
    let ground = flag.as_deref() == Some(std::path::Path::new("--ground"));
    let words = flag.as_deref() == Some(std::path::Path::new("--words"));
    let search = flag.as_deref() == Some(std::path::Path::new("--search"));
    let trim = flag.as_deref() == Some(std::path::Path::new("--trim"));
    let lane = flag.as_deref() == Some(std::path::Path::new("--lane"));
    let wrong_key = flag.as_deref() == Some(std::path::Path::new("--cstring-key"));
    let cstring = wrong_key || flag.as_deref() == Some(std::path::Path::new("--cstring"));
    let single = words || search || trim || lane || cstring;
    assert!(flag.is_none() || ground || single);
    assert!(!out.exists() && args.next().is_none());
    let mut package = load(&source, &["2.5.8.1.1"], LoadOptions::default()).unwrap();
    let runs = package.tables.get_mut("verification_runs").unwrap();
    let ids: Vec<_> = runs
        .iter()
        .filter(|(_, r)| r["certificate"]["format"] == "llmlang-sequence-fragments/v1")
        .filter(|(_, r)| {
            let text = r["certificate"]["payload"].as_str().unwrap().as_bytes();
            let digit = |i: usize| {
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
                    .iter()
                    .position(|c| *c == text[i])
                    .unwrap()
            };
            let selector = (digit(85) & 15) << 4 | digit(86) >> 2;
            if cstring {
                selector == 9
            } else if lane {
                selector == 8
            } else if trim {
                selector == 7
            } else if search {
                selector == 6
            } else if words {
                selector == 5
            } else if ground {
                selector == 4
            } else {
                selector < 4
            }
        })
        .map(|(id, _)| id.clone())
        .collect();
    // Damage only the active subjects when the archive also retains
    // certificates for the same wires under earlier runtime premises.
    let mut ids = ids;
    for (prior, current) in [
        ("f81f1981ade3baf401708edd9afa23655d8021f534151212c604079cc9db0708",
         "339898de7a7c5ed805da27f23172295c45c8bad9acb2a359b9cf3faf7ea331f9"),
        ("aa053cbfe0bb30792e22344f48c351885b3a5a04ec93be5c31d2d9ff71d12359",
         "1816c56901038a52a2ea1695528c83b863aa772dfe9b17fc61308f4498308211"),
        ("f5480599b118edf8a2ab7de24cdba13beb5373e013bf5621fc50941234b54615",
         "116646f37bfc90b5e835475c653bc154691765bebde43b0f8b8ed96ca90531e7"),
        ("339898de7a7c5ed805da27f23172295c45c8bad9acb2a359b9cf3faf7ea331f9",
         "c94d6c428c9cdde194b1662afac01be7f5dd6f5009a179192795c40b14e61be5"),
        ("1816c56901038a52a2ea1695528c83b863aa772dfe9b17fc61308f4498308211",
         "2b77fe49c69db589450d96abbd30b0057786fc6e7812b4f406c2f3b8e789eb2c"),
        ("116646f37bfc90b5e835475c653bc154691765bebde43b0f8b8ed96ca90531e7",
         "bc9956729d226ef88bc93a34c0539ba74da34d78abc59f2d29f2ce1a6d330dce"),
    ] {
        if ids.iter().any(|id| runs[id]["obligation_hash"] == current) {
            assert!(ids.iter().any(|id| runs[id]["obligation_hash"] == prior));
            ids.retain(|id| runs[id]["obligation_hash"] != prior);
        }
    }
    // Retain the historical trap context as a negative control.
    let ids = if cstring && matches!(ids.len(), 6 | 7) {
        let old = "2bb7afbaa41d165258ddcec41985b7aa72380b5a3d63340091fb6db450d5e5d2";
        let previous = "73269a7aed6c84b6213c937137c136178afd0c3824504baa64908efcfc0868b7";
        assert!(ids.iter().any(|k| runs[k]["obligation_hash"] == old));
        assert!(ids.iter().any(|k| runs[k]["obligation_hash"] == previous));
        assert!(ids.iter().any(|k| runs[k]["obligation_hash"] == "b153dcac3dc1a6c78524474f0c4bc6d48f6d47a90e445898685a1708957cfae6"));
        assert!(ids.iter().any(|k| runs[k]["obligation_hash"] == "f44c0373e79080a9f2571baeca6f4b7daab7b826d2b4fc0c1b0985370830fa44"));
        assert!(ids.iter().any(|k| runs[k]["obligation_hash"] == "3c62006c689c767e0b9feb9c4bc033a67fc3357d4d4654b1a270756407253dfa"));
        let current = "cc1bac2ad92a53bc313b3803fecc06cadfcfff788ac6ac64c5f84003c34c0bd2";
        let current = if ids.len() == 7 {
            assert!(ids.iter().any(|k| runs[k]["obligation_hash"] == current));
            "0af75fb35de38cbb0a8b4a27e12f42a67a0bc7a4d460d5bcdd1ff664925fcc73"
        } else { current };
        let now: Vec<_> = ids.into_iter().filter(|k| runs[k]["obligation_hash"] == current).collect();
        assert_eq!(now.len(), 1);
        now
    } else if single {
        assert_eq!(ids.len(), 1);
        ids
    } else if ground {
        assert!(matches!(ids.len(), 4 | 5));
        ids
    } else if ids.len() == 3 {
        // Linux stdlib. Two append obligations share the same wire.
        // Exchange distinct witnesses and damage the other copy.
        let mut ids = ids;
        if runs[&ids[0]]["certificate"] == runs[&ids[1]]["certificate"] {
            ids.swap(1, 2);
        }
        ids
    } else {
        assert_eq!(ids.len(), 18);
        // Framing. Choose three cut traces with a first derivation.
        let ids: Vec<_> = ids
            .into_iter()
            .filter(|id| runs[id]["certificate"]["payload"].as_str().unwrap().len() > 240)
            .collect();
        assert!(ids.len() >= 3);
        ids
    };
    // Exchange two complete proofs and invalidate the first branch size of
    // a third while retaining its exact query prefix.
    if !single {
        let a = runs[&ids[0]]["certificate"].clone();
        let b = runs[&ids[1]]["certificate"].clone();
        assert_ne!(a, b);
        runs.get_mut(&ids[0]).unwrap()["certificate"] = b;
        runs.get_mut(&ids[1]).unwrap()["certificate"] = a;
    }
    let count = if single || ground { ids.len() } else { 3 };
    let skip = if single { 0 } else { 2 };
    for id in &ids[skip..count] {
        let payload = &mut runs.get_mut(id).unwrap()["certificate"]["payload"];
        let mut encoded = payload.as_str().unwrap().to_owned();
        // For trim this invalidates the partition tags. Otherwise
        // the first branch starts at byte 65. Base64 positions 87 and 88
        // cover its low 6 and high 6 bits, leaving the prefix intact.
        if wrong_key {
            // Change just the first hex digit of the key from f to b.
            assert!(encoded.starts_with("Zm"));
            encoded.replace_range(..2, "Ym");
        } else {
            encoded.replace_range(87..89, "//");
        }
        *payload = encoded.into();
    }
    save(&out, &package, SaveOptions::default()).unwrap();
    std::fs::copy(source.join("package.pb"), out.join("package.pb")).unwrap();
    std::fs::copy(
        source.join("function_features.pb"),
        out.join("function_features.pb"),
    )
    .unwrap();
    for id in &ids[..count] {
        println!("{id}")
    }
}
