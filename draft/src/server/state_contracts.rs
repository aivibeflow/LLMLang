//! Authoring-time validation for structure and domain state contracts.
//!
//! The payload shape follows [ADR-054](draft/adr/054-structure-operations-and-object-behavior.md)
//! (`put_state_contract` inputs, the state signature, and the boundary table)
//! and the contract model of [ADR-026](draft/adr/026-structure-contracts-and-invariant-verification.md).
//! This module validates the authoring surface of stage C02:
//!
//! - the state signature: ordered nonempty roles with unique identifier names,
//!   a supported compatibility mode, and per-role shapes;
//! - the state rules: `invariant` and `transition` kinds only, each with a
//!   required typed predicate and a required declared check boundary;
//! - predicate role accesses: an invariant reads one state, a transition reads
//!   the `before` and `after` views of its roles, and every role-qualified
//!   field access must name a field of the role's declared shape.
//!
//! Since C06 a shape field name may be a dotted member path
//! (`inner.lower`), the canonical field path spelling of ADR-054: an
//! enclosing contract states rules over the fields of an embedded value.
//! Each dot-separated segment must be an identifier, so `inner.lower` is a
//! path while `inner..lower` is malformed. Whether a path actually names a
//! member of the attached declaration is checked at obligation derivation
//! ([`super::state_obligations`]), which resolves the exact revision.
//!
//! Obligation derivation, compatibility analysis, and predicate proving are
//! stage C05 work; unqualified identifiers inside predicates and predicates
//! against exact-structure role shapes are checked there, once state access
//! exists. This module never proves a predicate; it rejects payloads that are
//! structurally malformed for the declared signature.

use super::ServerError;
use llmlang_spg::{validate_identifier, validate_scalar_field_type, validate_structure_hash, Manifest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, ServerError>;

/// The declared observation boundaries of ADR-054. A rule is due at its
/// declared boundary and remains subject to every earlier observation of its
/// affected state.
pub(super) const CHECK_BOUNDARIES: [&str; 3] = ["write", "operation_exit", "transaction_commit"];

fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new("InvalidArguments", message)
}

/// Whether a stored rule kind belongs to the state-contract rule domain
/// (`invariant`/`transition`) rather than the function rule domain.
pub(super) fn is_state_rule_kind(kind: &str) -> bool {
    matches!(kind, "invariant" | "transition")
}

/// The contract kinds a state contract may use. A `structure` contract
/// attaches to one structure revision through its `self` role; a `domain`
/// contract declares rules over several named roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StateContractKind {
    Structure,
    Domain,
}

impl StateContractKind {
    /// Canonical payload spelling of the contract kind.
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Structure => "structure",
            Self::Domain => "domain",
        }
    }
}

/// The rule kinds of the state-contract rule domain. Invariants read one
/// state; transitions may read the `before` and `after` views of each role.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StateRuleKind {
    Invariant,
    Transition,
}

/// One state role: an identifier name and a shape describing the instances
/// attached to the role.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StateRole {
    /// Role name; unique within the signature. `before` and `after` are
    /// reserved for transition views.
    pub name: String,
    /// Named-field view or exact structure reference, see [`RoleShape`].
    pub shape: Value,
}

/// The canonical state signature payload: ordered nonempty roles and the
/// explicitly requested compatibility analysis.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StateSignature {
    /// Ordered nonempty list of unique named roles.
    pub roles: Vec<StateRole>,
    /// One of `static`, `runtime`, `disabled` (ADR-026 compatibility policy).
    pub compatibility: String,
}

/// One ordered state rule: kind, required typed predicate, and required
/// declared check boundary.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StateRule {
    /// `invariant` or `transition`.
    pub kind: StateRuleKind,
    /// Predicate source: a string over the common state signature, or a
    /// Boolean constant.
    pub predicate: Value,
    /// One of [`CHECK_BOUNDARIES`].
    pub check_boundary: String,
}

/// The parsed form of one role shape.
enum RoleShape {
    /// A named-field view: ordered unique canonical field paths with
    /// registered scalar or exact-reference types. A path is identifier
    /// segments joined by dots, for example `inner.lower` for a component
    /// field (C06 composition shapes).
    View(BTreeSet<String>),
    /// An exact admitted structure reference; its fields resolve once the
    /// referenced revision is staged (attachment and verification time).
    Structure,
}

/// Validate and parse one role shape. A view is an object with exactly a
/// `fields` list of `{name, type}` entries whose types are registered scalar
/// kind names or exact structure references; a structure form is an object
/// with exactly a `struct_impl_hash` exact reference.
fn parse_shape(manifest: &Manifest, role: &str, shape: &Value) -> Result<RoleShape> {
    let fields = shape
        .as_object()
        .ok_or_else(|| invalid(format!("state role {role:?} must declare a shape object")))?;
    if let Some(hash) = fields.get("struct_impl_hash") {
        if fields.len() != 1 {
            return Err(invalid(format!(
                "state role {role:?} shape must be a named-field view or an exact structure reference"
            )));
        }
        let hash = hash
            .as_str()
            .ok_or_else(|| invalid(format!("state role {role:?} shape reference must be a string")))?;
        validate_structure_hash(hash).map_err(|error| invalid(error.to_string()))?;
        return Ok(RoleShape::Structure);
    }
    let entries = fields
        .get("fields")
        .and_then(Value::as_array)
        .filter(|_| fields.len() == 1)
        .ok_or_else(|| {
            invalid(format!(
                "state role {role:?} shape must be a named-field view or an exact structure reference"
            ))
        })?;
    let mut names = BTreeSet::new();
    for entry in entries {
        let entry = entry
            .as_object()
            .filter(|entry| entry.len() == 2 && entry.contains_key("name") && entry.contains_key("type"))
            .ok_or_else(|| invalid(format!("state role {role:?} shape field must have exactly name and type")))?;
        let name = entry["name"]
            .as_str()
            .ok_or_else(|| invalid(format!("state role {role:?} shape field name must be a string")))?;
        validate_field_path(name)
            .map_err(|error| invalid(format!("state role {role:?} shape field: {error}")))?;
        if !names.insert(name.to_owned()) {
            return Err(invalid(format!(
                "duplicate field {name:?} in state role {role:?}"
            )));
        }
        let descriptor = &entry["type"];
        match descriptor.as_str() {
            Some(name) => {
                validate_scalar_field_type(manifest, name)
                .map_err(|error| invalid(format!("state role {role:?} shape field {name:?}: {error}")))?;
            }
            None => {
                structure_reference_shape(descriptor)
                    .map_err(|error| invalid(format!("state role {role:?} shape field: {}", error.message)))?;
            }
        }
    }
    Ok(RoleShape::View(names))
}

/// Validate one canonical shape field path: dot-separated identifier
/// segments (for example `inner.lower`). A bare identifier is a direct
/// field; a dotted path reaches through embedded values (C06).
fn validate_field_path(name: &str) -> Result<()> {
    for segment in name.split('.') {
        validate_identifier(segment).map_err(|error| invalid(error.to_string()))?;
    }
    Ok(())
}

/// Validate one exact-structure type descriptor (the golden reference
/// spelling object).
fn structure_reference_shape(descriptor: &Value) -> Result<()> {
    let fields = descriptor
        .as_object()
        .filter(|fields| fields.len() == 1 && fields.contains_key("struct_impl_hash"))
        .ok_or_else(|| invalid("field type must be a scalar kind or an exact structure reference"))?;
    let hash = fields["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| invalid("structure reference must carry a struct_impl_hash string"))?;
    validate_structure_hash(hash).map_err(|error| invalid(error.to_string()))
}

/// Validate a state signature payload: compatibility mode, ordered nonempty
/// unique role names, per-role shapes, and the structure-contract restriction
/// to the sole `self` role described by a named-field view (the attachment
/// rules of [`llmlang_spg`]'s contract validation).
pub(super) fn validate_state_signature(
    manifest: &Manifest,
    kind: StateContractKind,
    signature: &StateSignature,
) -> Result<()> {
    if !matches!(signature.compatibility.as_str(), "static" | "runtime" | "disabled") {
        return Err(invalid(format!(
            "unknown compatibility mode {:?}",
            signature.compatibility
        )));
    }
    if signature.roles.is_empty() {
        return Err(invalid("state signature roles must not be empty"));
    }
    let mut names = BTreeSet::new();
    for role in &signature.roles {
        validate_identifier(&role.name).map_err(|error| invalid(format!("state role name: {error}")))?;
        if matches!(role.name.as_str(), "before" | "after") {
            return Err(invalid(
                "state role names before and after are reserved for transition views",
            ));
        }
        if !names.insert(role.name.as_str()) {
            return Err(invalid(format!("duplicate state role {:?}", role.name)));
        }
    }
    if kind == StateContractKind::Structure {
        if signature.roles.len() != 1 || signature.roles[0].name != "self" {
            return Err(invalid("a structure contract declares exactly the self role"));
        }
        let shape = signature.roles[0].shape.as_object();
        if !shape.is_some_and(|shape| shape.len() == 1 && shape.contains_key("fields")) {
            return Err(invalid(
                "structure contract state signature must describe self by its named fields",
            ));
        }
    }
    for role in &signature.roles {
        parse_shape(manifest, &role.name, &role.shape)?;
    }
    Ok(())
}

/// Validate one state rule against its common state signature: the declared
/// boundary must be one of the ADR's boundaries, the predicate must be a
/// Boolean or a typed predicate string, and every role-qualified access must
/// match the declared roles and their shapes.
pub(super) fn validate_state_rule(
    manifest: &Manifest,
    rule: &StateRule,
    signature: &StateSignature,
) -> Result<()> {
    if !CHECK_BOUNDARIES.contains(&rule.check_boundary.as_str()) {
        return Err(invalid(format!(
            "state rule boundary {:?} is not declared; use write, operation_exit, or transaction_commit",
            rule.check_boundary
        )));
    }
    match &rule.predicate {
        Value::Bool(_) => Ok(()),
        Value::String(source) => {
            let mut shapes = BTreeMap::new();
            for role in &signature.roles {
                let shape = parse_shape(manifest, &role.name, &role.shape)?;
                shapes.insert(role.name.as_str(), shape);
            }
            validate_predicate(rule.kind, source, &shapes)
        }
        _ => Err(invalid(
            "state rule predicate must be a typed predicate string or a Boolean",
        )),
    }
}

/// Check the role accesses of one predicate source. Invariants read one
/// state: every state path is a bare `role` or `role.field`. Transitions read
/// the declared interval: every state path is `before.role`,
/// `after.role`, `before.role.field`, or `after.role.field`. Unqualified
/// identifiers that are not role names are not validated here; obligation
/// derivation checks the full predicate against the callable sources (C05).
fn validate_predicate(
    kind: StateRuleKind,
    source: &str,
    shapes: &BTreeMap<&str, RoleShape>,
) -> Result<()> {
    for path in predicate_paths(source) {
        let dotted = path.join(".");
        let state_view = matches!(path[0], "before" | "after");
        if state_view && kind == StateRuleKind::Invariant {
            return Err(invalid(
                "invariant predicates read one state; the before and after views are transition-only",
            ));
        }
        if !state_view && kind == StateRuleKind::Transition {
            return Err(invalid(format!(
                "transition predicates read the before and after views; qualify {dotted:?} with before or after"
            )));
        }
        let role_path = if state_view { &path[1..] } else { &path[..] };
        let Some((role, shape)) = shapes.get_key_value(role_path[0]) else {
            continue;
        };
        if role_path.len() < 2 {
            continue;
        }
        if let RoleShape::View(fields) = shape {
            let field = role_path[1..].join(".");
            if !fields.contains(&field) {
                return Err(invalid(format!(
                    "state role {role:?} has no field {field:?}"
                )));
            }
        }
    }
    Ok(())
}

/// Extract the dotted identifier paths of a predicate source, for example
/// `after.self.balance == before.self.balance + 1` yields
/// `[after, self, balance]` twice.
fn predicate_paths(source: &str) -> Vec<Vec<&str>> {
    let bytes = source.as_bytes();
    let ident_start =
        |byte: u8| byte.is_ascii_alphabetic() || byte == b'_';
    let ident_byte = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut paths = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if !ident_start(bytes[index]) {
            index += 1;
            continue;
        }
        let start = index;
        index += 1;
        while index < bytes.len() && ident_byte(bytes[index]) {
            index += 1;
        }
        while index + 1 < bytes.len() && bytes[index] == b'.' && ident_start(bytes[index + 1]) {
            index += 1;
            while index < bytes.len() && ident_byte(bytes[index]) {
                index += 1;
            }
        }
        paths.push(source[start..index].split('.').collect());
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::{Manifest, STRUCTURE_LANGUAGE_VERSION};

    fn manifest() -> Manifest {
        Manifest {
            language_version: STRUCTURE_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        }
    }

    fn signature() -> StateSignature {
        serde_json::from_value(serde_json::json!({
            "roles": [{"name": "self", "shape": {"fields": [{"name": "balance", "type": "I64"}]}}],
            "compatibility": "static"
        }))
        .unwrap()
    }

    fn rule(kind: StateRuleKind, predicate: &str, boundary: &str) -> StateRule {
        StateRule {
            kind,
            predicate: serde_json::Value::String(predicate.into()),
            check_boundary: boundary.into(),
        }
    }

    #[test]
    fn accepts_well_typed_invariants_and_rejects_shape_errors() {
        let m = manifest();
        let signature = signature();
        validate_state_signature(&m, StateContractKind::Structure, &signature).unwrap();
        validate_state_rule(&m, &rule(StateRuleKind::Invariant, "self.balance >= 0", "operation_exit"), &signature).unwrap();
        validate_state_rule(&m, &rule(StateRuleKind::Transition, "after.self.balance == before.self.balance", "write"), &signature).unwrap();

        let error = validate_state_rule(&m, &rule(StateRuleKind::Invariant, "self.balanc >= 0", "write"), &signature).unwrap_err();
        assert!(error.message.contains("no field"), "{}", error.message);
        let error = validate_state_rule(&m, &rule(StateRuleKind::Invariant, "before.self.balance >= 0", "write"), &signature).unwrap_err();
        assert!(error.message.contains("transition-only"), "{}", error.message);
        let error = validate_state_rule(&m, &rule(StateRuleKind::Transition, "self.balance >= 0", "write"), &signature).unwrap_err();
        assert!(error.message.contains("before or after"), "{}", error.message);
        let error = validate_state_rule(&m, &rule(StateRuleKind::Invariant, "self.balance >= 0", "return"), &signature).unwrap_err();
        assert!(error.message.contains("boundary"), "{}", error.message);
        validate_state_rule(&m, &rule(StateRuleKind::Invariant, "self.balance >= 0", "transaction_commit"), &signature).unwrap();
    }

    #[test]
    fn rejects_malformed_signatures_and_reserved_names() {
        let m = manifest();
        let error = validate_state_signature(
            &m,
            StateContractKind::Structure,
            &serde_json::from_value(serde_json::json!({
                "roles": [
                    {"name": "left", "shape": {"fields": []}},
                    {"name": "right", "shape": {"fields": []}}
                ],
                "compatibility": "static"
            }))
            .unwrap(),
        )
        .unwrap_err();
        assert!(error.message.contains("self role"), "{}", error.message);
        let error = validate_state_signature(
            &m,
            StateContractKind::Domain,
            &serde_json::from_value(serde_json::json!({
                "roles": [{"name": "before", "shape": {"fields": []}}],
                "compatibility": "static"
            }))
            .unwrap(),
        )
        .unwrap_err();
        assert!(error.message.contains("reserved"), "{}", error.message);
        let error = validate_state_signature(
            &m,
            StateContractKind::Domain,
            &serde_json::from_value(serde_json::json!({
                "roles": [{"name": "a", "shape": {"fields": [{"name": "x", "type": "Mystery"}]}}],
                "compatibility": "runtime"
            }))
            .unwrap(),
        )
        .unwrap_err();
        assert!(error.message.contains("Mystery"), "{}", error.message);
    }

    #[test]
    fn accepts_dotted_shape_paths_and_checks_predicate_depth() {
        let m = manifest();
        let signature: StateSignature = serde_json::from_value(serde_json::json!({
            "roles": [{"name": "self", "shape": {"fields": [
                {"name": "inner.lower", "type": "I64"},
                {"name": "inner.upper", "type": "I64"},
            ]}}],
            "compatibility": "static"
        }))
        .unwrap();
        validate_state_signature(&m, StateContractKind::Structure, &signature).unwrap();
        // An invariant over a component path is a well-formed authoring
        // payload; the declaration match is checked at derivation time.
        validate_state_rule(
            &m,
            &rule(StateRuleKind::Invariant, "self.inner.lower <= self.inner.upper", "operation_exit"),
            &signature,
        )
        .unwrap();
        validate_state_rule(
            &m,
            &rule(StateRuleKind::Transition, "after.self.inner.lower >= before.self.inner.lower", "write"),
            &signature,
        )
        .unwrap();
        let error = validate_state_rule(
            &m,
            &rule(StateRuleKind::Invariant, "self.inner.low >= 0", "operation_exit"),
            &signature,
        )
        .unwrap_err();
        assert!(error.message.contains("no field"), "{}", error.message);
        // A shape path must be identifier segments joined by dots.
        let error = validate_state_signature(
            &m,
            StateContractKind::Structure,
            &serde_json::from_value(serde_json::json!({
                "roles": [{"name": "self", "shape": {"fields": [
                    {"name": "inner.", "type": "I64"},
                ]}}],
                "compatibility": "static"
            }))
            .unwrap(),
        )
        .unwrap_err();
        assert!(error.message.contains("invalid identifier"), "{}", error.message);
        let error = validate_state_signature(
            &m,
            StateContractKind::Structure,
            &serde_json::from_value(serde_json::json!({
                "roles": [{"name": "self", "shape": {"fields": [
                    {"name": "inner.lower", "type": "I64"},
                    {"name": "inner.lower", "type": "I64"},
                ]}}],
                "compatibility": "static"
            }))
            .unwrap(),
        )
        .unwrap_err();
        assert!(error.message.contains("duplicate field"), "{}", error.message);
    }
}
