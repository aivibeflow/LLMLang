//! Candidate declarations exercise metadata validation only. There are no
//! admitted C/Rust profile receipts in the maintained compiler package.
use llmlang_spg::{
    capabilities, load,
    source_profile::{inspect_bootstrap, registry_digest, BootstrapInspection, SourceTarget},
    structure_layout::TargetAbiProfile,
    target_scope, LoadOptions, Package, SUPPORTED_LANGUAGE_VERSIONS,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

#[test]
fn source_scope_is_exact_and_cannot_authorize_native_resolution() {
    for os in ["c-lang", "rust-lang", "js-lang"] {
        let target = SourceTarget::parse("", os).unwrap();
        assert_eq!(target.pair(), ("", os));
        for arch in ["x86_64", "wasm32", "generic"] {
            assert!(SourceTarget::parse(arch, os).is_err());
        }
        let mut queries = Vec::new();
        let selected = target
            .select(|arch, name| {
                queries.push((arch.to_owned(), name.to_owned()));
                Ok(Some(name.to_owned()))
            })
            .unwrap();
        assert_eq!(selected.as_deref(), Some(os));
        assert_eq!(queries, [("".to_owned(), os.to_owned())]);
        let fallback = target
            .select(|arch, name| {
                assert!(arch.is_empty());
                assert!(name.is_empty() || name == os);
                Ok(name.is_empty().then_some(1))
            })
            .unwrap();
        assert_eq!(fallback, Some(1));
        assert!(target_scope(&json!({"arch":"","os":os})).is_err());
        assert!(TargetAbiProfile::for_native_target(target.pair()).is_err());
        assert!(TargetAbiProfile::for_word_target(target.pair()).is_err());
    }
    for os in [
        "",
        "bootstrap",
        "C-lang",
        "rust",
        "linux",
        "wasi",
        " c-lang",
    ] {
        assert!(SourceTarget::parse("", os).is_err());
    }
    assert!(TargetAbiProfile::for_native_target(("x86_64", "linux")).is_ok());
}

#[test]
fn inspect_compiler_edition_without_admitting_a_build() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/bootstrap_rust_compiller");
    let package = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap();
    // Exercise the real mixed portable/native catalog. A native-only
    // selection cannot leak into the source profile through empty arch.
    let bindings = &package.tables["bindings"];
    let mut seen = (false, false);
    for row in bindings.values() {
        let lookup = |arch: &str, os: &str| {
            Ok(bindings.values().find(|candidate| {
                candidate["interface_hash"] == row["interface_hash"]
                    && candidate["version_hash"] == row["version_hash"]
                    && candidate["arch"] == arch
                    && candidate["os"] == os
            }))
        };
        let portable = lookup("", "").unwrap();
        for target in [SourceTarget::C, SourceTarget::Rust] {
            assert_eq!(target.select(lookup).unwrap(), portable);
        }
        if target_scope(row).unwrap() == ("", "") {
            seen.0 = true;
        } else if portable.is_none() {
            seen.1 = true;
        }
    }
    assert_eq!(seen, (true, true));
    let manifest = &package.manifest;
    let registry = hex::encode(Sha256::digest(
        serde_json::to_vec(&json!(["adr-076/v1", capabilities::NAMES])).unwrap(),
    ));
    assert_eq!(registry, registry_digest().unwrap());
    let member = |os: &str, extra: &str| {
        json!({
            "arch":"","os":os,
            "profile_digest":hex::encode(Sha256::digest(format!("test-declaration/{os}"))),
            "language_version":manifest.language_version,
            "language_component_registry_digest":manifest.language_component_registry_digest,
            "registry_digest":registry,
            "available_features":[extra,"lang.recursion","lang.type.i64","lang.type.u64"]
        })
    };
    let mut request = json!({
        "target_profile":"bootstrap",
        "members":[member("c-lang","lang.cleanup"),member("rust-lang","lang.indirect_call")],
        "allowlist":["lang.type.i64","lang.type.u64"]
    });
    let inspect = |input: &Value| inspect_bootstrap(&package, &serde_json::to_vec(input).unwrap());
    let original = inspect(&request).unwrap();
    let BootstrapInspection::Unsupported {
        declared_intersection,
        allowlist,
        metadata_digest,
    } = &original;
    assert_eq!(
        declared_intersection,
        &["lang.recursion", "lang.type.i64", "lang.type.u64"]
    );
    assert_eq!(allowlist, &["lang.type.i64", "lang.type.u64"]);
    // Independent encoding of the normalized C-first declaration.
    let mut hash = Sha256::new();
    hash.update(b"llmlang-source-profile-declaration/v1\0");
    hash.update(serde_json::to_vec(&request).unwrap());
    assert_eq!(metadata_digest, &hex::encode(hash.finalize()));
    request["members"].as_array_mut().unwrap().reverse();
    assert_eq!(inspect(&request).unwrap(), original);
    assert!(inspect_bootstrap(
        &Package::empty(manifest.clone()),
        &serde_json::to_vec(&request).unwrap()
    )
    .is_err());
    for (pointer, bad) in [
        ("/target_profile", json!("c-lang")),
        ("/members", json!([request["members"][0]])),
        ("/members/0/os", json!("c-lang")),
        ("/members/0/os", json!("js-lang")),
        ("/members/1/arch", json!("x86_64")),
        ("/members/1/profile_digest", json!("invalid")),
        ("/members/1/language_version", json!("")),
        (
            "/members/1/language_component_registry_digest",
            json!(registry),
        ),
        (
            "/members/0/registry_digest",
            json!(manifest.language_component_registry_digest),
        ),
        ("/members/0/available_features", json!([])),
        ("/members/1/available_features", json!(["lang.type.i64"])),
        ("/allowlist", json!(["lang.type.u64"])),
        ("/allowlist", json!(["lang.type.i64"])),
        ("/allowlist", json!(["lang.type.u64", "lang.type.i64"])),
        (
            "/allowlist",
            json!(["lang.type.i64", "lang.type.i64", "lang.type.u64"]),
        ),
        (
            "/allowlist",
            json!(["lang.cleanup", "lang.type.i64", "lang.type.u64"]),
        ),
        (
            "/allowlist",
            json!(["lang.type.i64", "lang.type.u64", "os.heap"]),
        ),
    ] {
        let mut changed = request.clone();
        *changed.pointer_mut(pointer).unwrap() = bad;
        assert!(inspect(&changed).is_err(), "{pointer}");
    }
    let mut changed = request.clone();
    changed["members"][0]["admitted"] = json!(true);
    assert!(inspect(&changed).is_err());
    let mut changed = request.clone();
    changed["allowlist"] = json!(declared_intersection);
    assert_ne!(inspect(&changed).unwrap(), original);
    request["members"][1]["profile_digest"] =
        json!(hex::encode(Sha256::digest(b"another declaration")));
    assert_ne!(inspect(&request).unwrap(), original);
}
