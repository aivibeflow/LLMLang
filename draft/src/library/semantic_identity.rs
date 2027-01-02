//! Versioned identity primitives for the new SPG profile.
//! BodyHash covers the semantic AST. Named ImplHash also commits to the versioned spelling.
use crate::{invalid, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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

/// Current callable-effects function contract with one unconditional
/// postcondition. Keep the registry encoding used by v3 contract rows.
pub(crate) fn ensures_contract(predicate: &str) -> String {
    let rule = crate::content_hash(
        "llmlang-server-rule-v1",
        &json!({"kind":"ensures","predicate":predicate}),
    )
    .expect("static rule");
    crate::content_hash("llmlang-server-contract-v3", &json!({
        "kind":"function","state_signature":null,"language_version":crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        "language_component_registry_digest":format!("sha256:{}",crate::language_component_registry_digest()),
        "rules":[rule]
    })).expect("static contract")
}

/// Hash only the supported, validated body representations. The new
/// production profile is not enabled until full AST coverage is available.
/// Reference membership and signature compatibility remain graph obligations.
pub fn body_hash(ast: &Value) -> Result<String> {
    let bytes = crate::canonical_ast::encode_body(ast)?;
    Ok(identity_bytes("llmlang-semantic-ast/v1", &bytes))
}

/// Historical AST-only implementation identity. Never retry a named row with this domain.
pub fn implementation_hash(signature: &str, body: &str, contract: &str, arch: &str, os: &str) -> Result<String> {
    record_implementation_hash(signature, body, contract, arch, os, None)
}

pub(crate) fn record_implementation_hash(
    signature: &str, body: &str, contract: &str, arch: &str, os: &str,
    named: Option<&crate::named_function_text::NamedFunctionText>,
) -> Result<String> {
    for hash in [signature, body, contract] {
        crate::check_hash(hash)?;
    }
    if !crate::valid_function_target(arch, os) {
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
    if let Some(named) = named {
        if named.version != crate::named_function_text::TEXT_VERSION {
            return Err(invalid("unsupported canonical function text version"));
        }
        // References are already bound by the semantic AST. Hash the exact
        // canonical UTF-8 text, never raw input or a serialized protobuf.
        input["canonical_body"] = json!({"version": named.version, "text": named.text});
        identity("llmlang-implementation/v3", &input)
    } else {
        identity("llmlang-implementation/v2", &input)
    }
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
}

/// ADR-062 physical key. Only the logical key and three columns enter T-5.
pub fn static_revision_key(package: &str, name: &str, struct_impl_hash: &str, canonical_initializer: &str) -> Result<String> {
    if package.is_empty() || !crate::structure::identifier(name) || canonical_initializer.is_empty() || !canonical_initializer.is_ascii() {
        return Err(invalid("invalid static declaration or missing owning package name"));
    }
    crate::check_hash(struct_impl_hash)?;
    let logical = serde_json::to_string(&(package, name))?;
    let hash = crate::record::content_hash(&logical, &json!({
        "name": name, "struct_impl_hash": struct_impl_hash, "canonical_initializer": canonical_initializer,
    }))?;
    Ok(serde_json::to_string(&(package, name, hash))?)
}

pub fn static_revision(key: &str) -> Result<(String, crate::selected_manifest::SelectedStatic)> {
    let (owner, name, content_hash): (String,String,String) = serde_json::from_str(key)
        .map_err(|_| invalid("invalid static revision key"))?;
    if owner.is_empty() || !crate::structure::identifier(&name) || serde_json::to_string(&(&owner,&name,&content_hash))? != key {
        return Err(invalid("noncanonical static revision key"));
    }
    crate::check_hash(&content_hash)?;
    Ok((owner, crate::selected_manifest::SelectedStatic { name, content_hash }))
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
        Self::from_projection(signature, ast, contract, arch, os, None)
    }

    /// Author a new projection. Stored rows must use from_row so that
    /// supplied identities are checked, never replaced during decoding.
    pub fn from_projection(
        signature: &str, ast: Value, contract: &str, arch: &str, os: &str,
        named_text: Option<crate::named_function_text::NamedFunctionText>,
    ) -> Result<Self> {
        let body = body_hash(&ast)?;
        let implementation = record_implementation_hash(signature, &body, contract, arch, os, named_text.as_ref())?;
        let function = Self {
            impl_hash: implementation, function_signature_hash: signature.into(),
            canonical_body: ast, named_text, body_hash: body, provided_contract_hash: contract.into(),
            arch: arch.into(), os: os.into(),
        };
        if function.named_text.is_some() {
            function.validate()?;
        }
        Ok(function)
    }

    pub fn validate(&self) -> Result<()> {
        crate::record_checks::validate(self, || self.validate_identity())
    }

    fn validate_identity(&self) -> Result<()> {
        let body = body_hash(&self.canonical_body)?;
        let implementation = record_implementation_hash(
            &self.function_signature_hash, &body, &self.provided_contract_hash, &self.arch, &self.os,
            self.named_text.as_ref(),
        )?;
        if implementation != self.impl_hash || body != self.body_hash {
            return Err(invalid("semantic function identity mismatch"));
        }
        if let Some(text) = &self.named_text {
            crate::named_function_text::ordinary_validator::check_function_scope(self)?;
            crate::named_function_text::ordinary_syscall::check_function_scope(self)?;
            if text.project_resolved(
                &self.provided_contract_hash, &self.body_hash,
                crate::canonical_ast::ordinary_run_frame::Acquisition::Body(&self.canonical_body),
            )? != self.canonical_body {
                return Err(invalid("named text disagrees with semantic function body"));
            }
        } else if !crate::constant::scalar_constant_types(&self.canonical_body)?.is_empty() {
            return Err(invalid("functions: scalar constants require named text"));
        }
        Ok(())
    }

    // Scoped dispatchers and ordinary rows share the logical shape check
    // before applying their respective identity rules.
    pub(crate) fn parse_row(key: &str, row: &Value) -> Result<Self> {
        let function: Self = serde_json::from_value(row.clone())
            .map_err(|error| invalid(format!("functions: {error}")))?;
        if function.impl_hash != key {
            return Err(invalid("functions: row key does not match primary key columns"));
        }
        // ContentHash covers the supplied row. Nulls and empty reference
        // lists omitted on wire replay would make a saved frame unreadable.
        if let Some(text) = row.get("named_text") {
            if text.is_null() || serde_json::to_value(&function.named_text)? != *text {
                return Err(invalid("functions: noncanonical named text fields"));
            }
        }
        Ok(function)
    }

    pub fn from_row(key: &str, row: &Value) -> Result<Self> {
        let function = Self::parse_row(key, row)?;
        function.validate()?;
        Ok(function)
    }

    /// Validate both directions of the selected grammar before staging.
    /// This never registers an exception for ordinary identity validation.
    pub fn to_selected_row(&self, selected: &crate::hosted_vector::SelectedDispatch) -> Result<Value> {
        let row = serde_json::to_value(self)?;
        let bytes = selected.encode_staged(&self.impl_hash, &row)?;
        let (_, restored) = selected.reopen_staged(&bytes)?;
        if row != restored {
            return Err(invalid("noncanonical selected dispatcher row"));
        }
        Ok(restored)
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
    /// Different spelling or target scope. A shared BodyHash alone
    /// does not establish interchangeability.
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
    // Transactional copies share immutable admitted records, including their ASTs.
    functions: BTreeMap<String, Arc<SemanticFunction>>,
    bodies: BodyIndex,
}

/// Disposable duplicate discovery for a private dispatcher package. There
/// is deliberately no conversion to the server's active FunctionIndex.
#[doc(hidden)]
#[derive(PartialEq, Eq)]
pub struct StagedFunctionIndex {
    index: FunctionIndex,
    implementation: String,
}

impl StagedFunctionIndex {
    pub fn candidates(&self, body: &str) -> impl Iterator<Item = &str> {
        self.index.candidates(body)
    }

    /// Report the selected row as a repeat proposal. Exact identity here
    /// conveys no published location, verification or permission to run.
    pub fn repeat_warning(&self) -> Result<Option<DuplicateWarning>> {
        self.index.check_matches(&self.index.functions[&self.implementation], true)
    }
}

impl crate::hosted_vector::SelectedDispatch {
    /// Rebuild privately over caller-visible admitted rows. Supply a fresh
    /// independent selection and version on every reconstruction. The
    /// borrowed catalog never gains the contextual row, even on success.
    #[doc(hidden)]
    pub fn stage_index(
        &self, owner: &str, version: &str, package: &crate::Package, visible: &FunctionIndex,
    ) -> Result<StagedFunctionIndex> {
        self.check_index_input(owner, version, package)?;
        let selected = self.function();
        let rows = &package.tables["functions"];
        let row = rows.get(&selected.impl_hash)
            .ok_or_else(|| invalid("missing staged dispatcher implementation"))?;
        if row != &selected.to_selected_row(self)? {
            return Err(invalid("staged dispatcher content changed"));
        }

        let mut index = visible.clone();
        for (key, value) in rows {
            if key != &selected.impl_hash {
                index.index_row(key, value)?;
            }
        }
        // Only the unchanged sealed function crosses the private boundary.
        index.insert_validated(selected.clone(), false)?;
        Ok(StagedFunctionIndex { index, implementation: selected.impl_hash.clone() })
    }
}

impl FunctionIndex {
    pub fn rebuild(rows: &crate::Rows) -> Result<Self> {
        let mut index = Self::default();
        for (key, row) in rows {
            index.index_row(key, row)?;
        }
        Ok(index)
    }

    /// Admit a catalog or retained workspace row without building a diagnostic.
    pub fn index_row(&mut self, key: &str, row: &Value) -> Result<()> {
        self.insert_validated(SemanticFunction::from_row(key, row)?, false)?;
        Ok(())
    }

    /// Check an authoring proposal and return all earlier matches in key order.
    pub fn insert_row(&mut self, key: &str, row: &Value) -> Result<Option<DuplicateWarning>> {
        self.insert_validated(SemanticFunction::from_row(key, row)?, true)
    }

    pub fn insert(&mut self, function: SemanticFunction) -> Result<Option<DuplicateWarning>> {
        function.validate()?;
        self.insert_validated(function, true)
    }

    // Keep these helpers private. Only the unchanged value from a checked
    // entry point can cross this boundary, never a cached hash or prior row.
    fn insert_validated(&mut self, function: SemanticFunction, report: bool) -> Result<Option<DuplicateWarning>> {
        let warning = self.check_matches(&function, report)?;
        self.bodies.insert(&function.body_hash, &function.impl_hash)?;
        self.functions.entry(function.impl_hash.clone()).or_insert_with(|| Arc::new(function));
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
        self.check_matches(function, true)
    }

    fn check_matches(&self, function: &SemanticFunction, report: bool) -> Result<Option<DuplicateWarning>> {
        // A query cannot advertise a competing stored representation as
        // proven reusable. Different local spellings have distinct keys.
        if self.functions.get(&function.impl_hash).is_some_and(|old| old.as_ref() != function) {
            return Err(invalid("conflicting immutable implementation"));
        }
        let mut candidates = Vec::new();
        for hash in self.bodies.candidates(&function.body_hash) {
            let row = self.functions.get(hash).ok_or_else(|| invalid("inconsistent body index"))?;
            if row.canonical_body != function.canonical_body {
                return Err(invalid("canonical body hash collision"));
            }
            // Every insertion establishes equality with the bucket's existing
            // body. Removing any member preserves this invariant. Rebuilding
            // needs one comparison even when every row has the same BodyHash.
            if !report {
                break;
            }
            // The compatibility status is read off the immutable identities,
            // never inferred from the equal BodyHash (ADR-074): the exact
            // ImplHash match is the same immutable object; a differing
            // signature or contract rules the candidate out; scope or spelling
            // differences alone do not establish interchangeability.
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
        let key = |owner, value| static_revision_key(owner, "counter", &"cd".repeat(32), value);
        let a = key("example.pkg", "Pair { first: 0 }").unwrap();
        assert_ne!(a, key("other", "Pair { first: 0 }").unwrap());
        assert_ne!(a, key("example.pkg", "Pair { first: 1 }").unwrap());
        assert!(key("", "Pair { first: 0 }").is_err());
        assert!(key("example.pkg", "").is_err());
        assert!(static_revision(&format!(" {a}")).is_err());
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
        assert!(SemanticFunction::from_row(key, &named).is_err());
        let checked = SemanticFunction::from_projection(
            &original.function_signature_hash, original.canonical_body.clone(),
            &original.provided_contract_hash, "", "",
            Some(serde_json::from_value(named["named_text"].clone()).unwrap()),
        ).unwrap();
        let key = &checked.impl_hash;
        named["impl_hash"] = json!(key);
        let mut index = FunctionIndex::default();
        assert!(index.insert_row(key, &named).unwrap().is_none());
        assert_eq!(index.insert_row(key, &named).unwrap(), index.warning(&checked).unwrap());
        let mut rebuilt = FunctionIndex::default();
        rebuilt.index_row(key, &named).unwrap();
        assert_eq!(index, rebuilt);
        let prior = index.clone();
        assert!(index.insert_row(&"de".repeat(32), &named).is_err());
        assert!(index.insert_row(key, &row).is_err());
        let mut stripped = named.clone();
        stripped.as_object_mut().unwrap().remove("named_text");
        assert!(index.insert_row(key, &stripped).is_err());
        let mut bad_hash = named.clone();
        bad_hash["body_hash"] = json!("ab".repeat(32));
        assert!(index.insert_row(key, &bad_hash).is_err());
        named["named_text"]["text"] = json!("{ return 43; }");
        assert!(index.insert_row(key, &named).is_err());
        assert!(rebuilt.index_row(key, &named).is_err());
        assert_eq!(rebuilt, prior);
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
    /// or contract identity establishes incompatibility; a spelling or scope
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
