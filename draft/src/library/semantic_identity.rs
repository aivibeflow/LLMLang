//! Versioned identity primitives for the new SPG profile.
//! Inputs are already canonical semantic ASTs, not source strings.
use crate::{invalid, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn identity(domain: &str, value: &Value) -> Result<String> {
    let mut bytes = domain.as_bytes().to_vec();
    bytes.push(0);
    crate::record::canonical_json(value, &mut bytes)?;
    Ok(hex::encode(Sha256::digest(bytes)))
}

/// Hash a frontend-produced semantic AST. The caller must resolve binding
/// identities, normalize locals and validate semantic references first.
pub fn body_hash(ast: &Value) -> Result<String> {
    if !ast.is_object() && !ast.is_array() {
        return Err(invalid("expected structured canonical semantic AST"));
    }
    // Apply the same logical value restrictions as the existing record codec.
    crate::content_hash("canonical_ast", &json!({"ast": ast}))?;
    identity("llmlang-semantic-ast/v1", ast)
}

pub fn implementation_hash(signature: &str, body: &str, contract: &str, arch: &str, os: &str) -> Result<String> {
    for hash in [signature, body, contract] {
        crate::check_hash(hash)?;
    }
    if !crate::valid_binding_target(arch, os) {
        return Err(invalid("invalid implementation target scope"));
    }
    let mut input = json!({
        "function_signature_hash": signature,
        "body_hash": body,
        "provided_contract_hash": contract
    });
    if !arch.is_empty() || !os.is_empty() {
        input["arch"] = json!(arch);
        input["os"] = json!(os);
    }
    identity("llmlang-implementation/v2", &input)
}

/// Rebuildable derived index. Feed only admitted, visible objects; this
/// container does not itself enforce catalog authorization.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BodyIndex(BTreeMap<String, BTreeSet<String>>);

impl BodyIndex {
    pub fn insert(&mut self, body: &str, implementation: &str) -> Result<()> {
        crate::check_hash(body)?;
        crate::check_hash(implementation)?;
        self.0.entry(body.into()).or_default().insert(implementation.into());
        Ok(())
    }

    pub fn remove(&mut self, body: &str, implementation: &str) {
        if let Some(matches) = self.0.get_mut(body) {
            matches.remove(implementation);
            if matches.is_empty() {
                self.0.remove(body);
            }
        }
    }

    pub fn candidates(&self, body: &str) -> impl Iterator<Item = &str> {
        self.0.get(body).into_iter().flatten().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_object_order_and_target_scope() {
        let body = body_hash(&json!({"op":"return","value":42})).unwrap();
        assert_eq!(body, body_hash(&json!({"value":42,"op":"return"})).unwrap());
        assert_ne!(body, body_hash(&json!({"op":"return","value":43})).unwrap());
        assert!(body_hash(&json!("{ return 42; }")).is_err());
        let sig = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let portable = implementation_hash(&sig, &body, &contract, "", "").unwrap();
        let linux = implementation_hash(&sig, &body, &contract, "x86_64", "linux").unwrap();
        let mac = implementation_hash(&sig, &body, &contract, "aarch64", "macos").unwrap();
        assert_ne!(portable, linux);
        assert_ne!(linux, mac);
        let mut index = BodyIndex::default();
        for candidate in [&linux, &portable, &mac, &linux] {
            index.insert(&body, candidate).unwrap();
        }
        assert_eq!(index.candidates(&body).count(), 3);
        index.remove(&body, &linux);
        assert_eq!(index.candidates(&body).count(), 2);
    }
}
