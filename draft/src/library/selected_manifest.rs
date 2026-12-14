//! ADR-075 identity of an explicitly selected publication, not of its catalog.
use crate::{invalid, Result};
use crate::unified_imports::{Import, validate_imports};
use crate::semantic_identity::identity;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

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

impl SelectedManifest {
    /// Membership and reference admission must be established by the graph
    /// resolver before publication. This projection does not perform that step.
    pub fn projection(&self) -> Result<Value> {
        if self.profile.is_empty() {
            return Err(invalid("missing semantic profile"));
        }
        validate_imports(&self.imports, true)?;
        let imports = self.imports.iter().map(|row| json!({"library":row.library,"type":row.kind})).collect::<Vec<_>>();
        Ok(json!({
            "profile": self.profile,
            "implementations": hashes(&self.implementations)?,
            "interfaces": hashes(&self.interfaces)?,
            "bindings": rows(&self.bindings, &["interface_hash","arch","os"], true)?,
            "structure_bindings": rows(&self.structure_bindings, &["structure_name","target_abi_profile"], true)?,
            "imports": rows(&imports, &["library","type"], false)?,
            "exports": rows(&self.exports, &["interface_hash"], true)?,
            "constants": hashes(&self.constants)?,
            "structures": hashes(&self.structures)?,
            "static_variables": hashes(&self.static_variables)?,
            "contract_requests": rows(&self.contract_requests, &["contract_hash"], false)?,
            "roots": rows(&self.roots, &[], false)?,
        }))
    }

    pub fn version_hash(&self) -> Result<String> {
        identity("llmlang-selected-publication/v1", &self.projection()?)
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
        m.exports.push(json!({"interface_hash":"cd".repeat(32),"version_hash":"old","declaration":{"symbol":"f"}}));
        let exported = m.version_hash().unwrap();
        assert_ne!(initial, exported);
        m.exports[0]["version_hash"] = json!("new");
        assert_eq!(exported, m.version_hash().unwrap());
        m.exports[0]["declaration"]["symbol"] = json!("g");
        assert_ne!(exported, m.version_hash().unwrap());
    }
    #[test]
    fn order_and_conflicting_keys() {
        let mut m = manifest();
        m.constants = vec!["11".repeat(32),"22".repeat(32)];
        let initial = m.version_hash().unwrap();
        m.constants.reverse();
        assert_eq!(initial, m.version_hash().unwrap());
        m.contract_requests = vec![json!({"contract_hash":"aa".repeat(32),"user_request_texts":["one"]})];
        assert_ne!(initial, m.version_hash().unwrap());
        m.contract_requests.push(json!({"contract_hash":"aa".repeat(32),"user_request_texts":["two"]}));
        assert!(m.version_hash().is_err());
    }
}
