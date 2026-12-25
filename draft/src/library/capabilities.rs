//! ADR-076 textual vocabulary. Registration does not grant availability.
pub const NAMES: &[&str] = &[
    "hw.interrupts",
    "hw.mmio",
    "hw.port_io",
    "lang.atomic.cas.16",
    "lang.atomic.cas.32",
    "lang.atomic.cas.64",
    "lang.atomic.cas.8",
    "lang.atomic.cas.bool",
    "lang.atomic.exchange.16",
    "lang.atomic.exchange.32",
    "lang.atomic.exchange.64",
    "lang.atomic.exchange.8",
    "lang.atomic.exchange.bool",
    "lang.atomic.fence",
    "lang.atomic.fetch.add.16",
    "lang.atomic.fetch.add.32",
    "lang.atomic.fetch.add.64",
    "lang.atomic.fetch.add.8",
    "lang.atomic.fetch.and.16",
    "lang.atomic.fetch.and.32",
    "lang.atomic.fetch.and.64",
    "lang.atomic.fetch.and.8",
    "lang.atomic.fetch.max_signed.16",
    "lang.atomic.fetch.max_signed.32",
    "lang.atomic.fetch.max_signed.64",
    "lang.atomic.fetch.max_signed.8",
    "lang.atomic.fetch.max_unsigned.16",
    "lang.atomic.fetch.max_unsigned.32",
    "lang.atomic.fetch.max_unsigned.64",
    "lang.atomic.fetch.max_unsigned.8",
    "lang.atomic.fetch.min_signed.16",
    "lang.atomic.fetch.min_signed.32",
    "lang.atomic.fetch.min_signed.64",
    "lang.atomic.fetch.min_signed.8",
    "lang.atomic.fetch.min_unsigned.16",
    "lang.atomic.fetch.min_unsigned.32",
    "lang.atomic.fetch.min_unsigned.64",
    "lang.atomic.fetch.min_unsigned.8",
    "lang.atomic.fetch.or.16",
    "lang.atomic.fetch.or.32",
    "lang.atomic.fetch.or.64",
    "lang.atomic.fetch.or.8",
    "lang.atomic.fetch.sub.16",
    "lang.atomic.fetch.sub.32",
    "lang.atomic.fetch.sub.64",
    "lang.atomic.fetch.sub.8",
    "lang.atomic.fetch.xor.16",
    "lang.atomic.fetch.xor.32",
    "lang.atomic.fetch.xor.64",
    "lang.atomic.fetch.xor.8",
    "lang.atomic.load.16",
    "lang.atomic.load.32",
    "lang.atomic.load.64",
    "lang.atomic.load.8",
    "lang.atomic.load.bool",
    "lang.atomic.store.16",
    "lang.atomic.store.32",
    "lang.atomic.store.64",
    "lang.atomic.store.8",
    "lang.atomic.store.bool",
    "lang.atomic.value.16",
    "lang.atomic.value.32",
    "lang.atomic.value.64",
    "lang.atomic.value.8",
    "lang.atomic.value.bool",
    "lang.cleanup",
    "lang.indirect_call",
    "lang.recursion",
    "lang.static.package",
    "lang.task_stackful",
    "lang.task_stackless",
    "lang.type.f16",
    "lang.type.f32",
    "lang.type.f64",
    "lang.type.f80",
    "lang.type.f8e4m3fn",
    "lang.type.f8e5m2",
    "lang.type.i64",
    "lang.type.u64",
    "lang.utf8.constant",
    "lang.vector.i16x8",
    "lang.vector.i32x4",
    "lang.vector.u8x16",
];

pub fn validate(names: &[String]) -> Result<(), String> {
    for name in names {
        if NAMES.binary_search(&name.as_str()).is_err() {
            return Err(format!("unknown only_features name {name:?}"));
        }
    }
    for pair in names.windows(2) {
        if pair[0] >= pair[1] {
            return Err(format!(
                "duplicate or unsorted only_features name {:?}",
                pair[1]
            ));
        }
    }
    Ok(())
}

pub(crate) fn check_rule(row: &serde_json::Value, unified: bool) -> super::Result<()> {
    if row["kind"] != "only_features" && row.get("allowed_features").is_none() {
        return Ok(());
    }
    if !unified
        || row["kind"] != "only_features"
        || ["predicate", "error_label", "check_boundary"]
            .iter()
            .any(|key| row.get(*key).is_some())
    {
        return Err(super::invalid(
            "expected unified only_features rule without predicate, boundary or label",
        ));
    }
    let names: Vec<String> = serde_json::from_value(row["allowed_features"].clone())
        .map_err(|_| super::invalid("expected only_features string array"))?;
    validate(&names).map_err(super::invalid)
}

use super::{invalid, Result as SpgResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Reconstructible secondary index. It is deliberately outside the unified
/// authoritative table set and does not contribute to publication identity.
pub const INDEX_FILE: &str = "function_features.pb";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub impl_hash: String,
    pub analysis_context_digest: String,
    pub status: String,
    pub direct_features: Option<Vec<String>>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FunctionFeatures {
    package_name: String,
    version_hash: String,
    registry_digest: String,
    rows: BTreeMap<String, Summary>,
}

impl FunctionFeatures {
    pub fn new(
        package_name: String,
        version_hash: String,
        registry_digest: String,
        summaries: Vec<Summary>,
    ) -> SpgResult<Self> {
        super::check_hash(&version_hash)?;
        super::check_hash(&registry_digest)?;
        let mut rows = BTreeMap::new();
        for row in summaries {
            super::check_hash(&row.impl_hash)?;
            super::check_hash(&row.analysis_context_digest)?;
            match (
                row.status.as_str(),
                &row.direct_features,
                row.diagnostics.is_empty(),
            ) {
                ("complete", Some(features), true) => validate(features).map_err(invalid)?,
                ("incomplete", None, false) if row.diagnostics.iter().all(|d| !d.is_empty()) => {}
                _ => return Err(invalid("inconsistent function feature status")),
            }
            let key = format!("{}:{}", row.impl_hash, row.analysis_context_digest);
            if rows.insert(key, row).is_some() {
                return Err(invalid("duplicate function feature key"));
            }
        }
        Ok(Self {
            package_name,
            version_hash,
            registry_digest,
            rows,
        })
    }

    pub fn rows(&self) -> &BTreeMap<String, Summary> {
        &self.rows
    }

    /// Compare the canonical wire image to a fresh derivation. This rejects
    /// unknown fields, stale contexts, reordered data and forged completeness.
    pub fn check_stored(&self, directory: &std::path::Path) -> SpgResult<()> {
        let path = directory.join(INDEX_FILE);
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
            Ok(meta) if !meta.is_file() => {
                return Err(invalid("invalid function feature index file"))
            }
            Ok(_) => {}
        }
        let bytes = super::read_metadata(&path)?;
        if bytes != super::encode_object(&serde_json::to_value(self)?)? {
            return Err(invalid("stale or noncanonical function feature index"));
        }
        Ok(())
    }
}

#[test]
fn function_features_index_is_canonical() {
    let summary = |id: &str| Summary {
        impl_hash: id.repeat(64),
        analysis_context_digest: "c".repeat(64),
        status: "complete".into(),
        direct_features: Some(vec!["lang.type.u64".into()]),
        diagnostics: vec![],
    };
    let index = |rows| FunctionFeatures::new("p".into(), "d".repeat(64), "e".repeat(64), rows);
    let left = index(vec![summary("a"), summary("b")]).unwrap();
    let right = index(vec![summary("b"), summary("a")]).unwrap();
    let encode =
        |i: &FunctionFeatures| super::encode_object(&serde_json::to_value(i).unwrap()).unwrap();
    assert_eq!(encode(&left), encode(&right));
    assert!(index(vec![summary("a"), summary("a")]).is_err());
    let mut row = summary("a");
    row.direct_features = Some(vec!["lang.type.u64".into(), "hw.mmio".into()]);
    assert!(index(vec![row.clone()]).is_err());
    row.direct_features = None;
    assert!(index(vec![row.clone()]).is_err());
    row.status = "incomplete".into();
    row.diagnostics.push("unclassified".into());
    assert!(index(vec![row]).is_ok());
}
