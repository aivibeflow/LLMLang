//! ADR-075 identity of an explicitly selected publication, not of its catalog.
use crate::c_abi::CExport;
use crate::structure_layout::TargetAbiProfile;
use crate::{invalid, Result};
use crate::unified_imports::{Import, validate_imports};
use crate::semantic_identity::identity;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedManifest {
    pub profile: String,
    pub implementations: Vec<String>,
    pub interfaces: Vec<String>,
    pub bindings: Vec<Value>,
    pub structure_bindings: Vec<Value>,
    pub imports: Vec<Import>,
    pub exports: Vec<Value>,
    pub constants: Vec<String>,
    pub structures: Vec<String>,
    pub static_variables: Vec<String>,
    pub contract_requests: Vec<Value>,
    pub roots: Vec<Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FunctionBinding {
    interface_hash: String,
    arch: String,
    os: String,
    impl_hash: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StructureBinding {
    structure_name: String,
    target_abi_profile: TargetAbiProfile,
    type_hash: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    interface_hash: String,
    declaration: CExport,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractRequests {
    contract_hash: String,
    user_request_texts: BTreeSet<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum SemanticRoot {
    EntryPoint { impl_hash: String },
    StructureType { type_hash: String },
    StructureLayout { layout_hash: String },
    /// An explicitly selected constant. The root role is persisted so the
    /// closure validation recovers the explicit selection from the roots and
    /// never promotes a claimed constant to a root.
    Constant { constant_hash: String },
    /// An explicitly selected contract request. The root persists the role;
    /// the exact request texts are carried by the contract_requests
    /// collection and must agree with the selected contract's own texts.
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

/// Canonicalize a collection of explicitly selected rows by their semantic keys.
/// Reject conflicting keys rather than silently dropping a row.
fn rows(input: &[Value], keys: &[&str], strip_version: bool) -> Result<Vec<Value>> {
    let mut result = std::collections::BTreeMap::new();
    for row in input {
        let mut fields = row.as_object().ok_or_else(|| invalid("selected row must be an object"))?.clone();
        if strip_version {
            fields.remove("version_hash");
            fields.remove("versionHash");
        }
        let row = Value::Object(fields);
        let mut key = Vec::new();
        if keys.is_empty() {
            crate::record::canonical_json(&row, &mut key)?;
        } else {
            let parts = keys.iter().map(|name| row.get(*name).cloned().ok_or_else(|| invalid(format!("missing selected key {name}")))).collect::<Result<Vec<_>>>()?;
            crate::record::canonical_json(&json!(parts), &mut key)?;
        }
        if let Some(old) = result.insert(key, row.clone()) {
            if old != row {
                return Err(invalid("conflicting selected row key"));
            }
        }
    }
    Ok(result.into_values().collect())
}

fn versioned_rows<T: DeserializeOwned + Serialize>(
    input: &[Value],
    keys: &[&str],
    validate: impl Fn(&T) -> Result<()>,
) -> Result<Vec<Value>> {
    let rows = rows(input, keys, true)?;
    for row in &rows {
        let typed: T = serde_json::from_value(row.clone())?;
        validate(&typed)?;
        if serde_json::to_value(typed)? != *row {
            return Err(invalid("noncanonical selected row"));
        }
    }
    Ok(rows)
}

fn contract_requests(input: &[Value]) -> Result<Vec<Value>> {
    let mut canonical = Vec::with_capacity(input.len());
    for row in input {
        let requests: ContractRequests = serde_json::from_value(row.clone())?;
        crate::check_hash(&requests.contract_hash)?;
        canonical.push(serde_json::to_value(requests)?);
    }
    rows(&canonical, &["contract_hash"], false)
}

fn semantic_roots(input: &[Value], implementations: &BTreeSet<&str>) -> Result<Vec<Value>> {
    let rows = rows(input, &[], false)?;
    let mut has_entry = false;
    for row in &rows {
        let root: SemanticRoot = serde_json::from_value(row.clone())?;
        match root {
            SemanticRoot::EntryPoint { impl_hash } => {
                if has_entry || !implementations.contains(impl_hash.as_str()) {
                    return Err(invalid("expected a single entry point selecting a local implementation"));
                }
                has_entry = true;
            }
            SemanticRoot::StructureType { type_hash } => crate::check_hash(&type_hash)?,
            SemanticRoot::StructureLayout { layout_hash } => crate::check_hash(&layout_hash)?,
            SemanticRoot::Constant { constant_hash } => crate::check_hash(&constant_hash)?,
            SemanticRoot::ContractRequest { contract_hash } => crate::check_hash(&contract_hash)?,
        }
    }
    Ok(rows)
}

impl SelectedManifest {
    /// Membership and reference admission must be established by the graph
    /// resolver before publication. This projection does not perform that step.
    pub fn projection(&self) -> Result<Value> {
        if self.profile.is_empty() {
            return Err(invalid("missing semantic profile"));
        }
        // The manifest projection carries import slots without versions
        // (U-IMP-6, U-VER-5): the rows of a published snapshot's IMPORTS
        // table carry the selected versions and enforce that requirement
        // (U-IMP-3) where the snapshot is stored and read, never inside the
        // hashed manifest.
        validate_imports(&self.imports, false)?;
        let implementations = hashes(&self.implementations)?;
        let imports = self.imports.iter().map(|row| json!({"library":row.library,"type":row.kind})).collect::<Vec<_>>();
        let bindings = versioned_rows(&self.bindings, &["interface_hash", "arch", "os"], |row: &FunctionBinding| {
            crate::check_hash(&row.interface_hash)?;
            crate::check_hash(&row.impl_hash)?;
            if !crate::valid_binding_target(&row.arch, &row.os) {
                return Err(invalid("invalid selected function binding target"));
            }
            Ok(())
        })?;
        let structure_bindings = versioned_rows(
            &self.structure_bindings, &["structure_name", "target_abi_profile"], |row: &StructureBinding| {
                if row.structure_name.is_empty() || row.structure_name.contains(':') {
                    return Err(invalid("invalid selected structure name"));
                }
                row.target_abi_profile.validate()?;
                crate::check_hash(&row.type_hash)
            },
        )?;
        let exports = versioned_rows(&self.exports, &["interface_hash"], |row: &Export| {
            crate::check_hash(&row.interface_hash)?;
            row.declaration.validate_declaration()
        })?;
        Ok(json!({
            "profile": self.profile,
            "implementations": implementations,
            "interfaces": hashes(&self.interfaces)?,
            "bindings": bindings,
            "structure_bindings": structure_bindings,
            "imports": rows(&imports, &["library","type"], false)?,
            "exports": exports,
            "constants": hashes(&self.constants)?,
            "structures": hashes(&self.structures)?,
            "static_variables": hashes(&self.static_variables)?,
            "contract_requests": contract_requests(&self.contract_requests)?,
            "roots": semantic_roots(&self.roots, &implementations)?,
        }))
    }

    pub fn version_hash(&self) -> Result<String> {
        identity(VERSION_HASH_DOMAIN, &self.projection()?)
    }

    /// Identity of the selected manifest plus exact import pins; not the
    /// complete SPG snapshot identity (which also includes other state).
    pub fn pinned_selection_hash(&self) -> Result<String> {
        let imports = self.imports.iter().map(serde_json::to_value).collect::<std::result::Result<Vec<_>, _>>()?;
        identity("llmlang-pinned-selection/v1", &json!({
            "selection": self.projection()?,
            "imports": rows(&imports, &["library","type"], false)?,
        }))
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
    #[test]
    fn version_excludes_pins_but_includes_semantic_selection() {
        let mut m = manifest();
        let initial = m.version_hash().unwrap();
        let pinned = m.pinned_selection_hash().unwrap();
        m.imports[0].version = Some("34".repeat(32));
        assert_eq!(initial, m.version_hash().unwrap());
        assert_ne!(pinned, m.pinned_selection_hash().unwrap());
        m.exports.push(json!({
            "interface_hash": "cd".repeat(32),
            "version_hash": "old",
            "declaration": {"abi": crate::LINUX_X86_64_C_ABI, "symbol": "llmlang_c_f"},
        }));
        let exported = m.version_hash().unwrap();
        assert_ne!(initial, exported);
        m.exports[0]["version_hash"] = json!("new");
        assert_eq!(exported, m.version_hash().unwrap());
        m.exports[0]["declaration"]["symbol"] = json!("llmlang_c_g");
        assert_ne!(exported, m.version_hash().unwrap());
        m.exports[0]["declaration"]["signature"] = Value::Null;
        assert!(m.version_hash().is_err());
        m.exports[0]["declaration"] = json!({"abi":"unknown","symbol":"llmlang_c_g"});
        assert!(m.version_hash().is_err());
    }
    #[test]
    fn order_and_conflicting_keys() {
        let mut m = manifest();
        m.constants = vec!["11".repeat(32),"22".repeat(32)];
        let initial = m.version_hash().unwrap();
        m.constants.reverse();
        assert_eq!(initial, m.version_hash().unwrap());
        m.contract_requests = vec![json!({
            "contract_hash":"aa".repeat(32), "user_request_texts":["one", " two "],
        })];
        let requested = m.version_hash().unwrap();
        assert_ne!(initial, requested);
        m.contract_requests.push(json!({
            "contract_hash":"aa".repeat(32), "user_request_texts":[" two ", "one", "one"],
        }));
        assert_eq!(requested, m.version_hash().unwrap());
        m.contract_requests.push(json!({"contract_hash":"aa".repeat(32),"user_request_texts":["two"]}));
        assert!(m.version_hash().is_err());
        m.contract_requests.truncate(1);
        m.contract_requests[0]["user_request_texts"] = json!(["one", "two"]);
        assert_ne!(requested, m.version_hash().unwrap());
        m.contract_requests[0]["review_records"] = json!([]);
        assert!(m.version_hash().is_err());
    }

    #[test]
    fn function_bindings_require_exact_keys_and_registered_scopes() {
        let mut m = manifest();
        let row = json!({
            "version_hash": "11".repeat(32),
            "interface_hash": "cd".repeat(32),
            "impl_hash": "ab".repeat(32),
            "arch": "",
            "os": "linux",
        });
        m.bindings = vec![row.clone()];
        let selected = m.version_hash().unwrap();
        m.bindings[0]["version_hash"] = json!("22".repeat(32));
        m.bindings.push(row.clone());
        assert_eq!(selected, m.version_hash().unwrap());

        m.bindings[1]["impl_hash"] = json!("12".repeat(32));
        assert!(m.version_hash().is_err());
        for (field, invalid) in [
            ("arch", "made-up"),
            ("impl_hash", "bad-hash"),
            ("derived", "unknown"),
        ] {
            m.bindings = vec![row.clone()];
            m.bindings[0][field] = json!(invalid);
            assert!(m.version_hash().is_err());
        }
    }

    #[test]
    fn structure_bindings_key_includes_the_abi_profile() {
        let mut m = manifest();
        let row = json!({
            "structure_name": "Pair",
            "target_abi_profile": {"abi": crate::LINUX_X86_64_C_ABI, "version": 1},
            "type_hash": "ab".repeat(32),
        });
        m.structure_bindings = vec![row.clone()];
        let selected = m.version_hash().unwrap();
        m.structure_bindings.push(row);
        assert_eq!(selected, m.version_hash().unwrap());
        m.structure_bindings[1]["type_hash"] = json!("ef".repeat(32));
        assert!(m.version_hash().is_err());
        m.structure_bindings[1]["target_abi_profile"]["version"] = json!(2);
        assert_ne!(selected, m.version_hash().unwrap());
        m.structure_bindings[1]["target_abi_profile"]["version"] = json!(0);
        assert!(m.version_hash().is_err());
    }

    #[test]
    fn roots_require_explicit_roles_and_a_selected_entry() {
        let mut m = manifest();
        let initial = m.version_hash().unwrap();
        let entry = json!({"kind": "entry_point", "impl_hash": "ab".repeat(32)});
        let layout = json!({"kind": "structure_layout", "layout_hash": "ef".repeat(32)});
        m.roots = vec![entry.clone(), layout.clone()];
        let selected = m.version_hash().unwrap();
        assert_ne!(selected, initial);
        m.roots = vec![layout, entry.clone(), entry];
        assert_eq!(selected, m.version_hash().unwrap());

        m.roots[0]["kind"] = json!("unknown_role");
        assert!(m.version_hash().is_err());
        m.roots.remove(0);
        m.implementations.push("ef".repeat(32));
        m.roots[1]["impl_hash"] = json!("ef".repeat(32));
        assert!(m.version_hash().is_err());
        m.roots.remove(0);
        m.roots[0]["impl_hash"] = json!("12".repeat(32));
        assert!(m.version_hash().is_err());
    }
}
