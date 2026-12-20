//! Inspect a saved U135 fixture in a separate process after measurement.

use llmlang_spg::selected_manifest::{SelectedManifest, SemanticRoot};
use llmlang_spg::{load, LoadOptions, SUPPORTED_LANGUAGE_VERSIONS};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[test]
#[ignore = "run separately on a saved large-SPG experiment package"]
fn audit_saved_package() {
    let path = PathBuf::from(std::env::var_os("LLMLANG_LARGE_SPG_AUDIT_PACKAGE").unwrap());
    let suite = std::env::var("LLMLANG_LARGE_SPG_SUITE").unwrap();
    let size = std::env::var("LLMLANG_LARGE_SPG_N")
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let package = load(&path, &SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap();
    assert!(package.is_unified_profile());
    let sizes: BTreeMap<_, _> = package
        .tables
        .iter()
        .map(|(name, rows)| (name.as_str(), rows.len()))
        .collect();
    let mut versions = package.tables["versions"].iter();
    let (version, record) = versions.next().expect("one selected publication");
    assert!(versions.next().is_none());
    let manifest: SelectedManifest =
        serde_json::from_value(record["selected_manifest"].clone()).unwrap();
    assert_eq!(&manifest.version_hash().unwrap(), version);
    let mut entries = manifest.roots.iter().filter_map(|root| match root {
        SemanticRoot::EntryPoint { impl_hash } => Some(impl_hash),
        _ => None,
    });
    let entry = entries.next().expect("one entry root");
    assert!(entries.next().is_none());
    assert!(package.tables["functions"].contains_key(entry));
    match suite.as_str() {
        "library" => {
            assert_eq!(sizes["functions"], size);
            assert_eq!(manifest.implementations.len(), size);
            assert_eq!(manifest.contract_requests.len(), size);
        }
        "migration" => {
            assert_eq!(sizes["functions"], size + 1);
            assert_eq!(sizes["imports"], 0);
        }
        _ => panic!("unknown U135 fixture suite {suite}"),
    }
    println!(
        "U135 package audit {}",
        json!({
            "suite": suite,
            "n": size,
            "table_rows": sizes,
            "version_hash": version,
            "entry_impl_hash": entry,
        })
    );
}
