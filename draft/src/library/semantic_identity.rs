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

/// ADR-073 public prototype. Independent of implementations, target bindings
/// and the selected provider version, including for a retained requirement.
pub fn interface_hash(name: &str, public_contract_hash: &str, function_signature_hash: &str) -> Result<String> {
    if crate::unified_imports::qualified_segments(name)?.len() < 2 {
        return Err(invalid("interfaces: expected a qualified interface name"));
    }
    crate::check_hash(public_contract_hash)?;
    crate::check_hash(function_signature_hash)?;
    identity("llmlang-server-interface-v2", &json!({
        "name": name,
        "public_contract_hash": public_contract_hash,
        "function_signature_hash": function_signature_hash,
    }))
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnifiedInterface {
    pub interface_hash: String,
    pub name: String,
    pub public_contract_hash: String,
    pub function_signature_hash: String,
}

impl UnifiedInterface {
    pub fn from_row(key: &str, row: &Value) -> Result<Self> {
        let interface: Self = serde_json::from_value(row.clone())
            .map_err(|error| invalid(format!("interfaces: {error}")))?;
        if interface.interface_hash != key || interface_hash(
            &interface.name, &interface.public_contract_hash, &interface.function_signature_hash,
        )? != key {
            return Err(invalid(format!("invalid interface identity {key}")));
        }
        Ok(interface)
    }

    pub(crate) fn check_implementation(&self, function: &SemanticFunction) -> Result<()> {
        if self.function_signature_hash != function.function_signature_hash {
            return Err(invalid(format!(
                "binding for {} requires signature {}, implementation {} has {}",
                self.name, self.function_signature_hash, function.impl_hash, function.function_signature_hash,
            )));
        }
        Ok(())
    }
}

/// Conformance candidate for a private static variable (U-SV-2, ADR-062).
/// The exact framing remains subject to owner approval. The
/// owning package name is an explicit input of admission (U-SV-5): it is
/// not a manifest member and it is never inferred from a directory name,
/// so the caller supplies it alongside the manifest's language version and
/// registry digest. A change of the initializer changes this hash, the
/// publication's VersionHash through the selected manifest's
/// `static_variables` list, and leaves every ImplHash
/// unchanged (U-SV-4).
pub fn static_variable_hash(
    package: &str,
    language_version: &str,
    registry_digest: &str,
    name: &str,
    struct_impl_hash: &str,
    canonical_initializer: &str,
) -> Result<String> {
    if package.is_empty() {
        return Err(invalid("static variable requires an owning package name"));
    }
    if name.is_empty() || canonical_initializer.is_empty() {
        return Err(invalid("static variable requires a name and an initializer"));
    }
    crate::check_hash(struct_impl_hash)?;
    identity("llmlang-static-variable-v1", &json!({
        "name": name,
        "struct_impl_hash": struct_impl_hash,
        "canonical_initializer": canonical_initializer,
        "package": package,
        "language_version": language_version,
        "language_component_registry_digest": registry_digest,
    }))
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_text: Option<crate::named_function_text::NamedFunctionText>,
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
            canonical_body: ast, named_text: None, body_hash: body, provided_contract_hash: contract.into(),
            arch: arch.into(), os: os.into(),
        })
    }

    pub fn validate(&self) -> Result<()> {
        let expected = Self::new(&self.function_signature_hash, self.canonical_body.clone(),
            &self.provided_contract_hash, &self.arch, &self.os)?;
        if expected.impl_hash != self.impl_hash || expected.body_hash != self.body_hash {
            return Err(invalid("semantic function identity mismatch"));
        }
        if let Some(text) = &self.named_text {
            crate::named_function_text::ordinary_validator::check_function_scope(self)?;
            crate::named_function_text::ordinary_syscall::check_function_scope(self)?;
            if text.project_bound(&self.provided_contract_hash, &self.body_hash)? != self.canonical_body {
                return Err(invalid("named text disagrees with semantic function body"));
            }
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

/// Compatibility of a duplicate candidate (ADR-074). Established only
/// from immutable identities, never from an equal BodyHash alone: an equal
/// BodyHash is not a proof of behavioral equivalence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateCompatibility {
    /// The candidate is the proposed function's exact immutable identity:
    /// the same ImplHash, so the stored object is reusable as-is. Proven by
    /// construction — the index refuses conflicting content under an
    /// existing identity and every row re-derives its identity.
    Proven,
    /// A differing signature or contract identity rules the candidate out
    /// as a substitute. The incompatibility is a fact of the two
    /// identities, not a conclusion from the equal BodyHash.
    Incompatible,
    /// Body-compatible candidate under a different target scope: a
    /// platform variant whose behavioral equivalence is neither
    /// established nor rejected. No reuse claim is made for it.
    NotChecked,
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
    pub compatibility: CandidateCompatibility,
    /// Where the candidate implementation exists among the published
    /// packages accessible to the caller (ADR-074, plan item 097): package
    /// name, binding version and the published interface name. The library
    /// never fills it — it has no catalog access — so the server collects it
    /// from its catalog and attaches it to the candidate; it stays `None`
    /// for candidates without a published row, for example a function
    /// staged earlier in the same workspace. Only names and versions are
    /// disclosed, never a canonical body or contract content (plan item 095).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<DuplicateCandidateContext>,
}

/// Accessible catalog location of one duplicate candidate (ADR-074, plan
/// item 097). The candidate ImplHash exists in a published package with the
/// reported binding version and, when a BINDINGS row publishes the
/// implementation, through the reported interface name. Names and versions
/// only: bodies and contracts stay behind the disclosure boundary.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DuplicateCandidateContext {
    pub package: String,
    pub version: String,
    /// The interface name through which a BINDINGS row publishes the
    /// implementation; omitted when the candidate has no published binding.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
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
            index.insert_row(key, row)?;
        }
        Ok(index)
    }

    /// Decode and validate the row once, including the external key and named text.
    pub fn insert_row(&mut self, key: &str, row: &Value) -> Result<Option<DuplicateWarning>> {
        self.insert_validated(SemanticFunction::from_row(key, row)?)
    }

    pub fn insert(&mut self, function: SemanticFunction) -> Result<Option<DuplicateWarning>> {
        function.validate()?;
        self.insert_validated(function)
    }

    // Keep these helpers private. Only the unchanged value from a checked
    // entry point can cross this boundary, never a cached hash or prior row.
    fn insert_validated(&mut self, function: SemanticFunction) -> Result<Option<DuplicateWarning>> {
        if let Some(old) = self.functions.get(&function.impl_hash) {
            if old != &function {
                return Err(invalid("conflicting immutable implementation"));
            }
        }
        let warning = self.warning_validated(&function)?;
        self.bodies.insert(&function.body_hash, &function.impl_hash)?;
        self.functions.entry(function.impl_hash.clone()).or_insert(function);
        Ok(warning)
    }

    pub fn remove(&mut self, implementation: &str) {
        if let Some(row) = self.functions.remove(implementation) {
            self.bodies.remove(&row.body_hash, implementation);
        }
    }

    /// Iterate the implementations indexed for one canonical body hash in
    /// deterministic order. The caller enforces visibility before disclosing
    /// candidates (ADR-074 duplicate discovery).
    pub fn candidates(&self, body: &str) -> impl Iterator<Item = &str> {
        self.bodies.candidates(body)
    }

    pub fn warning(&self, function: &SemanticFunction) -> Result<Option<DuplicateWarning>> {
        function.validate()?;
        self.warning_validated(function)
    }

    fn warning_validated(&self, function: &SemanticFunction) -> Result<Option<DuplicateWarning>> {
        let mut candidates = Vec::new();
        for hash in self.bodies.candidates(&function.body_hash) {
            let row = self.functions.get(hash).ok_or_else(|| invalid("inconsistent body index"))?;
            if row.canonical_body != function.canonical_body {
                return Err(invalid("canonical body hash collision"));
            }
            // The compatibility status is read off the immutable identities,
            // never inferred from the equal BodyHash (ADR-074): the exact
            // ImplHash match is the same immutable object; a differing
            // signature or contract rules the candidate out; a scope-only
            // difference stays unchecked because a platform variant is
            // neither proven nor rejected by its identities.
            let exact = hash == function.impl_hash.as_str();
            let compatibility = if exact {
                CandidateCompatibility::Proven
            } else if row.function_signature_hash != function.function_signature_hash
                || row.provided_contract_hash != function.provided_contract_hash
            {
                CandidateCompatibility::Incompatible
            } else {
                CandidateCompatibility::NotChecked
            };
            candidates.push(DuplicateCandidate {
                impl_hash: hash.into(), function_signature_hash: row.function_signature_hash.clone(),
                provided_contract_hash: row.provided_contract_hash.clone(),
                arch: row.arch.clone(), os: row.os.clone(),
                exact_identity: exact, compatibility, context: None,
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
    fn static_variable_identity_binds_the_explicit_package_name() {
        // Pinned U-SV-2 vector, cross-checked with an independent Python
        // SHA-256 script over the canonical JSON preimage (specification
        // section 4.6). The owning package name is an explicit input
        // (U-SV-5), so the vector fixes one package spelling.
        assert_eq!(
            crate::language_component_registry_digest(),
            "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6",
        );
        let hash = static_variable_hash(
            "example.pkg",
            crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &crate::language_component_registry_digest(),
            "counter",
            &"cd".repeat(32),
            "Pair { first: 0, second: 0 }",
        ).unwrap();
        assert_eq!(hash, "90111c5ed8a8aa849a71d7d0b3fb30b20c09c8e47eea67acc5063ffa911a2a20");

        // Every identity input moves the hash: the initializer (U-SV-4),
        // the name, the structure and the owning package.
        let changed = |name: &str, initializer: &str, package: &str| static_variable_hash(
            package, crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &crate::language_component_registry_digest(),
            name, &"cd".repeat(32), initializer,
        ).unwrap();
        assert_ne!(hash, changed("counter", "Pair { first: 1, second: 0 }", "example.pkg"));
        assert_ne!(hash, changed("total", "Pair { first: 0, second: 0 }", "example.pkg"));
        assert_ne!(hash, changed("counter", "Pair { first: 0, second: 0 }", "other.pkg"));

        // The registry digest and the language version enter the preimage.
        assert_ne!(hash, static_variable_hash(
            "example.pkg", crate::SIMD_LANGUAGE_VERSION,
            &crate::language_component_registry_digest(),
            "counter", &"cd".repeat(32), "Pair { first: 0, second: 0 }",
        ).unwrap());
        assert_ne!(hash, static_variable_hash(
            "example.pkg", crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &"00".repeat(32),
            "counter", &"cd".repeat(32), "Pair { first: 0, second: 0 }",
        ).unwrap());

        // The structure hash must be a digest, and the package name, the
        // name and the initializer are required inputs.
        assert!(static_variable_hash(
            "example.pkg", crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &crate::language_component_registry_digest(),
            "counter", "not-a-hash", "Pair { first: 0, second: 0 }",
        ).is_err());
        assert!(static_variable_hash(
            "", crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &crate::language_component_registry_digest(),
            "counter", &"cd".repeat(32), "Pair { first: 0, second: 0 }",
        ).is_err());
        assert!(static_variable_hash(
            "example.pkg", crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &crate::language_component_registry_digest(),
            "", &"cd".repeat(32), "Pair { first: 0, second: 0 }",
        ).is_err());
        assert!(static_variable_hash(
            "example.pkg", crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &crate::language_component_registry_digest(),
            "counter", &"cd".repeat(32), "",
        ).is_err());
    }

    #[test]
    fn checked_index_entry_points_reject_mutated_rows_without_staging() {
        let original = SemanticFunction::new(
            &"ab".repeat(32), scalar_body(42), &"cd".repeat(32), "", "",
        ).unwrap();
        let key = &original.impl_hash;
        let row = original.to_row().unwrap();
        let mut named = row.clone();
        named["named_text"] = json!({
            "version": 1, "text": "{ return 42; }", "scalar_signature": "() -> I64",
        });
        let checked = SemanticFunction::from_row(key, &named).unwrap();
        let mut index = FunctionIndex::default();
        assert!(index.insert_row(key, &named).unwrap().is_none());
        assert_eq!(index.insert_row(key, &named).unwrap(), index.warning(&checked).unwrap());
        let prior = index.clone();
        assert!(index.insert_row(&"de".repeat(32), &named).is_err());
        assert!(index.insert_row(key, &row).is_err()); // different payload, same identity
        let mut bad_hash = named.clone();
        bad_hash["body_hash"] = json!("ab".repeat(32));
        assert!(index.insert_row(key, &bad_hash).is_err());
        named["named_text"]["text"] = json!("{ return 43; }");
        assert!(index.insert_row(key, &named).is_err());
        let bad: SemanticFunction = serde_json::from_value(named).unwrap();
        assert!(index.warning(&bad).is_err());
        assert!(index.insert(bad).is_err());
        assert_eq!(index, prior);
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
        assert_eq!(warning.candidates[0].compatibility, CandidateCompatibility::NotChecked);
        assert_eq!(staged.insert(mac.clone()).unwrap().unwrap().candidates.len(), 2);
        let exact = staged.insert(linux.clone()).unwrap().unwrap();
        assert_eq!(exact.candidates.len(), 3);
        assert_eq!(exact.candidates.iter().filter(|row| row.exact_identity).count(), 1);
        assert_eq!(
            exact.candidates.iter().filter(|row| row.compatibility == CandidateCompatibility::Proven).count(),
            1,
        );
        staged.remove(&linux.impl_hash);
        assert_eq!(staged.warning(&mac).unwrap().unwrap().candidates.len(), 2);
        assert_eq!(index.warning(&mac).unwrap().unwrap().candidates.len(), 1);
        let mut forged = portable.to_row().unwrap();
        forged["canonical_body"]["body"]["statements"][0]["value"]["value"] = json!(43);
        assert!(SemanticFunction::from_row(&portable.impl_hash, &forged).is_err());
        assert!(SemanticFunction::from_row(&linux.impl_hash, &portable.to_row().unwrap()).is_err());
    }

    /// ADR-074 candidate compatibility is established only from immutable
    /// identities. The exact ImplHash match is proven; a differing signature
    /// or contract identity establishes incompatibility; a scope-only
    /// difference stays not checked, and the serialized advisory makes no
    /// equivalence claim for such candidates.
    #[test]
    fn duplicate_candidate_compatibility_statuses() {
        let signature = "ab".repeat(32);
        let renamed_signature = "ba".repeat(32);
        let contract = "cd".repeat(32);
        let other_contract = "dc".repeat(32);
        let ast = scalar_body(42);
        let mut index = FunctionIndex::default();

        // Proven: the indexed row under the identical immutable identity is
        // the proposed function's own object.
        let portable = SemanticFunction::new(&signature, ast.clone(), &contract, "", "").unwrap();
        assert!(index.insert(portable.clone()).unwrap().is_none());
        let proven = index.warning(&portable).unwrap().unwrap();
        assert_eq!(proven.candidates.len(), 1);
        assert!(proven.candidates[0].exact_identity);
        assert_eq!(proven.candidates[0].compatibility, CandidateCompatibility::Proven);
        let proven_json = serde_json::to_string(&proven).unwrap();
        assert!(proven_json.contains("\"proven\""), "{proven_json}");

        // Incompatible: a differing signature or contract identity rules
        // the candidate out as a substitute — a fact of the identities, not
        // a conclusion from the equal BodyHash.
        let renamed = SemanticFunction::new(&renamed_signature, ast.clone(), &contract, "", "").unwrap();
        let renamed_warning = index.insert(renamed).unwrap().unwrap();
        assert_eq!(renamed_warning.candidates.len(), 1);
        assert_eq!(
            renamed_warning.candidates[0].compatibility,
            CandidateCompatibility::Incompatible,
        );
        let recontracted = SemanticFunction::new(&signature, ast.clone(), &other_contract, "", "").unwrap();
        let recontracted_warning = index.insert(recontracted).unwrap().unwrap();
        assert_eq!(recontracted_warning.candidates.len(), 2);
        assert!(recontracted_warning
            .candidates
            .iter()
            .all(|candidate| candidate.compatibility == CandidateCompatibility::Incompatible));

        // NotChecked: the same signature and contract under a different
        // target scope is a body-compatible platform variant. Its
        // behavioral equivalence is not established and never claimed.
        let linux = SemanticFunction::new(&signature, ast.clone(), &contract, "x86_64", "linux").unwrap();
        let staged = index.insert(linux).unwrap().unwrap();
        assert_eq!(staged.candidates.len(), 3);
        assert_eq!(
            staged.candidates.iter()
                .filter(|candidate| candidate.compatibility == CandidateCompatibility::NotChecked)
                .count(),
            1,
        );
        assert_eq!(
            staged.candidates.iter()
                .filter(|candidate| candidate.compatibility == CandidateCompatibility::Incompatible)
                .count(),
            2,
        );
        let staged_json = serde_json::to_string(&staged).unwrap();
        assert!(staged_json.contains("\"not_checked\""), "{staged_json}");
        assert!(!staged_json.contains("equivalent"), "{staged_json}");
    }

    /// Plan item 097: the candidate context is optional and carries only
    /// names and versions. It stays out of the serialized candidate while
    /// unfilled (the library never has catalog access) and names the
    /// package, version and interface once the server attaches it.
    #[test]
    fn duplicate_candidate_context_is_optional_and_name_only() {
        let sig = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let existing = SemanticFunction::new(&sig, scalar_body(42), &contract, "", "").unwrap();
        let twin = SemanticFunction::new(&sig, scalar_body(42), &contract, "x86_64", "linux").unwrap();
        let mut rows = crate::Rows::new();
        rows.insert(existing.impl_hash.clone(), existing.to_row().unwrap());
        let mut index = FunctionIndex::rebuild(&rows).unwrap();
        let warning = index.insert(twin).unwrap().unwrap();
        let candidate = warning.candidates[0].clone();
        assert_eq!(candidate.context, None);
        let serialized = serde_json::to_value(&candidate).unwrap();
        assert!(!serialized.as_object().unwrap().contains_key("context"), "{serialized}");

        let mut published = candidate.clone();
        published.context = Some(DuplicateCandidateContext {
            package: "example.pkg".into(),
            version: "1".into(),
            interface: Some("example.pkg.entry".into()),
        });
        let serialized = serde_json::to_value(&published).unwrap();
        assert_eq!(serialized["context"], json!({
            "package": "example.pkg", "version": "1", "interface": "example.pkg.entry",
        }));

        // A candidate reachable without a published interface binding omits
        // the interface name instead of claiming one.
        published.context.as_mut().unwrap().interface = None;
        let serialized = serde_json::to_value(&published).unwrap();
        assert_eq!(serialized["context"], json!({"package": "example.pkg", "version": "1"}));
        let disclosure = serialized["context"].to_string();
        assert!(!disclosure.contains("canonical_body"), "{disclosure}");
        assert!(!disclosure.contains("contract"), "{disclosure}");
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
