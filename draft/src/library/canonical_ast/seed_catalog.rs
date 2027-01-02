//! The current framing program recognizes ADR-016 stage-0 data. Its
//! transition proofs check the recognized wire constants against this
//! independently approved catalog. The package loader and current dispatch
//! resolve dependencies through the selected publications.
use crate::{invalid, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    renderer: [usize; 2],
    snapshots: BTreeMap<String, String>,
    dependencies: [String; 3],
    entry: String,
    profiles: [Value; 5],
    platform: usize,
    records: usize,
}

fn decode(bytes: &[u8], expected: &str) -> Result<Catalog> {
    let bad = || invalid("invalid approved historical catalog");
    if bytes.len() > 65536 || format!("{:x}", Sha256::digest(bytes)) != expected {
        return Err(bad());
    }
    let seed: Catalog = serde_json::from_slice(bytes)?;
    let path = |name: &str| {
        !name.is_empty()
            && name
                .split('.')
                .all(|word| syn::parse_str::<syn::Ident>(word).is_ok_and(|id| id == word))
    };
    for (name, key) in &seed.snapshots {
        if !path(name) {
            return Err(bad());
        }
        crate::check_hash(key)?;
    }
    let mut unique = std::collections::BTreeSet::new();
    for name in seed.dependencies.iter().chain([&seed.entry]) {
        if !seed.snapshots.contains_key(name) || !unique.insert(name) {
            return Err(bad());
        }
    }
    if seed.platform == seed.records
        || seed.renderer[0] == seed.renderer[1]
        || [
            seed.platform,
            seed.records,
            seed.renderer[0],
            seed.renderer[1],
        ]
        .into_iter()
        .any(|i| i >= seed.dependencies.len())
        || seed.profiles.iter().any(|profile| {
            profile.as_object().is_none_or(|deps| {
                deps.iter().any(|(slot, pin)| {
                    !seed.dependencies.contains(slot) || pin.as_str().is_none_or(str::is_empty)
                })
            })
        })
    {
        return Err(bad());
    }
    Ok(seed)
}

// Rebuilding framing proofs requires the operator's approval for the profile
// tails, bundle members and record namespaces encoded in the recognizers.
// Dispatch also checks bundle bytes against the actual selected provider.
fn get() -> Result<&'static Catalog> {
    use std::io::Read;
    static SEED: OnceLock<Option<Catalog>> = OnceLock::new();
    SEED.get_or_init(|| {
        let path = std::path::PathBuf::from(std::env::var_os("LLMLANG_STAGE0_CATALOG")?);
        let digest = std::env::var("LLMLANG_STAGE0_CATALOG_SHA256").ok()?;
        if !path.is_absolute() || !path.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .ok()?
            .take(65537)
            .read_to_end(&mut bytes)
            .ok()?;
        decode(&bytes, &digest).ok()
    })
    .as_ref()
    .ok_or_else(|| invalid("missing or unapproved historical stage-0 catalog"))
}

pub(super) fn profiles_match(actual: &BTreeMap<u64, Vec<u8>>) -> bool {
    let Ok(seed) = get() else { return false };
    let profiles = &seed.profiles;
    actual.len() == profiles.len()
        && profiles
            .iter()
            .enumerate()
            .all(|(i, deps)| actual.get(&(i as u64)) == Some(&format!("{deps}}}\n").into_bytes()))
}

pub(super) fn catalog_matches(prefix: &[u8], suffix: &[u8]) -> bool {
    let Ok(seed) = get() else { return false };
    let members = seed
        .dependencies
        .each_ref()
        .map(|path| (path.as_str(), seed.snapshots[path].as_str()));
    bundle_bytes_match(prefix, suffix, &seed.entry, &members)
}

/// The bundle format is shared, but a current dispatch is checked against
/// its own catalog provider, independent of the historical seed.
pub(super) fn bundle_bytes_match(
    prefix: &[u8],
    suffix: &[u8],
    entry: &str,
    members: &[(&str, &str)],
) -> bool {
    let first = format!(
        r#"{{"profile":"llmlang.stage0.linux-x86_64.v1","package":{{"path":"{entry}","snapshot_id":""#
    );
    let dependencies = members
        .iter()
        .map(|(path, pin)| json!({"path":path,"snapshot_id":pin}))
        .collect::<Vec<_>>();
    let tail = format!("\"}},\"dependencies\":{}}}", json!(dependencies));
    prefix == first.as_bytes() && suffix == tail.as_bytes()
}

pub(super) fn records_prefix() -> Result<String> {
    let seed = get()?;
    Ok(format!("{}.", seed.dependencies[seed.records]))
}

pub(super) fn platform_prefix() -> Result<String> {
    let seed = get()?;
    Ok(format!("{}.", seed.dependencies[seed.platform]))
}

#[cfg(test)]
pub(crate) fn historical_renderer_links() -> String {
    let seed: Catalog =
        serde_json::from_str(include_str!("../../../spec/adr016-seed.json")).unwrap();
    seed.renderer
        .map(|i| seed.snapshots[&seed.dependencies[i]].as_str())
        .concat()
}

#[test]
fn historical_proofs_require_the_approved_bytes_and_valid_slots() {
    let bytes = include_bytes!("../../../spec/adr016-seed.json");
    let pin = format!("{:x}", Sha256::digest(bytes));
    assert!(decode(bytes, &pin).is_ok());
    let mut other: Value = serde_json::from_slice(bytes).unwrap();
    other["records"] = json!(3);
    let altered = serde_json::to_vec(&other).unwrap();
    assert!(decode(&altered, &pin).is_err());
    assert!(decode(&altered, &format!("{:x}", Sha256::digest(&altered))).is_err());
}
