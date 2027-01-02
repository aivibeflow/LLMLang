//! ADR-075 identity of an explicitly selected publication, not of its catalog.
//!
//! The manifest is strictly typed (plan item 056, schema section 020): every
//! collection is a typed record with a defined key, canonical representation
//! and validation; arbitrary JSON objects are never valid members. The
//! canonical projection emits canonical UTF-8 JSON with sorted object keys
//! and collections sorted by their canonical encoded keys.
use crate::c_abi::CExport;
use crate::structure_layout::TargetAbiProfile;
use crate::{invalid, Result};
use crate::unified_imports::{Import, validate_imports};
use crate::semantic_identity::identity;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The VersionHash domain tag (plan item 021, specification U-VER-2).
pub(crate) const VERSION_HASH_DOMAIN: &str = "llmlang-selected-publication/v1";

/// The VersionHash of exact canonical projection bytes (U-VER-2). The bytes
/// must be the canonical JSON encoding of the projection, so the recomputed
/// hash matches [`SelectedManifest::version_hash`].
pub(crate) fn version_hash_bytes(bytes: &[u8]) -> String {
    crate::semantic_identity::identity_bytes(VERSION_HASH_DOMAIN, bytes)
}

/// The strict typed manifest (schema section 020). Deserialization rejects
/// unknown members, and every collection carries its exact record schema, so
/// the historical `Vec<Value>` members cannot appear on the wire.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedManifest {
    pub profile: String,
    pub implementations: Vec<String>,
    pub interfaces: Vec<String>,
    pub bindings: Vec<FunctionBinding>,
    pub structure_bindings: Vec<StructureBinding>,
    pub imports: Vec<Import>,
    pub exports: Vec<Export>,
    pub constants: Vec<String>,
    pub structures: Vec<String>,
    pub static_variables: Vec<SelectedStatic>,
    pub contract_requests: Vec<ContractRequest>,
    pub roots: Vec<SemanticRoot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedStatic {
    pub name: String,
    pub content_hash: String,
}

/// A selected function binding tuple: the exported interface, its target
/// scope and the selected implementation. The key is the interface hash,
/// architecture and OS (section 020); the enclosing version is stamped after
/// hashing and is not a record field.
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionBinding {
    pub interface_hash: String,
    pub arch: String,
    pub os: String,
    pub impl_hash: String,
}

/// A selected exact structure binding tuple: the bound structure name, its
/// target ABI profile and the exact selected type revision. The key is the
/// structure name and the target ABI profile (section 020).
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureBinding {
    pub structure_name: String,
    pub target_abi_profile: TargetAbiProfile,
    pub type_hash: String,
}

/// A selected native export tuple: the exported interface and its exact
/// canonical C declaration. The key is the interface hash (section 020).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Export {
    pub interface_hash: String,
    pub declaration: CExport,
}

/// A selected contract's exact request text set. The key is the contract
/// hash; the request texts are the sorted set of their exact occurrences
/// (section 020), so the BTreeSet collapses repeated occurrences.
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContractRequest {
    pub contract_hash: String,
    pub user_request_texts: BTreeSet<String>,
}

/// A tagged semantic root (section 020). The root role is persisted so the
/// closure validation recovers the explicit selection from the roots and
/// never promotes a claimed member to a root.
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SemanticRoot {
    EntryPoint { impl_hash: String },
    StructureType { type_hash: String },
    StructureLayout { layout_hash: String },
    /// An explicitly selected constant.
    Constant { constant_hash: String },
    /// An explicitly selected contract request. The exact request texts are
    /// carried by the contract_requests collection and must agree with the
    /// selected contract's own texts.
    ContractRequest { contract_hash: String },
}

fn hashes(input: &[String]) -> Result<BTreeSet<&str>> {
    let mut result = BTreeSet::new();
    for hash in input {
        crate::check_hash(hash)?;
        result.insert(hash.as_str());
    }
    Ok(result)
}

/// The canonical JSON bytes of a record's serialization: the full-record
/// identity and the sort key of the unkeyed `roots` collection (section 020).
fn record_bytes<T: Serialize>(record: &T) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    crate::record::canonical_json(&serde_json::to_value(record)?, &mut bytes)?;
    Ok(bytes)
}

/// Canonicalize a keyed collection of typed records (section 020): sort by
/// the canonical encoding of the key, collapse identical records and reject
/// conflicting records with the same key. The key closure returns the key
/// fields in their canonical key order.
fn typed_rows<T: Serialize>(
    input: &[T],
    key: impl Fn(&T) -> Result<Value>,
) -> Result<Vec<&T>> {
    use std::collections::btree_map::Entry;

    let mut result = std::collections::BTreeMap::new();
    for row in input {
        let mut key_bytes = Vec::new();
        crate::record::canonical_json(&key(row)?, &mut key_bytes)?;
        // A unique key needs only the borrowed row for the final projection.
        // Compare complete canonical records on collisions, retaining the
        // first encoding only if this key actually repeats.
        match result.entry(key_bytes) {
            Entry::Vacant(slot) => {
                slot.insert((row, None));
            }
            Entry::Occupied(mut slot) => {
                let (first, encoded) = slot.get_mut();
                if encoded.is_none() {
                    *encoded = Some(record_bytes(*first)?);
                }
                if encoded.as_ref() != Some(&record_bytes(row)?) {
                    return Err(invalid("conflicting selected row key"));
                }
            }
        }
    }
    Ok(result.into_values().map(|(row, _)| row).collect())
}

impl SelectedManifest {
    /// Membership and reference admission must be established by the graph
    /// resolver before publication. This projection does not perform that step.
    pub fn projection(&self) -> Result<Value> {
        if self.profile.is_empty() {
            return Err(invalid("missing semantic profile"));
        }
        // The manifest projection carries import slots without versions
        // (U-IMP-6, U-VER-5): the rows of a published package's IMPORTS
        // table carry the selected versions and enforce that requirement
        // (U-IMP-3) where the package is stored and read, never inside the
        // hashed manifest.
        validate_imports(&self.imports, false)?;
        let implementations = hashes(&self.implementations)?;
        let imports = typed_rows(&self.imports, |row| Ok(json!([&row.library, &row.kind])))?;
        let bindings = typed_rows(&self.bindings, |row| {
            Ok(json!([&row.interface_hash, &row.arch, &row.os]))
        })?;
        for row in &bindings {
            crate::check_hash(&row.interface_hash)?;
            crate::check_hash(&row.impl_hash)?;
            if !crate::valid_function_target(&row.arch, &row.os) {
                return Err(invalid("invalid selected function binding target"));
            }
        }
        let structure_bindings = typed_rows(&self.structure_bindings, |row| {
            Ok(json!([&row.structure_name, &row.target_abi_profile]))
        })?;
        for row in &structure_bindings {
            if row.structure_name.is_empty() || row.structure_name.contains(':') {
                return Err(invalid("invalid selected structure name"));
            }
            row.target_abi_profile.validate()?;
            crate::check_hash(&row.type_hash)?;
        }
        let exports = typed_rows(&self.exports, |row| Ok(json!([&row.interface_hash])))?;
        for row in &exports {
            crate::check_hash(&row.interface_hash)?;
            row.declaration.validate_declaration()?;
        }
        let contract_requests = typed_rows(&self.contract_requests, |row| {
            Ok(json!([&row.contract_hash]))
        })?;
        for row in &contract_requests {
            crate::check_hash(&row.contract_hash)?;
        }
        let roots = typed_rows(&self.roots, |root| Ok(serde_json::to_value(root)?))?;
        let mut has_entry = false;
        for root in &roots {
            match root {
                SemanticRoot::EntryPoint { impl_hash } => {
                    if has_entry || !implementations.contains(impl_hash.as_str()) {
                        return Err(invalid("expected a single entry point selecting a local implementation"));
                    }
                    has_entry = true;
                }
                SemanticRoot::StructureType { type_hash } => crate::check_hash(type_hash)?,
                SemanticRoot::StructureLayout { layout_hash } => crate::check_hash(layout_hash)?,
                SemanticRoot::Constant { constant_hash } => crate::check_hash(constant_hash)?,
                SemanticRoot::ContractRequest { contract_hash } => crate::check_hash(contract_hash)?,
            }
        }
        let mut statics = self.static_variables.clone();
        statics.sort_by(|a,b| a.name.cmp(&b.name));
        for slot in &statics {
            crate::check_hash(&slot.content_hash)?;
            if !crate::structure::identifier(&slot.name) { return Err(invalid("invalid selected static name")); }
        }
        if statics.windows(2).any(|p| p[0].name == p[1].name) {
            return Err(invalid("duplicate static variable name in selection"));
        }
        Ok(json!({
            "profile": self.profile,
            "implementations": implementations,
            "interfaces": hashes(&self.interfaces)?,
            "bindings": bindings,
            "structure_bindings": structure_bindings,
            "imports": imports.iter()
                .map(|row| json!({"library": row.library, "type": row.kind}))
                .collect::<Vec<_>>(),
            "exports": exports,
            "constants": hashes(&self.constants)?,
            "structures": hashes(&self.structures)?,
            "static_variables": statics,
            "contract_requests": contract_requests,
            "roots": roots,
        }))
    }

    /// Return the VersionHash and the exact projection used to compute it.
    /// Stamping and verification both need the ordered rows as well as the key.
    pub fn versioned_projection(&self) -> Result<(String, Value)> {
        let projection = self.projection()?;
        Ok((identity(VERSION_HASH_DOMAIN, &projection)?, projection))
    }

    pub fn version_hash(&self) -> Result<String> {
        self.versioned_projection().map(|(version, _)| version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unified_imports::ImportType;
    fn manifest() -> SelectedManifest {
        SelectedManifest {
            profile: "test-profile".into(),
            implementations: vec!["ab".repeat(32)],
            interfaces: vec!["cd".repeat(32)],
            bindings: vec![], structure_bindings: vec![],
            imports: vec![Import {library:"builtin".into(),kind:ImportType::NativePackage,version:Some("12".repeat(32))}],
            exports: vec![], constants: vec![], structures: vec![], static_variables: vec![],
            contract_requests: vec![], roots: vec![],
        }
    }

    fn typed_export(interface: &str, symbol: &str) -> Export {
        Export {
            interface_hash: interface.into(),
            declaration: CExport {
                abi: crate::LINUX_X86_64_C_ABI.into(),
                symbol: symbol.into(),
                signature: None,
            },
        }
    }

    #[test]
    fn version_excludes_pins_but_includes_semantic_selection() {
        let mut m = manifest();
        let initial = m.version_hash().unwrap();
        let original_imports = m.imports.clone();
        m.imports[0].version = Some("34".repeat(32));
        assert_eq!(initial, m.version_hash().unwrap());
        assert_ne!(original_imports, m.imports);
        m.exports.push(typed_export(&"cd".repeat(32), "llmlang_c_f"));
        let exported = m.version_hash().unwrap();
        assert_ne!(initial, exported);
        // The typed export record carries no version field at all: the
        // projection exposes exactly the interface hash and the declaration,
        // and the enclosing version is stamped only into the published row.
        assert_eq!(m.projection().unwrap()["exports"], json!([{
            "interface_hash": "cd".repeat(32),
            "declaration": {"abi": crate::LINUX_X86_64_C_ABI, "symbol": "llmlang_c_f"},
        }]));
        m.exports[0].declaration.symbol = "llmlang_c_g".into();
        assert_ne!(exported, m.version_hash().unwrap());
        // The optional typed C signature is part of the declaration identity.
        m.exports[0].declaration.symbol = "llmlang_c_f".into();
        m.exports[0].declaration.signature = Some(crate::c_abi::CSignature {
            parameters: vec![], result: None,
        });
        let signed = m.version_hash().unwrap();
        assert_ne!(exported, signed);
        m.exports[0].declaration.signature = None;
        assert_eq!(exported, m.version_hash().unwrap());
        m.exports[0].declaration.abi = "unknown".into();
        assert!(m.version_hash().is_err());
    }
    #[test]
    fn order_and_conflicting_keys() {
        let mut m = manifest();
        m.constants = vec!["11".repeat(32),"22".repeat(32)];
        let initial = m.version_hash().unwrap();
        m.constants.reverse();
        assert_eq!(initial, m.version_hash().unwrap());
        m.contract_requests.push(ContractRequest {
            contract_hash: "aa".repeat(32),
            user_request_texts: BTreeSet::from(["one".into(), " two ".into()]),
        });
        let requested = m.version_hash().unwrap();
        assert_ne!(initial, requested);
        // The request texts are the sorted set of their exact occurrences
        // (section 020): the same contract hash with the same text set is one
        // identical record and collapses.
        m.contract_requests.push(ContractRequest {
            contract_hash: "aa".repeat(32),
            user_request_texts: BTreeSet::from([" two ".into(), "one".into()]),
        });
        assert_eq!(requested, m.version_hash().unwrap());
        // The same contract hash with a different text set is a conflicting
        // key and fails instead of dropping a record.
        m.contract_requests[1].user_request_texts = BTreeSet::from(["two".into()]);
        assert!(m.version_hash().is_err());
        m.contract_requests.truncate(1);
        m.contract_requests[0].user_request_texts = BTreeSet::from(["one".into(), "two".into()]);
        assert_ne!(requested, m.version_hash().unwrap());
        assert_eq!(m.projection().unwrap()["contract_requests"], json!([{
            "contract_hash": "aa".repeat(32),
            "user_request_texts": ["one", "two"],
        }]), "the request texts are the sorted exact set");
    }

    #[test]
    fn function_bindings_require_exact_keys_and_registered_scopes() {
        let mut m = manifest();
        let row = FunctionBinding {
            interface_hash: "cd".repeat(32),
            arch: String::new(),
            os: "linux".into(),
            impl_hash: "ab".repeat(32),
        };
        m.bindings = vec![row.clone()];
        let selected = m.version_hash().unwrap();
        // Identical records with one key collapse.
        m.bindings.push(row.clone());
        assert_eq!(selected, m.version_hash().unwrap());
        // Conflicting records with one key fail.
        m.bindings[1].impl_hash = "12".repeat(32);
        assert!(m.version_hash().is_err());
        m.bindings = vec![row.clone()];
        m.bindings[0].arch = "made-up".into();
        assert!(m.version_hash().is_err());
        m.bindings = vec![row.clone()];
        m.bindings[0].impl_hash = "bad-hash".into();
        assert!(m.version_hash().is_err());
        m.bindings = vec![row];
        m.bindings[0].interface_hash = "bad-hash".into();
        assert!(m.version_hash().is_err());
    }

    #[test]
    fn structure_bindings_key_includes_the_abi_profile() {
        let mut m = manifest();
        let row = StructureBinding {
            structure_name: "Pair".into(),
            target_abi_profile: TargetAbiProfile {
                abi: crate::LINUX_X86_64_C_ABI.into(),
                version: 1,
            },
            type_hash: "ab".repeat(32),
        };
        m.structure_bindings = vec![row.clone()];
        let selected = m.version_hash().unwrap();
        m.structure_bindings.push(row);
        assert_eq!(selected, m.version_hash().unwrap());
        m.structure_bindings[1].type_hash = "ef".repeat(32);
        assert!(m.version_hash().is_err());
        m.structure_bindings[1].target_abi_profile.version = 2;
        assert_ne!(selected, m.version_hash().unwrap());
        m.structure_bindings[1].target_abi_profile.version = 0;
        assert!(m.version_hash().is_err());
    }

    #[test]
    fn roots_require_explicit_roles_and_a_selected_entry() {
        let mut m = manifest();
        let initial = m.version_hash().unwrap();
        let entry = SemanticRoot::EntryPoint { impl_hash: "ab".repeat(32) };
        let layout = SemanticRoot::StructureLayout { layout_hash: "ef".repeat(32) };
        m.roots = vec![entry.clone(), layout.clone()];
        let selected = m.version_hash().unwrap();
        assert_ne!(selected, initial);
        // Identical roots collapse by their full record, so a repeated entry
        // root is still one entry point.
        m.roots = vec![layout, entry.clone(), entry];
        assert_eq!(selected, m.version_hash().unwrap());

        // Two distinct entry points fail the single-entry rule even when both
        // select member implementations.
        m.implementations.push("ef".repeat(32));
        m.roots = vec![
            SemanticRoot::EntryPoint { impl_hash: "ab".repeat(32) },
            SemanticRoot::EntryPoint { impl_hash: "ef".repeat(32) },
        ];
        assert!(m.version_hash().is_err());
        // An entry point that selects a nonmember implementation fails.
        m.roots = vec![SemanticRoot::EntryPoint { impl_hash: "12".repeat(32) }];
        assert!(m.version_hash().is_err());
    }

    /// Every collection is typed (plan item 056): arbitrary JSON members,
    /// unknown fields and noncanonical documents fail the strict wire parse
    /// (U-VER-3) instead of being admitted as valid manifest content.
    #[test]
    fn typed_collections_reject_unknown_fields_on_the_wire() {
        let mut m = manifest();
        m.bindings.push(FunctionBinding {
            interface_hash: "cd".repeat(32),
            arch: String::new(), os: String::new(),
            impl_hash: "ab".repeat(32),
        });
        m.exports.push(typed_export(&"cd".repeat(32), "llmlang_c_f"));
        m.contract_requests.push(ContractRequest {
            contract_hash: "aa".repeat(32),
            user_request_texts: BTreeSet::from(["one".into()]),
        });
        m.roots.push(SemanticRoot::EntryPoint { impl_hash: "ab".repeat(32) });
        let document = m.projection().unwrap();

        let rejects = |broken: Value, why: &str| {
            assert!(
                crate::record::parse_unified_selected_manifest(&broken).is_err(),
                "{why} must fail the strict wire parse",
            );
        };
        // An unknown top-level member fails the strict manifest schema.
        let mut broken = document.clone();
        broken["unknown_member"] = json!([]);
        rejects(broken, "an unknown manifest member");
        // Unknown fields of every typed record fail the record schema.
        let mut broken = document.clone();
        broken["bindings"][0]["derived"] = json!([]);
        rejects(broken, "an unknown binding field");
        let mut broken = document.clone();
        broken["exports"][0]["declaration"]["derived"] = json!([]);
        rejects(broken, "an unknown export declaration field");
        let mut broken = document.clone();
        broken["imports"] = json!([{
            "library": "builtin", "type": "native_package", "derived": [],
        }]);
        rejects(broken, "an unknown import field");
        let mut broken = document.clone();
        broken["contract_requests"][0]["review_records"] = json!([]);
        rejects(broken, "a review record inside the request row");
        let mut broken = document.clone();
        broken["roots"][0]["derived"] = json!([]);
        rejects(broken, "an unknown root field");
        // An unknown root role fails the tagged root schema.
        let mut broken = document.clone();
        broken["roots"][0]["kind"] = json!("unknown_role");
        rejects(broken, "an unknown root role");
        // A null optional signature parses as absent, so the document is not
        // its own canonical projection (U-VER-3).
        let mut broken = document.clone();
        broken["exports"][0]["declaration"]["signature"] = Value::Null;
        rejects(broken, "a null optional signature");
        // An unsorted digest list or request text list is not the canonical
        // projection (U-VER-3).
        let mut broken = document.clone();
        broken["implementations"] = json!(["ef".repeat(32), "ab".repeat(32)]);
        rejects(broken, "an unsorted digest list");
        let mut broken = document.clone();
        broken["contract_requests"][0]["user_request_texts"] = json!(["b", "a"]);
        rejects(broken, "an unsorted request text list");
    }

    /// A populated typed manifest round-trips through the unified version-row
    /// parse: the canonical bytes are the exact U-VER-2 preimage and the
    /// strict parse returns the same typed manifest (U-VER-3).
    #[test]
    fn typed_manifest_round_trips_through_the_unified_version_row() {
        let mut m = manifest();
        m.bindings.push(FunctionBinding {
            interface_hash: "cd".repeat(32),
            arch: String::new(), os: String::new(),
            impl_hash: "ab".repeat(32),
        });
        m.structure_bindings.push(StructureBinding {
            structure_name: "Pair".into(),
            target_abi_profile: TargetAbiProfile {
                abi: "linux-x86_64-sysv".into(), version: 1,
            },
            type_hash: "ab".repeat(32),
        });
        let mut export = typed_export(&"cd".repeat(32), "llmlang_c_f");
        export.declaration.signature = Some(crate::c_abi::CSignature {
            parameters: vec![], result: None,
        });
        m.exports.push(export);
        m.contract_requests.push(ContractRequest {
            contract_hash: "aa".repeat(32),
            user_request_texts: BTreeSet::from(["one".into(), " two ".into()]),
        });
        m.roots.push(SemanticRoot::EntryPoint { impl_hash: "ab".repeat(32) });
        let version_hash = m.version_hash().unwrap();
        let document = m.projection().unwrap();
        let mut bytes = Vec::new();
        crate::record::canonical_json(&document, &mut bytes).unwrap();
        assert_eq!(version_hash_bytes(&bytes), version_hash);

        let (parsed, parsed_bytes) =
            crate::record::parse_unified_selected_manifest(&document).unwrap();
        assert_eq!(parsed_bytes, bytes);
        assert_eq!(parsed.projection().unwrap(), document);
        assert_eq!(parsed.version_hash().unwrap(), version_hash);
        assert_eq!(parsed.bindings, m.bindings);
        assert_eq!(parsed.structure_bindings, m.structure_bindings);
        assert_eq!(parsed.contract_requests, m.contract_requests);
        assert_eq!(parsed.roots, m.roots);
        assert_eq!(parsed.exports[0].interface_hash, m.exports[0].interface_hash);
        assert!(parsed.exports[0].declaration.signature.is_some());
    }
}
