//! Versioned identity primitives for the new SPG profile.
//! Inputs are already canonical semantic ASTs, not source strings.
use crate::{invalid, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn identity(domain: &str, value: &Value) -> Result<String> {
    let mut bytes = Vec::new();
    crate::record::canonical_json(value, &mut bytes)?;
    Ok(identity_bytes(domain, &bytes))
}

pub(crate) fn identity_bytes(domain: &str, bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update([0]);
    hash.update(bytes);
    hex::encode(hash.finalize())
}

/// Hash only the supported, validated body representations. The new
/// production profile is not enabled until full AST coverage is available.
/// Reference membership and signature compatibility remain graph obligations.
pub fn body_hash(ast: &Value) -> Result<String> {
    let bytes = crate::canonical_ast::encode_body(ast)?;
    Ok(identity_bytes("llmlang-semantic-ast/v1", &bytes))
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

/// Identity-bearing logical FUNCTIONS row for the new profile. Its input
/// AST must have been produced by the semantic frontend; hash validation is
/// not a substitute for checking AST semantics or resolved references.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticFunction {
    pub impl_hash: String,
    pub function_signature_hash: String,
    pub canonical_body: Value,
    pub body_hash: String,
    pub provided_contract_hash: String,
    pub arch: String,
    pub os: String,
}

impl SemanticFunction {
    pub fn new(signature: &str, ast: Value, contract: &str, arch: &str, os: &str) -> Result<Self> {
        let body = body_hash(&ast)?;
        let implementation = implementation_hash(signature, &body, contract, arch, os)?;
        Ok(Self {
            impl_hash: implementation, function_signature_hash: signature.into(),
            canonical_body: ast, body_hash: body, provided_contract_hash: contract.into(),
            arch: arch.into(), os: os.into(),
        })
    }

    pub fn validate(&self) -> Result<()> {
        let expected = Self::new(&self.function_signature_hash, self.canonical_body.clone(),
            &self.provided_contract_hash, &self.arch, &self.os)?;
        if expected != *self {
            return Err(invalid("semantic function identity mismatch"));
        }
        Ok(())
    }

    pub fn from_row(key: &str, row: &Value) -> Result<Self> {
        let function: Self = serde_json::from_value(row.clone())?;
        if function.impl_hash != key {
            return Err(invalid("semantic function key mismatch"));
        }
        function.validate()?;
        Ok(function)
    }

    pub fn to_row(&self) -> Result<Value> {
        self.validate()?;
        Ok(serde_json::to_value(self)?)
    }
}

/// Structured duplicate information. Body equality never proves compatibility.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DuplicateCandidate {
    pub impl_hash: String,
    pub function_signature_hash: String,
    pub provided_contract_hash: String,
    pub arch: String,
    pub os: String,
    pub exact_identity: bool,
    pub compatibility: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DuplicateWarning {
    pub code: &'static str,
    pub severity: &'static str,
    pub body_hash: String,
    pub candidates: Vec<DuplicateCandidate>,
    pub recommendation: &'static str,
}

/// Rebuildable index over caller-authorized, semantically admitted rows.
/// The caller must enforce visibility and semantic validation before feeding
/// rows to this index. Clone it for staged transactions and discard on rollback.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FunctionIndex {
    functions: BTreeMap<String, SemanticFunction>,
    bodies: BodyIndex,
}

impl FunctionIndex {
    pub fn rebuild(rows: &crate::Rows) -> Result<Self> {
        let mut index = Self::default();
        for (key, row) in rows {
            index.insert(SemanticFunction::from_row(key, row)?)?;
        }
        Ok(index)
    }

    pub fn insert(&mut self, function: SemanticFunction) -> Result<Option<DuplicateWarning>> {
        function.validate()?;
        if let Some(old) = self.functions.get(&function.impl_hash) {
            if old != &function {
                return Err(invalid("conflicting immutable implementation"));
            }
        }
        let warning = self.warning(&function)?;
        self.bodies.insert(&function.body_hash, &function.impl_hash)?;
        self.functions.entry(function.impl_hash.clone()).or_insert(function);
        Ok(warning)
    }

    pub fn remove(&mut self, implementation: &str) {
        if let Some(row) = self.functions.remove(implementation) {
            self.bodies.remove(&row.body_hash, implementation);
        }
    }

    pub fn warning(&self, function: &SemanticFunction) -> Result<Option<DuplicateWarning>> {
        function.validate()?;
        let mut candidates = Vec::new();
        for hash in self.bodies.candidates(&function.body_hash) {
            let row = self.functions.get(hash).ok_or_else(|| invalid("inconsistent body index"))?;
            if row.canonical_body != function.canonical_body {
                return Err(invalid("canonical body hash collision"));
            }
            candidates.push(DuplicateCandidate {
                impl_hash: hash.into(), function_signature_hash: row.function_signature_hash.clone(),
                provided_contract_hash: row.provided_contract_hash.clone(),
                arch: row.arch.clone(), os: row.os.clone(),
                exact_identity: hash == function.impl_hash.as_str(), compatibility: "not_checked",
            });
        }
        Ok((!candidates.is_empty()).then(|| DuplicateWarning {
            code: "DuplicateFunctionBody", severity: "warning", body_hash: function.body_hash.clone(),
            candidates, recommendation: "Reuse an existing compatible function instead of creating a duplicate.",
        }))
    }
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
    use crate::canonical_ast::{decode_body, project_scalar_ir, ScalarType};
    use crate::unified_imports::{ForeignDeclaration, Import, ImportType};

    fn scalar_body(value: i64) -> Value {
        json!({"encoding_version":1,"body":{"parameters":[],"result":"i64",
            "statements":[{"kind":"return","value":{"kind":"i64","value":value}}]}})
    }
    #[test]
    fn semantic_rows_and_transactional_duplicate_index() {
        let sig = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let ast = scalar_body(42);
        let portable = SemanticFunction::new(&sig, ast.clone(), &contract, "", "").unwrap();
        let linux = SemanticFunction::new(&sig, ast.clone(), &contract, "x86_64", "linux").unwrap();
        let mac = SemanticFunction::new(&sig, ast, &contract, "aarch64", "macos").unwrap();
        let mut rows = crate::Rows::new();
        rows.insert(portable.impl_hash.clone(), portable.to_row().unwrap());
        let index = FunctionIndex::rebuild(&rows).unwrap();
        let mut staged = index.clone();
        let warning = staged.insert(linux.clone()).unwrap().unwrap();
        assert_eq!(warning.candidates.len(), 1);
        assert!(!warning.candidates[0].exact_identity);
        assert_eq!(warning.candidates[0].compatibility, "not_checked");
        assert_eq!(staged.insert(mac.clone()).unwrap().unwrap().candidates.len(), 2);
        let exact = staged.insert(linux.clone()).unwrap().unwrap();
        assert_eq!(exact.candidates.len(), 3);
        assert_eq!(exact.candidates.iter().filter(|row| row.exact_identity).count(), 1);
        staged.remove(&linux.impl_hash);
        assert_eq!(staged.warning(&mac).unwrap().unwrap().candidates.len(), 2);
        assert_eq!(index.warning(&mac).unwrap().unwrap().candidates.len(), 1);
        let mut forged = portable.to_row().unwrap();
        forged["canonical_body"]["body"]["statements"][0]["value"]["value"] = json!(43);
        assert!(SemanticFunction::from_row(&portable.impl_hash, &forged).is_err());
        assert!(SemanticFunction::from_row(&linux.impl_hash, &portable.to_row().unwrap()).is_err());
    }

    #[test]
    fn canonical_object_order_and_target_scope() {
        let body = body_hash(&scalar_body(42)).unwrap();
        assert_eq!(body, body_hash(&json!({"body":{"statements":[{"value":{"value":42,"kind":"i64"},"kind":"return"}],"result":"i64","parameters":[]},"encoding_version":1})).unwrap());
        assert_ne!(body, body_hash(&scalar_body(43)).unwrap());
        assert!(body_hash(&json!({"op":"return","value":42})).is_err());
        assert!(body_hash(&json!([])).is_err());
        let mut unknown_version = scalar_body(42);
        unknown_version["encoding_version"] = json!(2);
        assert!(body_hash(&unknown_version).is_err());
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

    #[test]
    fn foreign_body_identity_uses_the_declaration_without_provider_pin() {
        let declaration = ForeignDeclaration {
            library: "support".into(),
            kind: ImportType::SharedLibraryOnly,
            symbol: "work".into(),
            calling_convention: "C".into(),
        };
        let ast = declaration.canonical_body().unwrap();
        let original = body_hash(&ast).unwrap();
        let expected = br#"{"encoding_version":1,"foreign":{"callingConvention":"C","library":"support","symbol":"work","type":"shared_library_only"}}"#;
        assert_eq!(decode_body(expected).unwrap(), ast);
        assert_eq!(original, "21245ec7f2a0935c089c1826d07ec0e4faa55fc58c7a884fbc2b3444d9e5bbe9");
        let mut imports = [Import {
            library: declaration.library.clone(),
            kind: declaration.kind,
            version: Some("first".into()),
        }];
        assert_eq!(declaration.resolve(&imports).unwrap().version.as_deref(), Some("first"));
        imports[0].version = Some("second".into());
        assert_eq!(declaration.resolve(&imports).unwrap().version.as_deref(), Some("second"));
        assert_eq!(body_hash(&declaration.canonical_body().unwrap()).unwrap(), original);

        for (field, value) in [
            ("library", "other"),
            ("type", "static_library_only"),
            ("symbol", "other"),
        ] {
            let mut changed = ast.clone();
            changed["foreign"][field] = json!(value);
            assert_ne!(body_hash(&changed).unwrap(), original);
        }
        for (field, value) in [("callingConvention", "unsupported"), ("version", "second")] {
            let mut invalid = ast.clone();
            invalid["foreign"][field] = json!(value);
            assert!(body_hash(&invalid).is_err());
        }
        assert!(body_hash(&json!({"foreign": ast["foreign"]})).is_err());
        let mut unsupported = ast;
        unsupported["encoding_version"] = json!(2);
        assert!(body_hash(&unsupported).is_err());
    }

    #[test]
    fn canonical_scalar_and_target_scope_vectors() {
        let expected = concat!(
            r#"{"body":{"parameters":["i64"],"result":"i64","statements":["#,
            r#"{"id":1,"initializer":{"id":0,"kind":"binding"},"kind":"let","ty":"i64"},"#,
            r#"{"id":2,"initializer":{"kind":"i64","value":9007199254740993},"kind":"let","ty":"i64"},"#,
            r#"{"kind":"return","value":{"id":1,"kind":"binding"}}]},"encoding_version":1}"#,
        );
        let ast = decode_body(expected.as_bytes()).unwrap();
        let hash = body_hash(&ast).unwrap();
        assert_eq!(hash, "75c3272906019043744c90db754ba3d7793ad97a727a82f666d9fa178b6e8734");

        for (parameter, local, shadow) in [("arg", "saved", "arg"), ("x", "y", "z")] {
            let ir = json!([
                ["let", local, ["var", parameter]],
                ["let", shadow, ["i64", 9007199254740993_i64]],
                ["return", ["var", local]],
            ]);
            let parameters = [(parameter.into(), ScalarType::I64)];
            let body = project_scalar_ir(&parameters, ScalarType::I64, &ir).unwrap();
            assert_eq!(body.body_hash().unwrap(), hash);
        }

        let signature = "ab".repeat(32);
        let contract = "cd".repeat(32);
        for (arch, os, expected) in [
            ("", "", "3f646c77556a4669b15e639ea21cc306124bb2f1f1c446996f39d9e758635048"),
            ("x86_64", "", "1feca31a9950d5c6d6271d8baa9d3b1366012fff708ef897d49c296a4196bfb7"),
            ("", "linux", "4e0a0b856acd1e474a8e9bc4566e5bd51dfbcaed0ad0614b004bdb862278d3d4"),
            ("x86_64", "linux", "2d8d58fbf1d900ad1fa9ea4b469818c5d9ef7c380fe5b523c6e6b757c21dc0f5"),
        ] {
            assert_eq!(implementation_hash(&signature, &hash, &contract, arch, os).unwrap(), expected);
        }
    }
}
