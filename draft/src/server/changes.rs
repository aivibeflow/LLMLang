//! Typed workspace changes and their canonical identities.
use super::state_contracts::{is_state_rule_kind, StateContractKind, StateRule, StateSignature};
use crate::{native, scalar_source, ServerError};
use llmlang_spg::{
    canonicalize_declaration, content_hash, parse_function_signature, structure_reference,
    supports_structures, validate_structure_hash, Package, StructureCatalog, StructureDeclaration,
    StructureResolver, STRUCTURE_LANGUAGE_VERSION,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, ServerError>;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    pub version: Option<String>,
    pub entry_point: Option<String>,
    /// Revision-scoped structure selections: qualified structure name to the
    /// exact selected declaration identity for the candidate version. The
    /// version selection digest covers these rows (ADR-054 `bind_structure`
    /// and `unbind_structure` maintain this map). The field is omitted while
    /// empty so selections of packages without structures keep their
    /// published snapshot identities.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub structures: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ChangeResult {
    pub identities: BTreeMap<String, String>,
    pub affected_functions: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum Reference {
    Hash(String),
    Local { local: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Table {
    Contracts,
    Functions,
    Interfaces,
    Protocols,
    ProtocolImplementations,
    Structures,
}

impl Table {
    fn table(self) -> &'static str {
        match self {
            Self::Contracts => "contracts",
            Self::Functions => "functions",
            Self::Interfaces => "interfaces",
            Self::Protocols => "protocols",
            Self::ProtocolImplementations => "protocol_implementations",
            Self::Structures => "structures",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    kind: RuleKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    predicate: Option<Value>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum RuleKind {
    Requires,
    Ensures,
    ErrorDeclaration,
    ErrorGuard,
    ProcessCase,
    ConversionCheck,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    SetVersion {
        version: String,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        expected_version: Option<String>,
    },
    PinDependency {
        name: String,
        snapshot_id: String,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        expected_snapshot_id: Option<String>,
    },
    UnpinDependency {
        name: String,
        expected_snapshot_id: String,
    },
    PutContract {
        id: String,
        rules: Vec<Rule>,
        #[serde(default)]
        user_request_texts: Vec<String>,
        previous: Option<String>,
        expected_hash: Option<String>,
    },
    PutFunction {
        id: String,
        signature: String,
        canonical_body: Value,
        #[serde(default)]
        arch: String,
        #[serde(default)]
        os: String,
        provided_contract: Reference,
        previous: Option<String>,
        expected_hash: Option<String>,
    },
    PutInterface {
        id: String,
        name: String,
        public_contract: Reference,
        previous: Option<String>,
        expected_hash: Option<String>,
    },
    /// Create a state contract (`structure` or `domain` kind) with its
    /// canonical state signature and ordered rules (ADR-054
    /// `put_state_contract`).
    ///
    /// Inputs: `id` is the request-scoped local ID; `kind` selects the
    /// contract kind; `state_signature` carries the ordered roles and the
    /// compatibility mode; `rules` are ordered `invariant`/`transition`
    /// rules, each with a typed predicate and a declared check boundary.
    ///
    /// Identity: the server computes the exact contract identity under the
    /// edition-versioned state-contract hash domain from the kind, canonical
    /// state signature, language definition, and sorted unique rule hashes;
    /// rules use their own state-rule domain. Local structure references in
    /// role shapes are resolved before hashing, so clients never supply a
    /// derived identity.
    ///
    /// Errors: a non-structures language edition, malformed signatures or
    /// roles, unknown compatibility modes or boundaries, and predicates whose
    /// role accesses do not match the declared shapes fail the whole batch.
    /// Re-creating identical content is idempotent; a changed contract is a
    /// new exact identity and existing pins keep the old revision.
    ///
    /// Edge cases: state obligations are derived and proved in stage C05;
    /// this operation validates payloads structurally and derives no
    /// obligations. Role shapes that reference exact structure revisions
    /// validate the reference spelling but do not resolve the referenced
    /// revision here (resolution happens at attachment and verification).
    PutStateContract {
        id: String,
        kind: StateContractKind,
        state_signature: StateSignature,
        rules: Vec<StateRule>,
    },
    /// Stage one canonical structure declaration (ADR-054 `put_structure`).
    ///
    /// Inputs: `id` is the request-scoped local ID; `declaration` is the
    /// authored payload (`name`, ordered `fields`, ordered `parents`,
    /// `field_access`, `copy_policy`) whose type slots accept registered
    /// scalar kinds, authored catalog names of the candidate version, exact
    /// `{"struct_impl_hash": …}` references, `{"local": id}` references to
    /// structures created in the same batch, and arrays thereof;
    /// `contract_hash` optionally attaches a `structure`-kind state contract
    /// by exact hash or local ID; `representation_requirements` is the
    /// edition's validated representation descriptor.
    ///
    /// Identity: the server resolves every reference, canonicalizes authored
    /// names against the candidate version's selected catalog, derives the
    /// type row and the exact declaration identity, and stages both rows. The
    /// name is not bound; use `bind_structure` to select the declaration.
    ///
    /// Errors: non-structures editions, unknown catalog names, unresolved or
    /// wrong-kind local references, duplicate or colliding names, by-value
    /// cycles (impossible by staging order but defensively rejected), copy
    /// prohibition conflicts, and mismatched contract attachments fail the
    /// whole batch.
    ///
    /// Edge cases: parent pins and nested field references must resolve to
    /// revisions staged in this package (imported dependency revisions are
    /// staged by their own packages and cannot be re-referenced here yet);
    /// restaging identical content is idempotent.
    PutStructure {
        id: String,
        declaration: Value,
        #[serde(default)]
        contract_hash: Option<Reference>,
        representation_requirements: Value,
    },
    /// Select one exact declaration for a qualified structure name in the
    /// candidate version (ADR-054 `bind_structure`).
    ///
    /// Inputs: `name` is the qualified structure name; `structure` resolves
    /// the declaration by exact hash or local ID; `expected_structure` is
    /// required and nullable — `null` asserts that the name is currently
    /// unselected, a hash asserts the exact current selection.
    ///
    /// Effect: the selection is revision-scoped, enters the version
    /// selection digest, and must agree with the declaration's own name.
    /// Rebinding replaces the selection; stale or unauthorized expectations
    /// conflict without advancing the revision.
    BindStructure {
        name: String,
        structure: Reference,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        expected_structure: Option<String>,
    },
    /// Remove a structure name selection while preserving existing exact
    /// pins (ADR-054 `unbind_structure`).
    ///
    /// Inputs: `name` is the qualified structure name and `expected_structure`
    /// is the exact hash of the required current selection. The declaration
    /// rows remain addressable by their identities; new authored lookups
    /// through the name fail until the name is bound again.
    UnbindStructure {
        name: String,
        expected_structure: String,
    },
    /// Stage one canonical protocol with its ordered slots (ADR-054
    /// `put_protocol`).
    ///
    /// Inputs: `id` is the request-scoped local ID; `name` is the qualified
    /// protocol name; `slots` are ordered entries `{name, signature,
    /// public_contract}` where `signature` is the canonical signature text
    /// carrying the restricted `Self` receiver placeholder — `Self`, `&Self`,
    /// or `&mut Self` as the first parameter named `self`, concrete types
    /// elsewhere, no generics — and `public_contract` references a
    /// function-kind contract by exact hash or local ID.
    ///
    /// Identity: the server decodes and validates every slot signature,
    /// stages it in `function_signatures`, computes the exact protocol
    /// identity under the edition's protocol domain from the canonical name
    /// and ordered slot pins, and stages the row. Authored forms are not
    /// accepted here: a protocol signature must already be canonical, so the
    /// identity the client receives is exactly the identity the package
    /// stores.
    ///
    /// Errors: non-structures editions, non-canonical or generic signatures,
    /// unsupported `Self` placements (anywhere but the first parameter named
    /// `self`), non-concrete other slot types, duplicate slot names, and
    /// non-function slot contracts fail the whole batch. Restaging identical
    /// content is idempotent.
    PutProtocol {
        id: String,
        name: String,
        slots: Vec<Value>,
    },
    /// Stage one exact protocol implementation (ADR-054
    /// `put_protocol_implementation`).
    ///
    /// Inputs: `id` is the request-scoped local ID; `protocol` and
    /// `structure` resolve by exact hash or local ID (the protocol and the
    /// receiver revision must both be staged in this package); `providers`
    /// is the total provider map keyed by slot name, each provider
    /// referencing a function by exact hash or local ID.
    ///
    /// Identity: the server orders the provider list by the protocol's slot
    /// order, checks that every slot occurs exactly once, requires every
    /// provider to be a platform-independent function (`arch` and `os`
    /// empty), checks callable compatibility — the provider signature must
    /// equal the slot signature with the implementation's receiver revision
    /// substituted for `Self` — and computes the implementation identity
    /// under the edition's protocol-implementation domain.
    ///
    /// Errors: unresolved references, incomplete or unknown provider maps,
    /// out-of-order maps, platform-scoped providers, and wrong receivers (a
    /// provider on another revision or another receiver mode) fail the whole
    /// batch. Conformance is exact and explicitly selected: the staged row is
    /// the only conformance evidence.
    PutProtocolImplementation {
        id: String,
        protocol: Reference,
        structure: Reference,
        providers: BTreeMap<String, Reference>,
    },
    Bind {
        interface: Reference,
        implementation: Reference,
        #[serde(default)]
        arch: String,
        #[serde(default)]
        os: String,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        expected_implementation: Option<String>,
    },
    Unbind {
        name: String,
        #[serde(default)]
        arch: String,
        #[serde(default)]
        os: String,
        expected_implementation: String,
    },
    SetEntryPoint {
        #[serde(deserialize_with = "Deserialize::deserialize")]
        implementation: Option<Reference>,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        expected_implementation: Option<String>,
    },
    RemoveObject {
        table: Table,
        identity: String,
        expected_hash: String,
    },
}

type Exports = BTreeMap<(String, String, String), (String, String)>;

fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new("InvalidArguments", message)
}

fn conflict(message: impl Into<String>) -> ServerError {
    ServerError::new("Conflict", message)
}

fn missing(message: impl Into<String>) -> ServerError {
    ServerError::new("MissingReference", message)
}

fn require_text(value: &str, what: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(invalid(format!("{what} must be nonempty")));
    }
    Ok(())
}

fn require_hash(value: &str, what: &str) -> Result<()> {
    let value = value.strip_prefix("sha256:").unwrap_or(value);
    if value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Ok(());
    }
    Err(invalid(format!("{what} must be a lowercase SHA-256 hash")))
}

fn hash(domain: &str, value: &Value) -> Result<String> {
    content_hash(domain, value).map_err(|error| invalid(error.to_string()))
}

fn canonical_rule(rule: &Rule) -> Result<Value> {
    let label = rule.error_label.as_deref();
    if let Some(label) = label {
        require_text(label, "error label")?;
    }
    let predicate = rule.predicate.as_ref();
    if let Some(range) = predicate.filter(|value| super::syscall_contracts::is_range(value)) {
        if !matches!(rule.kind, RuleKind::Ensures) {
            return Err(invalid("abi_result_range is only available in ensures"));
        }
        super::syscall_contracts::parse_range(range)?;
    }
    let supported = predicate.is_some_and(|value| value.is_string() || value.is_boolean());
    match (rule.kind, label, predicate, supported) {
        (RuleKind::ProcessCase, None, Some(case), _) => {
            super::process_contract::validate_case(case)?
        }
        (RuleKind::ConversionCheck, None, Some(policy), _) => {
            let Some(fields) = policy.as_object() else {
                return Err(invalid("conversion_check requires a binding and level"));
            };
            if fields.len() != 2
                || !matches!(policy["level"].as_str(), Some("runtime" | "disable"))
                || !policy["binding"].as_str().is_some_and(|name| {
                    syn::parse_str::<syn::Ident>(name).is_ok() && !name.starts_with("r#")
                })
            {
                return Err(invalid("conversion_check requires an ordinary binding name and runtime or disable level"));
            }
        }
        (RuleKind::Requires | RuleKind::Ensures, None, Some(_), true)
        | (RuleKind::ErrorDeclaration, Some(_), None, _)
        | (RuleKind::ErrorGuard, Some(_), Some(_), true) => {}
        _ => {
            return Err(invalid(
                "rule kind does not match its predicate or error label",
            ))
        }
    }
    Ok(json!(rule))
}

pub(super) fn rule_identity(rule: &Value) -> Result<String> {
    hash("llmlang-server-rule-v1", rule)
}

/// Identity of one state-contract rule under its separate edition-versioned
/// hash domain (ADR-054: state contracts and rules use their own domain,
/// distinct from function contract rules).
pub(super) fn state_rule_identity(rule: &Value) -> Result<String> {
    hash("llmlang-server-state-rule-v1", rule)
}

pub(super) fn contract_identity<'a>(
    manifest: &llmlang_spg::Manifest,
    kind: &str,
    state_signature: &Value,
    rule_hashes: impl Iterator<Item = &'a String>,
) -> Result<String> {
    let domain = match kind {
        // Function contracts keep the published identity domain byte-for-byte.
        "function" => "llmlang-server-contract-v3",
        // State contracts use a separate edition-versioned hash domain
        // (ADR-054); the language definition enters the material. Their
        // identities are referenced by canonical structure payloads, so they
        // carry the golden `sha256:` spelling of structure hash references.
        "structure" | "domain" => "llmlang-server-state-contract-v1",
        _ => return Err(invalid(format!("unknown contract kind {kind:?}"))),
    };
    let identity = hash(
        domain,
        &json!({
            "kind": kind, "state_signature": state_signature,
            "language_version": manifest.language_version,
            "language_component_registry_digest": manifest.language_component_registry_digest,
            "rules": rule_hashes.collect::<Vec<_>>(),
        }),
    )?;
    if domain == "llmlang-server-state-contract-v1" {
        return Ok(format!("sha256:{identity}"));
    }
    Ok(identity)
}

pub(super) fn function_identity(
    signature: &Value, body: &Value, provided: &str, (arch, os): (&str, &str),
) -> Result<String> {
    let mut material = json!({"signature": signature, "body": body, "provided_contract_hash": provided});
    if !arch.is_empty() || !os.is_empty() {
        material["arch"] = json!(arch);
        material["os"] = json!(os);
    }
    hash("llmlang-server-implementation-v1", &material)
}

pub(super) fn interface_identity(name: &str, public: &str) -> Result<String> {
    hash(
        "llmlang-server-interface-v1",
        &json!({"name": name, "public_contract_hash": public}),
    )
}

fn version_identity(version: &str) -> Result<String> {
    hash("llmlang-server-version-v1", &json!({"version": version}))
}

pub(super) fn binding_identity(package: &Package, version_hash: &str) -> Result<String> {
    package
        .version_selection_digest(version_hash)
        .map_err(|error| invalid(error.to_string()))
}

fn check_expected<T: PartialEq + std::fmt::Debug>(
    current: Option<&T>,
    expected: Option<&T>,
    what: &str,
) -> Result<()> {
    if current != expected {
        return Err(conflict(format!(
            "{what}: expected {expected:?}, found {current:?}"
        )));
    }
    Ok(())
}

fn row<'a>(package: &'a Package, table: Table, key: &str) -> Result<&'a Value> {
    package.tables[table.table()]
        .get(key)
        .ok_or_else(|| missing(format!("{} has no object {key}", table.table())))
}

fn check_edit(
    package: &Package,
    table: Table,
    previous: &Option<String>,
    expected: &Option<String>,
) -> Result<()> {
    match (previous, expected) {
        (None, None) => Ok(()),
        (Some(previous), Some(expected)) => {
            let actual = hash(previous, row(package, table, previous)?)?;
            check_expected(Some(&actual), Some(expected), "object hash")
        }
        _ => Err(invalid(
            "previous and expected_hash must be supplied together",
        )),
    }
}

fn insert_row(package: &mut Package, table: &str, key: &str, content: Value) -> Result<()> {
    let rows = package.tables.get_mut(table).expect("known table");
    if let Some(existing) = rows.get(key) {
        if existing != &content {
            return Err(conflict(format!("identity collision in {table} for {key}")));
        }
    } else {
        rows.insert(key.to_owned(), content);
    }
    Ok(())
}

fn string<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value[field]
        .as_str()
        .ok_or_else(|| invalid(format!("missing string field {field}")))
}

fn exports(package: &Package) -> Result<Exports> {
    let mut exports = Exports::new();
    for binding in package.tables["bindings"].values() {
        let interface = string(binding, "interface_hash")?;
        let name = string(row(package, Table::Interfaces, interface)?, "name")?;
        let arch = string(binding, "arch")?;
        let os = string(binding, "os")?;
        let implementation = string(binding, "impl_hash")?;
        if exports
            .insert(
                (name.into(), arch.into(), os.into()),
                (interface.to_string(), implementation.to_string()),
            )
            .is_some()
        {
            return Err(conflict(format!(
                "duplicate export {name} for ({arch:?}, {os:?})"
            )));
        }
    }
    Ok(exports)
}

fn write_selection(package: &mut Package, selection: &Selection, exports: &Exports) -> Result<()> {
    package
        .tables
        .get_mut("versions")
        .expect("version table")
        .clear();
    package
        .tables
        .get_mut("bindings")
        .expect("binding table")
        .clear();
    package
        .tables
        .get_mut("structure_bindings")
        .expect("structure binding table")
        .clear();
    if let Some(version) = &selection.version {
        let version_hash = version_identity(version)?;
        for ((_, arch, os), (interface, implementation)) in exports {
            let key = format!("{version_hash}:{interface}:{arch}:{os}");
            insert_row(
                package,
                "bindings",
                &key,
                json!({"version_hash":version_hash,"interface_hash":interface,"arch":arch,"os":os,"impl_hash":implementation}),
            )?;
        }
        // Revision-scoped structure selections become structure_bindings rows
        // of the selected version and enter the version selection digest.
        for (name, structure) in &selection.structures {
            insert_row(
                package,
                "structure_bindings",
                &format!("{version_hash}:{name}"),
                json!({
                    "version_hash": version_hash, "name": name, "struct_impl_hash": structure
                }),
            )?;
        }
        let binding_hash = binding_identity(package, &version_hash)?;
        insert_row(
            package,
            "versions",
            &version_hash,
            json!({"version_hash": version_hash, "version": version, "binding_hash": binding_hash}),
        )?;
    } else if !exports.is_empty()
        || selection.entry_point.is_some()
        || !selection.structures.is_empty()
    {
        return Err(invalid(
            "set a package version before selecting exports, an entry point, or structure names",
        ));
    }
    Ok(())
}

pub(super) fn rebuild_selection(package: &mut Package, selection: &Selection) -> Result<()> {
    let exports = exports(package)?;
    write_selection(package, selection, &exports)
}

fn local_id(operation: &Operation) -> Option<(&str, Table)> {
    match operation {
        Operation::PutContract { id, .. } => Some((id, Table::Contracts)),
        Operation::PutFunction { id, .. } => Some((id, Table::Functions)),
        Operation::PutInterface { id, .. } => Some((id, Table::Interfaces)),
        Operation::PutStateContract { id, .. } => Some((id, Table::Contracts)),
        Operation::PutStructure { id, .. } => Some((id, Table::Structures)),
        Operation::PutProtocol { id, .. } => Some((id, Table::Protocols)),
        Operation::PutProtocolImplementation { id, .. } => {
            Some((id, Table::ProtocolImplementations))
        }
        _ => None,
    }
}

fn references_in_ir(node: &Value, name: &str, callback: &mut impl FnMut(&Value)) {
    match node {
        Value::Array(children) => {
            for child in children {
                references_in_ir(child, name, callback);
            }
        }
        Value::Object(fields) => {
            if let Some(pin) = fields.get(name) {
                callback(pin);
            }
            for (key, child) in fields {
                if key != name {
                    references_in_ir(child, name, callback);
                }
            }
        }
        _ => {}
    }
}

/// Collect typed local references from the structure slots of authored
/// payloads: bare `{"local": id}` type descriptors resolve structures;
/// `struct_impl_hash` slots (parent pins and exact references) resolve
/// structures; `contract_hash` slots resolve contracts. Exact hash values in
/// those slots are validated but not recorded.
fn structure_pins(node: &Value, refs: &mut Vec<(String, Table)>) -> Result<()> {
    match node {
        Value::Array(children) => {
            for child in children {
                structure_pins(child, refs)?;
            }
        }
        Value::Object(fields) => {
            if fields.len() == 1 {
                if let Some(local) = fields.get("local").and_then(Value::as_str) {
                    refs.push((local.to_owned(), Table::Structures));
                    return Ok(());
                }
            }
            for (key, child) in fields {
                let table = match key.as_str() {
                    "struct_impl_hash" => Table::Structures,
                    "contract_hash" => Table::Contracts,
                    _ => {
                        structure_pins(child, refs)?;
                        continue;
                    }
                };
                match child {
                    Value::String(hash) => {
                        if table == Table::Structures {
                            validate_structure_hash(hash)
                                .map_err(|error| invalid(error.to_string()))?;
                        } else {
                            require_hash(hash, key)?;
                        }
                    }
                    Value::Object(reference) if reference.len() == 1 => {
                        let id = reference.get("local").and_then(Value::as_str).ok_or_else(
                            || invalid(format!("invalid local reference in {key}")),
                        )?;
                        refs.push((id.to_owned(), table));
                    }
                    _ => return Err(invalid(format!("invalid reference in {key}"))),
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn local_references(operation: &Operation) -> Result<Vec<(String, Table)>> {
    fn push(reference: &Reference, table: Table, refs: &mut Vec<(String, Table)>) {
        if let Reference::Local { local } = reference {
            refs.push((local.clone(), table));
        }
    }
    fn pins(node: &Value, refs: &mut Vec<(String, Table)>) -> Result<()> {
        match node {
            Value::Array(children) => {
                for child in children {
                    pins(child, refs)?;
                }
            }
            Value::Object(fields) => {
                for (key, child) in fields {
                    let table = match key.as_str() {
                        "callee_impl_hash" => Table::Functions,
                        "required_contract_hash" => Table::Contracts,
                        _ => {
                            pins(child, refs)?;
                            continue;
                        }
                    };
                    match child {
                        Value::String(hash) => require_hash(hash, key)?,
                        Value::Object(reference) if reference.len() == 1 => {
                            let id = reference.get("local").and_then(Value::as_str).ok_or_else(
                                || invalid(format!("invalid local reference in {key}")),
                            )?;
                            refs.push((id.to_owned(), table));
                        }
                        _ => return Err(invalid(format!("invalid reference in {key}"))),
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    let mut refs = Vec::new();
    match operation {
        Operation::PutFunction {
            canonical_body,
            provided_contract,
            ..
        } => {
            push(provided_contract, Table::Contracts, &mut refs);
            pins(canonical_body, &mut refs)?;
        }
        Operation::PutInterface {
            public_contract, ..
        } => push(public_contract, Table::Contracts, &mut refs),
        Operation::PutStateContract {
            state_signature, ..
        } => {
            let value = serde_json::to_value(state_signature)
                .map_err(|error| invalid(error.to_string()))?;
            structure_pins(&value, &mut refs)?;
        }
        Operation::PutStructure {
            declaration,
            contract_hash,
            ..
        } => {
            if let Some(reference) = contract_hash {
                push(reference, Table::Contracts, &mut refs);
            }
            structure_pins(declaration, &mut refs)?;
        }
        Operation::PutProtocol { slots, .. } => {
            for slot in slots {
                let entry = slot
                    .as_object()
                    .ok_or_else(|| invalid("a protocol slot entry must be an object"))?;
                let reference = entry
                    .get("public_contract")
                    .ok_or_else(|| invalid("a protocol slot entry requires public_contract"))?;
                let reference: Reference = serde_json::from_value(reference.clone())
                    .map_err(|error| invalid(error.to_string()))?;
                push(&reference, Table::Contracts, &mut refs);
            }
        }
        Operation::PutProtocolImplementation {
            protocol,
            structure,
            providers,
            ..
        } => {
            push(protocol, Table::Protocols, &mut refs);
            push(structure, Table::Structures, &mut refs);
            for (slot, reference) in providers {
                require_text(slot, "slot name")?;
                push(reference, Table::Functions, &mut refs);
            }
        }
        _ => {}
    }
    Ok(refs)
}

struct Locals {
    identities: BTreeMap<String, String>,
    kinds: BTreeMap<String, Table>,
}

impl Locals {
    fn resolve(&self, reference: &Reference, table: Table) -> Result<String> {
        match reference {
            Reference::Hash(key) => {
                if matches!(table, Table::Structures | Table::Protocols) {
                    // Structure and protocol identities use the golden
                    // sha256: spelling.
                    validate_structure_hash(key).map_err(|error| invalid(error.to_string()))?;
                } else {
                    require_hash(key, "reference")?;
                }
                Ok(key.clone())
            }
            Reference::Local { local } => {
                if self.kinds.get(local) != Some(&table) {
                    return Err(missing(format!(
                        "local {local} does not identify a {}",
                        table.table()
                    )));
                }
                self.identities
                    .get(local)
                    .cloned()
                    .ok_or_else(|| missing(format!("unresolved local identity {local}")))
            }
        }
    }

    fn rewrite_ir(&self, value: &mut Value) -> Result<()> {
        match value {
            Value::Object(fields) => {
                for (key, child) in fields {
                    let table = match key.as_str() {
                        "callee_impl_hash" => Table::Functions,
                        "required_contract_hash" => Table::Contracts,
                        _ => {
                            self.rewrite_ir(child)?;
                            continue;
                        }
                    };
                    let reference = serde_json::from_value(child.clone())
                        .map_err(|e| invalid(e.to_string()))?;
                    *child = Value::String(self.resolve(&reference, table)?);
                }
            }
            Value::Array(children) => {
                for child in children {
                    self.rewrite_ir(child)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Replace typed local references in the structure slots of an authored
/// payload with their resolved exact identities: bare `{"local": id}` type
/// descriptors become the golden exact-reference object, and reference-valued
/// `struct_impl_hash` and `contract_hash` slots become exact hash strings.
/// The payload keeps declaration order; resolution happens before canonical
/// hashing so clients never supply a derived identity.
fn rewrite_structure_slots(node: &mut Value, locals: &Locals) -> Result<()> {
    match node {
        Value::Array(children) => {
            for child in children {
                rewrite_structure_slots(child, locals)?;
            }
        }
        Value::Object(fields) => {
            if fields.len() == 1 && fields.contains_key("local") {
                let reference: Reference = serde_json::from_value(node.take())
                    .map_err(|error| invalid(error.to_string()))?;
                // Type descriptors and role shapes spell exact references as
                // the golden reference object.
                *node = structure_reference(&locals.resolve(&reference, Table::Structures)?)
                    .map_err(|error| invalid(error.to_string()))?;
                return Ok(());
            }
            for (key, child) in fields.iter_mut() {
                let table = match key.as_str() {
                    "struct_impl_hash" => Table::Structures,
                    "contract_hash" => Table::Contracts,
                    _ => {
                        rewrite_structure_slots(child, locals)?;
                        continue;
                    }
                };
                let is_local = child
                    .as_object()
                    .is_some_and(|fields| fields.len() == 1 && fields.contains_key("local"));
                if is_local {
                    let reference: Reference = serde_json::from_value(child.take())
                        .map_err(|error| invalid(error.to_string()))?;
                    *child = Value::String(locals.resolve(&reference, table)?);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// The selected structure catalog for authored name resolution: the exact
/// declarations selected by the candidate version, or an empty catalog when
/// no version is selected yet.
fn structure_catalog(
    package: &Package,
    version: &Option<String>,
) -> Result<StructureCatalog> {
    match version {
        Some(version) => {
            let version_hash = version_identity(version)?;
            StructureCatalog::from_version(package, &version_hash)
                .map_err(|error| invalid(error.to_string()))
        }
        None => Ok(StructureCatalog::new()),
    }
}

fn put(
    package: &mut Package,
    baseline: &Package,
    operation: &Operation,
    locals: &Locals,
    version: &Option<String>,
) -> Result<String> {
    match operation {
        Operation::PutContract {
            rules,
            user_request_texts,
            previous,
            expected_hash,
            ..
        } => {
            check_edit(baseline, Table::Contracts, previous, expected_hash)?;
            let mut canonical = BTreeMap::new();
            for rule in rules {
                let content = canonical_rule(rule)?;
                let identity = rule_identity(&content)?;
                if canonical.insert(identity, content).is_some() {
                    return Err(invalid("duplicate contract rule"));
                }
            }
            let identity = contract_identity(
                &package.manifest,
                "function",
                &Value::Null,
                canonical.keys(),
            )?;
            let mut texts: BTreeSet<_> = user_request_texts.iter().cloned().collect();
            let mut reviews = Vec::new();
            if let Some(existing) = package.tables["contracts"].get(&identity) {
                if let Some(stored) = existing["user_request_texts"].as_array() {
                    texts.extend(stored.iter().filter_map(Value::as_str).map(str::to_owned));
                }
                if let Some(stored) = existing["review_records"].as_array() {
                    reviews.clone_from(stored);
                }
            }
            let content = json!({
                "contract_hash": identity, "contract_kind": "function",
                "user_request_texts": texts, "review_records": reviews
            });
            package
                .tables
                .get_mut("contracts")
                .expect("contract table")
                .insert(identity.clone(), content);
            for (rule_hash, mut content) in canonical {
                content["contract_hash"] = json!(identity);
                content["rule_hash"] = json!(rule_hash);
                insert_row(
                    package,
                    "contract_rules",
                    &format!("{identity}:{rule_hash}"),
                    content,
                )?;
            }
            Ok(identity)
        }
        Operation::PutFunction {
            signature,
            canonical_body,
            arch,
            os,
            provided_contract,
            previous,
            expected_hash,
            ..
        } => {
            check_edit(baseline, Table::Functions, previous, expected_hash)?;
            if !llmlang_spg::valid_binding_target(arch, os) {
                return Err(invalid("unregistered function architecture or OS target"));
            }
            let provided = locals.resolve(provided_contract, Table::Contracts)?;
            // Authored record slots canonicalize first: a catalog name becomes
            // the exact structure reference, and the & / &mut borrow forms
            // become the shared/exclusive borrow descriptors. Earlier editions
            // keep their signature text byte-for-byte.
            let signature = if supports_structures(&package.manifest.language_version) {
                crate::records::canonicalize_signature(
                    &package.manifest,
                    &structure_catalog(package, version)?,
                    &signature,
                )?
            } else {
                signature.clone()
            };
            let parsed = parse_function_signature(&package.manifest, &signature)
                .map_err(|error| invalid(error.to_string()))?;
            // C10: the C-boundary gate. Handle identities never cross a
            // callable boundary; the canonical grammar admits no descriptor
            // that could smuggle one, and this walk keeps that invariant
            // explicit (fail-closed on any smuggled shape).
            for parameter in parsed.typed["parameters"].as_array().unwrap_or(&Vec::new()) {
                crate::dispatch::boundary_rejects(&parameter["type"])?;
            }
            crate::dispatch::boundary_rejects(&parsed.typed["result"])?;
            let mut body = canonical_body.clone();
            if let Some(source) = body.as_str() {
                if parsed.clone().into_scalar().is_ok()
                    && !native::uses_source_primitive(source)
                    && !native::uses_native_numeric_source(source)
                {
                    scalar_source::lower(source)?;
                }
            } else {
                parsed
                    .clone()
                    .into_scalar()
                    .map_err(|error| invalid(error.to_string()))?;
                locals.rewrite_ir(&mut body)?;
                body = json!(scalar_source::render(&body)?);
            }
            let signature = package
                .stage_function_signature(&parsed.typed)
                .map_err(|error| invalid(error.to_string()))?;
            let identity = function_identity(&parsed.typed, &body, &provided, (arch, os))?;
            insert_row(
                package,
                "functions",
                &identity,
                json!({
                    "impl_hash": identity, "function_signature_hash": signature, "canonical_body": body,
                    "provided_contract_hash": provided, "arch": arch, "os": os
                }),
            )?;
            Ok(identity)
        }
        Operation::PutInterface {
            name,
            public_contract,
            previous,
            expected_hash,
            ..
        } => {
            check_edit(baseline, Table::Interfaces, previous, expected_hash)?;
            require_text(name, "interface name")?;
            let public = locals.resolve(public_contract, Table::Contracts)?;
            let identity = interface_identity(name, &public)?;
            insert_row(
                package,
                "interfaces",
                &identity,
                json!({
                    "interface_hash": identity, "name": name, "public_contract_hash": public
                }),
            )?;
            Ok(identity)
        }
        Operation::PutStateContract {
            rules,
            state_signature,
            kind,
            ..
        } => {
            if !supports_structures(&package.manifest.language_version) {
                return Err(invalid(format!(
                    "state contracts require language edition {STRUCTURE_LANGUAGE_VERSION}, found {}",
                    package.manifest.language_version
                )));
            }
            let mut signature_value = serde_json::to_value(state_signature)
                .map_err(|error| invalid(error.to_string()))?;
            rewrite_structure_slots(&mut signature_value, locals)?;
            let signature: StateSignature = serde_json::from_value(signature_value.clone())
                .map_err(|error| invalid(error.to_string()))?;
            super::state_contracts::validate_state_signature(&package.manifest, *kind, &signature)?;
            let mut canonical = BTreeMap::new();
            for rule in rules {
                super::state_contracts::validate_state_rule(&package.manifest, rule, &signature)?;
                let content =
                    serde_json::to_value(rule).map_err(|error| invalid(error.to_string()))?;
                let identity = state_rule_identity(&content)?;
                if canonical.insert(identity, content).is_some() {
                    return Err(invalid("duplicate state contract rule"));
                }
            }
            let identity = contract_identity(
                &package.manifest,
                kind.as_str(),
                &signature_value,
                canonical.keys(),
            )?;
            let mut texts: BTreeSet<_> = BTreeSet::new();
            let mut reviews = Vec::new();
            if let Some(existing) = package.tables["contracts"].get(&identity) {
                if let Some(stored) = existing["user_request_texts"].as_array() {
                    texts.extend(stored.iter().filter_map(Value::as_str).map(str::to_owned));
                }
                if let Some(stored) = existing["review_records"].as_array() {
                    reviews.clone_from(stored);
                }
            }
            let content = json!({
                "contract_hash": identity, "contract_kind": kind.as_str(),
                "state_signature": signature_value,
                "user_request_texts": texts, "review_records": reviews
            });
            package
                .tables
                .get_mut("contracts")
                .expect("contract table")
                .insert(identity.clone(), content);
            for (rule_hash, mut content) in canonical {
                content["contract_hash"] = json!(identity);
                content["rule_hash"] = json!(rule_hash);
                insert_row(
                    package,
                    "contract_rules",
                    &format!("{identity}:{rule_hash}"),
                    content,
                )?;
            }
            Ok(identity)
        }
        Operation::PutStructure {
            declaration,
            contract_hash,
            representation_requirements,
            ..
        } => {
            let mut authored = declaration.clone();
            rewrite_structure_slots(&mut authored, locals)?;
            if authored
                .as_object()
                .is_some_and(|fields| fields.contains_key("contract_hash"))
            {
                return Err(invalid(
                    "pass the attached contract as the operation's contract_hash reference, not inside the declaration payload",
                ));
            }
            let contract = contract_hash
                .as_ref()
                .map(|reference| locals.resolve(reference, Table::Contracts))
                .transpose()?;
            let mut resolved = StructureResolver::new();
            resolved
                .insert_package(package)
                .map_err(|error| invalid(error.to_string()))?;
            let mut canonical = canonicalize_declaration(
                &package.manifest,
                &structure_catalog(package, version)?,
                &authored,
            )
            .map_err(|error| invalid(error.to_string()))?;
            canonical.contract_hash = contract;
            let identities = package
                .stage_structure(&canonical, representation_requirements, &resolved)
                .map_err(|error| invalid(error.to_string()))?;
            Ok(identities.struct_impl_hash)
        }
        Operation::PutProtocol { name, slots, .. } => {
            let mut staged = Vec::new();
            for slot in slots {
                let entry = slot
                    .as_object()
                    .ok_or_else(|| invalid("a protocol slot entry must be an object"))?;
                if entry.len() != 3
                    || !entry.contains_key("name")
                    || !entry.contains_key("signature")
                    || !entry.contains_key("public_contract")
                {
                    return Err(invalid(
                        "a protocol slot entry must have exactly name, signature, and public_contract",
                    ));
                }
                let slot_name = entry["name"]
                    .as_str()
                    .ok_or_else(|| invalid("a protocol slot name must be a string"))?;
                let signature = entry["signature"]
                    .as_str()
                    .ok_or_else(|| invalid("a protocol slot signature must be canonical text"))?;
                let contract: Reference = serde_json::from_value(entry["public_contract"].clone())
                    .map_err(|error| invalid(error.to_string()))?;
                let contract = locals.resolve(&contract, Table::Contracts)?;
                // The canonical signature is validated against the
                // restricted Self rules and staged under its exact identity;
                // the slot pins the staged identity.
                let decoded = llmlang_spg::decode_slot_signature(&package.manifest, signature)
                    .map_err(|error| invalid(error.to_string()))?;
                let signature_hash = package
                    .stage_function_signature(&decoded.typed)
                    .map_err(|error| invalid(error.to_string()))?;
                staged.push(llmlang_spg::ProtocolSlot {
                    name: slot_name.to_owned(),
                    function_signature_hash: signature_hash,
                    public_contract_hash: contract,
                });
            }
            let identity = package
                .stage_protocol(name, &staged)
                .map_err(|error| invalid(error.to_string()))?;
            Ok(identity)
        }
        Operation::PutProtocolImplementation {
            protocol,
            structure,
            providers,
            ..
        } => {
            let protocol_hash = locals.resolve(protocol, Table::Protocols)?;
            let struct_impl_hash = locals.resolve(structure, Table::Structures)?;
            let staged_protocol = package
                .tables
                .get("protocols")
                .and_then(|rows| rows.get(&protocol_hash))
                .cloned()
                .ok_or_else(|| missing(format!("protocol {protocol_hash} is not staged in this package")))?;
            let slots = staged_protocol["slots"]
                .as_array()
                .ok_or_else(|| invalid("protocol slots must be an array"))?
                .to_vec();
            // The provider map is total and stored in protocol slot order.
            let mut ordered = Vec::new();
            for slot in &slots {
                let slot_name = slot["name"]
                    .as_str()
                    .ok_or_else(|| invalid("a protocol slot name must be a string"))?;
                let Some(reference) = providers.get(slot_name) else {
                    return Err(invalid(format!(
                        "the provider map is incomplete: slot {slot_name:?} has no provider"
                    )));
                };
                let provider = locals.resolve(reference, Table::Functions)?;
                ordered.push((slot_name.to_owned(), provider));
            }
            if ordered.len() != providers.len() {
                let known: BTreeSet<_> = ordered.iter().map(|(slot, _)| slot.as_str()).collect();
                let unknown = providers
                    .keys()
                    .filter(|slot| !known.contains(slot.as_str()))
                    .cloned()
                    .collect::<Vec<_>>();
                return Err(invalid(format!(
                    "the provider map names slots outside the protocol: {}",
                    unknown.join(", ")
                )));
            }
            let identity = package
                .stage_protocol_implementation(&protocol_hash, &struct_impl_hash, &ordered)
                .map_err(|error| invalid(error.to_string()))?;
            Ok(identity)
        }
        _ => unreachable!("only creations have local IDs"),
    }
}

fn create_objects(
    package: &mut Package,
    baseline: &Package,
    operations: &[Operation],
    version: &Option<String>,
) -> Result<Locals> {
    // Resolve all creations before applying selection operations. A request may
    // place a binding or a function before the objects it refers to. The
    // caller resolves set_version operations first, so creations canonicalize
    // authored structure names against the batch's selected version catalog.
    let mut pending = BTreeMap::new();
    let mut locals = Locals {
        identities: BTreeMap::new(),
        kinds: BTreeMap::new(),
    };
    for operation in operations {
        if let Some((id, table)) = local_id(operation) {
            require_text(id, "local ID")?;
            if locals.kinds.insert(id.to_string(), table).is_some() {
                return Err(invalid(format!("duplicate local ID {id}")));
            }
            pending.insert(id, (operation, local_references(operation)?));
        }
    }
    let mut remaining = BTreeMap::new();
    let mut dependents = BTreeMap::<String, Vec<&str>>::new();
    let mut ready = BTreeSet::new();
    for (&id, (_, refs)) in &pending {
        remaining.insert(id, refs.len());
        if refs.is_empty() {
            ready.insert(id);
        }
        for (dependency, table) in refs {
            if locals.kinds.get(dependency.as_str()) != Some(table) {
                return Err(missing(format!(
                    "local {dependency} does not identify a {}",
                    table.table()
                )));
            }
            dependents.entry(dependency.clone()).or_default().push(id);
        }
    }
    while let Some(id) = ready.pop_first() {
        let (operation, _) = pending.remove(id).expect("pending local ID");
        let identity = put(package, baseline, operation, &locals, version)?;
        locals.identities.insert(id.to_owned(), identity);
        for dependent in dependents.get(id).into_iter().flatten() {
            let count = remaining
                .get_mut(dependent)
                .expect("known local dependency");
            *count -= 1;
            if *count == 0 {
                ready.insert(dependent);
            }
        }
    }
    if !pending.is_empty() {
        return Err(conflict(format!(
            "cyclic local identities: {}",
            pending.keys().copied().collect::<Vec<_>>().join(", ")
        )));
    }
    Ok(locals)
}

fn references_to(
    package: &Package,
    exports: &Exports,
    selection: &Selection,
    table: Table,
    hash: &str,
) -> Result<BTreeSet<String>> {
    let mut references = BTreeSet::new();
    for (id, function) in &package.tables["functions"] {
        let found = match table {
            Table::Contracts => function["provided_contract_hash"].as_str() == Some(hash),
            Table::Functions | Table::Interfaces | Table::Structures | Table::Protocols
            | Table::ProtocolImplementations => false,
        };
        let pin = match table {
            Table::Contracts => Some("required_contract_hash"),
            Table::Functions => Some("callee_impl_hash"),
            Table::Interfaces | Table::Structures | Table::Protocols
            | Table::ProtocolImplementations => None,
        };
        let mut found_in_ir = false;
        if let Some(pin) = pin {
            let body = scalar_source::body(package, function)?;
            references_in_ir(&body, pin, &mut |value| {
                found_in_ir |= value.as_str() == Some(hash);
            });
        }
        if found || found_in_ir {
            references.insert(format!("functions/{id}"));
        }
    }
    if table == Table::Contracts {
        for (id, interface) in &package.tables["interfaces"] {
            if interface["public_contract_hash"].as_str() == Some(hash) {
                references.insert(format!("interfaces/{id}"));
            }
        }
    }
    for ((name, arch, os), (interface, implementation)) in exports {
        if (table == Table::Interfaces && interface == hash)
            || (table == Table::Functions && implementation == hash)
        {
            references.insert(format!("exports/{name}/{arch}/{os}"));
        }
    }
    if table == Table::Functions && selection.entry_point.as_deref() == Some(hash) {
        references.insert("entry_point".into());
    }
    Ok(references)
}

fn affected_functions(
    baseline: &Package,
    candidate: &Package,
    seeds: &BTreeSet<String>,
) -> Result<Vec<String>> {
    let mut dependents = BTreeMap::<String, BTreeSet<String>>::new();
    for graph in [baseline, candidate] {
        for (caller, function) in &graph.tables["functions"] {
            let body = scalar_source::body(graph, function)?;
            references_in_ir(&body, "callee_impl_hash", &mut |pin| {
                if let Some(callee) = pin.as_str() {
                    dependents
                        .entry(callee.to_owned())
                        .or_default()
                        .insert(caller.clone());
                }
            });
        }
    }
    let mut stack = seeds.iter().cloned().collect::<Vec<_>>();
    let mut affected = BTreeSet::new();
    while let Some(callee) = stack.pop() {
        for caller in dependents.get(&callee).into_iter().flatten() {
            if affected.insert(caller.clone()) {
                stack.push(caller.clone());
            }
        }
    }
    Ok(affected.into_iter().collect())
}

pub(crate) fn apply(
    package: &mut Package,
    selection: &mut Selection,
    operations: Value,
) -> Result<ChangeResult> {
    let operations: Vec<Operation> =
        serde_json::from_value(operations).map_err(|e| invalid(e.to_string()))?;
    if operations.is_empty() {
        return Err(invalid("a change set must contain at least one operation"));
    }
    let baseline = &*package;
    let mut candidate = baseline.clone();
    let mut selected = selection.clone();
    // Apply version selection first so creations resolve authored structure
    // names against the batch's selected version catalog.
    for operation in &operations {
        if let Operation::SetVersion {
            version,
            expected_version,
        } = operation
        {
            require_text(version, "version")?;
            check_expected(
                selected.version.as_ref(),
                expected_version.as_ref(),
                "package version",
            )?;
            selected.version = Some(version.clone());
        }
    }
    let locals = create_objects(&mut candidate, baseline, &operations, &selected.version)?;
    let mut exports = exports(baseline)?;
    let mut removed = BTreeMap::new();
    let mut seeds = BTreeSet::new();
    for operation in operations {
        match operation {
            Operation::SetVersion { .. } => {}
            Operation::BindStructure {
                name,
                structure,
                expected_structure,
            } => {
                llmlang_spg::validate_qualified_name(&name)
                    .map_err(|error| invalid(error.to_string()))?;
                let structure = locals.resolve(&structure, Table::Structures)?;
                let declaration = candidate.tables["structures"].get(&structure).ok_or_else(
                    || missing(format!("structure binding selects missing declaration {structure}")),
                )?;
                let declaration = StructureDeclaration::decode(
                    &candidate.manifest,
                    &declaration["canonical_declaration"],
                )
                .map_err(|error| invalid(error.to_string()))?;
                if declaration.name != name {
                    return Err(invalid(format!(
                        "structure binding name {name:?} does not agree with the declaration {:?}",
                        declaration.name
                    )));
                }
                // The expected binding is required and nullable: null asserts
                // that the name is unselected, a hash asserts the exact
                // current selection (ADR-054 bind_structure).
                check_expected(
                    selected.structures.get(&name),
                    expected_structure.as_ref(),
                    "structure binding",
                )?;
                selected.structures.insert(name, structure);
            }
            Operation::UnbindStructure {
                name,
                expected_structure,
            } => {
                llmlang_spg::validate_qualified_name(&name)
                    .map_err(|error| invalid(error.to_string()))?;
                validate_structure_hash(&expected_structure)
                    .map_err(|error| invalid(error.to_string()))?;
                check_expected(
                    selected.structures.get(&name),
                    Some(&expected_structure),
                    "structure binding",
                )?;
                // Exact pins in structures, signatures, and parent references
                // are untouched; only the revision-scoped selection is removed.
                selected.structures.remove(&name);
            }
            Operation::PinDependency {
                name,
                snapshot_id,
                expected_snapshot_id,
            } => {
                require_text(&name, "dependency name")?;
                require_hash(&snapshot_id, "dependency snapshot ID")?;
                let deps = &mut candidate.manifest.dependencies;
                check_expected(
                    deps.get(&name),
                    expected_snapshot_id.as_ref(),
                    "dependency pin",
                )?;
                deps.insert(name, snapshot_id);
            }
            Operation::UnpinDependency {
                name,
                expected_snapshot_id,
            } => {
                let deps = &mut candidate.manifest.dependencies;
                check_expected(
                    deps.get(&name),
                    Some(&expected_snapshot_id),
                    "dependency pin",
                )?;
                deps.remove(&name);
            }
            Operation::Bind {
                interface,
                implementation,
                arch,
                os,
                expected_implementation,
            } => {
                if !llmlang_spg::valid_binding_target(&arch, &os) {
                    return Err(invalid("unregistered binding architecture or OS target"));
                }
                let interface = locals.resolve(&interface, Table::Interfaces)?;
                let implementation = locals.resolve(&implementation, Table::Functions)?;
                let name =
                    string(row(&candidate, Table::Interfaces, &interface)?, "name")?.to_owned();
                let key = (name, arch, os);
                let prior = exports.get(&key);
                check_expected(
                    prior.map(|pair| &pair.1),
                    expected_implementation.as_ref(),
                    "export binding",
                )?;
                if let Some((_, old)) = prior {
                    if old != &implementation {
                        seeds.insert(old.clone());
                    }
                }
                exports.insert(key, (interface, implementation));
            }
            Operation::Unbind {
                name,
                arch,
                os,
                expected_implementation,
            } => {
                if !llmlang_spg::valid_binding_target(&arch, &os) {
                    return Err(invalid("unregistered binding architecture or OS target"));
                }
                let key = (name, arch, os);
                check_expected(
                    exports.get(&key).map(|pair| &pair.1),
                    Some(&expected_implementation),
                    "export binding",
                )?;
                exports.remove(&key);
                seeds.insert(expected_implementation);
            }
            Operation::SetEntryPoint {
                implementation,
                expected_implementation,
            } => {
                check_expected(
                    selected.entry_point.as_ref(),
                    expected_implementation.as_ref(),
                    "entry point",
                )?;
                selected.entry_point = implementation
                    .as_ref()
                    .map(|reference| locals.resolve(reference, Table::Functions))
                    .transpose()?;
            }
            Operation::RemoveObject {
                table,
                identity,
                expected_hash,
            } => {
                if matches!(
                    table,
                    Table::Structures | Table::Protocols | Table::ProtocolImplementations
                ) {
                    return Err(invalid(
                        "structure and protocol revisions are immutable; they stay addressable by their exact identities",
                    ));
                }
                let current = row(&candidate, table, &identity)?;
                check_expected(
                    Some(&hash(&identity, current)?),
                    Some(&expected_hash),
                    "removed object hash",
                )?;
                candidate
                    .tables
                    .get_mut(table.table())
                    .expect("known table")
                    .remove(&identity);
                if table == Table::Contracts {
                    candidate
                        .tables
                        .get_mut("contract_rules")
                        .expect("rules table")
                        .retain(|_, rule| rule["contract_hash"].as_str() != Some(&identity));
                }
                if table == Table::Functions {
                    seeds.insert(identity.clone());
                }
                removed.insert((table.table(), identity), table);
            }
            Operation::PutFunction {
                previous: Some(previous),
                ..
            } => {
                seeds.insert(previous);
            }
            Operation::PutContract {
                previous: Some(previous),
                ..
            } => {
                // Both provided and required contract pins affect existing paths.
                for graph in [baseline, &candidate] {
                    seeds.extend(
                        references_to(graph, &exports, &selected, Table::Contracts, &previous)?
                            .into_iter()
                            .filter_map(|reference| {
                                reference.strip_prefix("functions/").map(str::to_owned)
                            }),
                    );
                }
            }
            Operation::PutInterface {
                previous: Some(previous),
                ..
            } => {
                seeds.extend(
                    exports
                        .values()
                        .filter(|(interface, _)| interface == &previous)
                        .map(|(_, implementation)| implementation.clone()),
                );
            }
            Operation::PutFunction { .. }
            | Operation::PutContract { .. }
            | Operation::PutInterface { .. }
            // Creations are applied by create_objects; they carry no
            // selection effects and no removed-object seeds.
            | Operation::PutStateContract { .. }
            | Operation::PutStructure { .. }
            | Operation::PutProtocol { .. }
            | Operation::PutProtocolImplementation { .. } => {}
        }
    }
    for ((_, identity), table) in removed {
        let references = references_to(&candidate, &exports, &selected, table, &identity)?;
        if !references.is_empty() {
            return Err(conflict(format!(
                "cannot remove {identity}; retained references: {}",
                references.into_iter().collect::<Vec<_>>().join(", ")
            )));
        }
    }
    // Verification obligations apply to an accepted revision and are
    // re-derived by the validation flow. Verification runs are retained
    // selectively: obligations::replace drops the runs of obligations that
    // no longer derive, so unaffected obligations keep their cached
    // evidence (the runs writer's invalidation model).
    candidate
        .tables
        .get_mut("verification_obligations")
        .expect("verification table")
        .clear();
    write_selection(&mut candidate, &selected, &exports)?;
    let affected_functions = affected_functions(baseline, &candidate, &seeds)?;
    *package = candidate;
    *selection = selected;
    Ok(ChangeResult {
        identities: locals.identities,
        affected_functions,
    })
}

pub(crate) fn check_identities(package: &Package, selection: &Selection) -> Result<()> {
    let mut rules = BTreeMap::<String, BTreeSet<String>>::new();
    for (key, row) in &package.tables["contract_rules"] {
        let contract = string(row, "contract_hash")?;
        let identity = string(row, "rule_hash")?;
        let mut body = row.clone();
        let fields = body.as_object_mut().expect("rule row");
        fields.remove("contract_hash");
        fields.remove("rule_hash");
        // State rule kinds and function rule kinds carry different columns and
        // hash under their own domains.
        let recomputed = match string(&body, "kind")? {
            kind if is_state_rule_kind(kind) => {
                let rule: StateRule = serde_json::from_value(body.clone())
                    .map_err(|error| invalid(format!("invalid state contract rule: {error}")))?;
                state_rule_identity(&serde_json::to_value(&rule).map_err(|e| invalid(e.to_string()))?)?
            }
            _ => {
                let rule = serde_json::from_value(body.clone())
                    .map_err(|error| invalid(format!("invalid contract rule: {error}")))?;
                rule_identity(&canonical_rule(&rule)?)?
            }
        };
        if recomputed != identity || key != &format!("{contract}:{identity}") {
            return Err(invalid(format!("invalid rule identity {key}")));
        }
        rules
            .entry(contract.into())
            .or_default()
            .insert(identity.into());
    }
    for (key, row) in &package.tables["contracts"] {
        if string(row, "contract_hash")? != key
            || contract_identity(
                &package.manifest,
                string(row, "contract_kind")?,
                &row["state_signature"],
                rules.get(key).into_iter().flatten(),
            )? != *key
        {
            return Err(invalid(format!("invalid contract identity {key}")));
        }
    }
    for (key, row) in &package.tables["interfaces"] {
        if string(row, "interface_hash")? != key
            || interface_identity(string(row, "name")?, string(row, "public_contract_hash")?)?
                != *key
        {
            return Err(invalid(format!("invalid interface identity {key}")));
        }
    }
    let exports = exports(package)?;
    let mut candidate = package.clone();
    write_selection(&mut candidate, selection, &exports)?;
    for table in ["versions", "bindings", "structure_bindings"] {
        if candidate.tables[table] != package.tables[table] {
            return Err(invalid(format!("invalid identities in {table}")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::Manifest;

    #[test]
    fn resolve_forward_local_references_and_reject_cycles_atomically() {
        let mut package = Package::empty(Manifest {
            language_version: llmlang_spg::LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let mut selection = Selection::default();
        let signature = "() -> I64";
        let contract = json!({
            "op": "put_contract", "id": "contract",
            "rules": [{"kind": "ensures", "predicate": "result == 42"}]
        });
        let function = |id, body: Value| {
            json!({
                "op": "put_function", "id": id, "signature": signature,
                "canonical_body": [["return", body]],
                "provided_contract": {"local": "contract"}
            })
        };
        let call = |callee| {
            json!({
                "callee_impl_hash": {"local": callee},
                "required_contract_hash": {"local": "contract"},
                "arguments": []
            })
        };
        let previous = package.clone();
        let error = apply(
            &mut package,
            &mut selection,
            json!([
                function("caller", call("callee")),
                function("callee", call("caller")),
                contract
            ]),
        )
        .unwrap_err();
        assert_eq!(error.code, "Conflict");
        assert_eq!(package, previous);

        let result = apply(
            &mut package,
            &mut selection,
            json!([
                function("caller", call("callee")),
                function("callee", json!(["i64", 42])),
                contract
            ]),
        )
        .unwrap();
        let caller = &package.tables["functions"][&result.identities["caller"]];
        assert_eq!(
            scalar_source::body(&package, caller).unwrap()[0][1]["callee_impl_hash"],
            result.identities["callee"],
        );
        check_identities(&package, &selection).unwrap();
    }

    fn structures_package() -> Package {
        Package::empty(Manifest {
            language_version: llmlang_spg::STRUCTURE_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        })
    }

    /// One batch authoring a state contract, a structure declaration, its
    /// name binding, and an ordinary scalar function (C02 acceptance,
    /// positive case; no runtime instances exist in this slice).
    fn authoring_operations() -> Value {
        json!([
            {"op": "set_version", "version": "1.0.0", "expected_version": null},
            {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
             "state_signature": {
                 "roles": [{"name": "self", "shape": {"fields": [
                     {"name": "balance", "type": "I64"}
                 ]}}],
                 "compatibility": "static"},
             "rules": [{"kind": "invariant", "predicate": "self.balance >= 0",
                        "check_boundary": "operation_exit"}]},
            {"op": "put_structure", "id": "account",
             "declaration": {"name": "bank.Account",
                             "fields": [{"name": "balance", "type": "I64"}],
                             "parents": [], "field_access": "owner",
                             "copy_policy": "structural"},
             "contract_hash": {"local": "account_contract"},
             "representation_requirements": {}},
            {"op": "bind_structure", "name": "bank.Account",
             "structure": {"local": "account"}, "expected_structure": null},
            {"op": "put_contract", "id": "fn_contract",
             "rules": [{"kind": "ensures", "predicate": "result == 42"}]},
            {"op": "put_function", "id": "answer", "signature": "() -> I64",
             "canonical_body": [["return", ["i64", 42]]],
             "provided_contract": {"local": "fn_contract"}},
            {"op": "put_interface", "id": "public", "name": "bank.answer",
             "public_contract": {"local": "fn_contract"}},
            {"op": "bind", "interface": {"local": "public"},
             "implementation": {"local": "answer"}, "expected_implementation": null},
        ])
    }

    fn authored_other(name: &str, field_type: Value) -> Value {
        json!({
            "op": "put_structure", "id": "other",
            "declaration": {"name": name,
                            "fields": [{"name": "balance", "type": field_type}],
                            "parents": [], "field_access": "owner",
                            "copy_policy": "structural"},
            "representation_requirements": {}
        })
    }

    #[test]
    fn structures_state_contracts_and_functions_share_one_change_set() {
        let mut package = structures_package();
        let mut selection = Selection::default();
        let result = apply(&mut package, &mut selection, authoring_operations()).unwrap();
        let identities = &result.identities;
        assert_eq!(
            identities.keys().collect::<Vec<_>>(),
            vec!["account", "account_contract", "answer", "fn_contract", "public"]
        );
        let account = &identities["account"];
        assert!(account.starts_with("sha256:"));

        // The state contract row carries its signature and rules.
        let contract = &package.tables["contracts"][&identities["account_contract"]];
        assert_eq!(contract["contract_kind"], json!("structure"));
        let rule = package
            .tables["contract_rules"]
            .values()
            .find(|rule| rule["contract_hash"].as_str() == Some(identities["account_contract"].as_str()))
            .unwrap();
        assert_eq!(rule["kind"], json!("invariant"));
        assert_eq!(rule["check_boundary"], json!("operation_exit"));

        // The declaration is staged with its attachment, and the binding
        // selects it for the candidate version.
        let structure = &package.tables["structures"][account];
        assert_eq!(
            structure["canonical_declaration"]["contract_hash"],
            json!(identities["account_contract"])
        );
        let version_hash = package.tables["versions"].keys().next().unwrap().clone();
        assert_eq!(
            package.tables["structure_bindings"]
                [&format!("{version_hash}:bank.Account")]["struct_impl_hash"],
            json!(account)
        );
        // The selection digest covers the structure selection (v4 domain).
        assert_eq!(
            package.tables["versions"][&version_hash]["binding_hash"],
            json!(binding_identity(&package, &version_hash).unwrap())
        );
        assert_eq!(selection.structures["bank.Account"], *account);

        // The catalog resolves the authored name to the exact reference, and
        // identity validation passes for the whole candidate.
        let catalog =
            StructureCatalog::from_version(&package, &version_hash).unwrap();
        assert_eq!(catalog.resolve("bank.Account"), Some(account.as_str()));
        let resolved = llmlang_spg::canonicalize_type_descriptor(
            &package.manifest,
            &catalog,
            &json!("bank.Account"),
        )
        .unwrap();
        assert_eq!(resolved, json!({"struct_impl_hash": account}));
        check_identities(&package, &selection).unwrap();

        // Local references resolve regardless of order inside the batch: a
        // declaration may precede the structure it references, and the
        // nested field pins the earlier declaration exactly.
        let nested = apply(&mut package, &mut selection, json!([
            {"op": "put_structure", "id": "line",
             "declaration": {"name": "bank.Line",
                             "fields": [{"name": "start", "type": {"local": "ref"}}],
                             "parents": [], "field_access": "owner",
                             "copy_policy": "structural"},
             "representation_requirements": {}},
            {"op": "put_structure", "id": "ref",
             "declaration": {"name": "bank.Ref", "fields": [], "parents": [],
                             "field_access": "open", "copy_policy": "structural"},
             "representation_requirements": {}},
        ]))
        .unwrap();
        let line = &package.tables["structures"][&nested.identities["line"]];
        assert!(line["canonical_declaration"].to_string().contains(&nested.identities["ref"]));
        check_identities(&package, &selection).unwrap();
    }

    #[test]
    fn structure_batch_negatives_leave_the_revision_intact() {
        let mut package = structures_package();
        let mut selection = Selection::default();
        let accepted = apply(&mut package, &mut selection, authoring_operations()).unwrap();
        let account = accepted.identities["account"].clone();
        let fn_contract = accepted.identities["fn_contract"].clone();
        let attached = json!({
            "op": "put_structure", "id": "other",
            "declaration": {"name": "bank.Other",
                            "fields": [{"name": "balance", "type": "I64"}],
                            "parents": [], "field_access": "owner",
                            "copy_policy": "structural"},
            "contract_hash": {"local": "attached_contract"},
            "representation_requirements": {}
        });

        // Mismatched contract kind: a domain contract cannot attach to a
        // structure; only a structure contract with a matching self view can.
        let mut batch = json!([
            {"op": "put_state_contract", "id": "attached_contract", "kind": "domain",
             "state_signature": {
                 "roles": [
                     {"name": "left", "shape": {"fields": [{"name": "balance", "type": "I64"}]}},
                     {"name": "right", "shape": {"fields": [{"name": "balance", "type": "I64"}]}}
                 ],
                 "compatibility": "static"},
             "rules": []},
            attached,
        ]);
        let previous = package.clone();
        let error = apply(&mut package, &mut selection, batch.clone()).unwrap_err();
        assert!(error.message.contains("structure contract"), "{}", error.message);
        assert_eq!(package, previous);

        // Incompatible state signature: the self view disagrees with the
        // declared fields.
        *batch.get_mut(0).unwrap() = json!({
            "op": "put_state_contract", "id": "attached_contract", "kind": "structure",
            "state_signature": {
                "roles": [{"name": "self", "shape": {"fields": [
                    {"name": "balance", "type": "Bool"}
                ]}}],
                "compatibility": "static"},
            "rules": []
        });
        let error = apply(&mut package, &mut selection, batch).unwrap_err();
        assert!(error.message.contains("state signature"), "{}", error.message);
        assert_eq!(package, previous);

        // Wrong local reference kind: a function local is not a structure.
        let previous = package.clone();
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_function", "id": "fn", "signature": "() -> I64",
             "canonical_body": [["return", ["i64", 0]]],
             "provided_contract": fn_contract},
            authored_other("bank.Other", json!({"local": "fn"})),
        ]))
        .unwrap_err();
        assert_eq!(error.code, "MissingReference");
        assert!(error.message.contains("does not identify a structures"), "{}", error.message);
        assert_eq!(package, previous);

        // Structural predicate and boundary validation.
        let signature = json!({
            "roles": [{"name": "self", "shape": {"fields": [
                {"name": "balance", "type": "I64"}
            ]}}],
            "compatibility": "static"
        });
        for (predicate, boundary, needle) in [
            ("self.balanc >= 0", "write", "no field"),
            ("before.self.balance >= 0", "write", "transition-only"),
            ("self.balance >= 0", "return", "boundary"),
        ] {
            let previous = package.clone();
            let error = apply(&mut package, &mut selection, json!([
                {"op": "put_state_contract", "id": "bad_rules", "kind": "structure",
                 "state_signature": signature.clone(), "rules": [
                     {"kind": "invariant", "predicate": predicate,
                      "check_boundary": boundary}
                 ]},
            ]))
            .unwrap_err();
            assert!(error.message.contains(needle), "{}: {}", needle, error.message);
            assert_eq!(package, previous);
        }

        // Unauthorized selection: replacing a live selection while claiming
        // there is none conflicts.
        let previous = package.clone();
        let error = apply(&mut package, &mut selection, json!([
            {"op": "bind_structure", "name": "bank.Account", "structure": account,
             "expected_structure": null},
        ]))
        .unwrap_err();
        assert_eq!(error.code, "Conflict");
        assert!(error.message.contains("structure binding"), "{}", error.message);
        assert_eq!(package, previous);

        // Stale expected binding: the named hash is not the current selection.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "bind_structure", "name": "bank.Account", "structure": account,
             "expected_structure": format!("sha256:{}", "9".repeat(64))},
        ]))
        .unwrap_err();
        assert_eq!(error.code, "Conflict");
        assert_eq!(package, previous);

        // The expected binding is required (nullable), not optional.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "bind_structure", "name": "bank.Account", "structure": account},
        ]))
        .unwrap_err();
        assert!(error.message.contains("expected_structure"), "{}", error.message);
        assert_eq!(package, previous);
    }

    #[test]
    fn unbind_preserves_pins_and_blocks_new_lookups() {
        let mut package = structures_package();
        let mut selection = Selection::default();
        let accepted = apply(&mut package, &mut selection, authoring_operations()).unwrap();
        let account = accepted.identities["account"].clone();
        let version_hash = package.tables["versions"].keys().next().unwrap().clone();
        let digest_before = package.tables["versions"][&version_hash]["binding_hash"].clone();

        // Unbind with the exact current selection removes only the
        // revision-scoped selection.
        let unbound = apply(&mut package, &mut selection, json!([
            {"op": "unbind_structure", "name": "bank.Account",
             "expected_structure": account},
        ]))
        .unwrap();
        assert!(unbound.affected_functions.is_empty());
        assert!(selection.structures.is_empty());
        assert!(package.tables["structure_bindings"].is_empty());
        assert!(package.tables["structures"].contains_key(&account));
        // The version selection digest covered the removed selection.
        assert_ne!(
            package.tables["versions"][&version_hash]["binding_hash"],
            digest_before
        );
        check_identities(&package, &selection).unwrap();

        // The historic pin stays addressable, but new authored lookups
        // through the name fail.
        let catalog = StructureCatalog::from_version(&package, &version_hash).unwrap();
        assert!(catalog.resolve("bank.Account").is_none());
        let error = llmlang_spg::canonicalize_type_descriptor(
            &package.manifest,
            &catalog,
            &json!("bank.Account"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("not selected"), "{}", error.to_string());

        // Unbinding with a stale expectation conflicts without mutation.
        let previous = package.clone();
        let error = apply(&mut package, &mut selection, json!([
            {"op": "unbind_structure", "name": "bank.Account",
             "expected_structure": format!("sha256:{}", "1".repeat(64))},
        ]))
        .unwrap_err();
        assert_eq!(error.code, "Conflict");
        assert_eq!(package, previous);

        // The name can be bound again against the same exact declaration.
        apply(&mut package, &mut selection, json!([
            {"op": "bind_structure", "name": "bank.Account", "structure": account,
             "expected_structure": null},
        ]))
        .unwrap();
        assert_eq!(selection.structures["bank.Account"], account);
        assert!(package.tables["structure_bindings"]
            .contains_key(&format!("{version_hash}:bank.Account")));
        check_identities(&package, &selection).unwrap();
    }

    #[test]
    fn domain_contracts_author_with_named_typed_roles() {
        let mut package = structures_package();
        let mut selection = Selection::default();
        let result = apply(&mut package, &mut selection, json!([
            {"op": "set_version", "version": "1", "expected_version": null},
            {"op": "put_state_contract", "id": "domain_contract", "kind": "domain",
             "state_signature": {
                 "roles": [
                     {"name": "source", "shape": {"fields": [{"name": "balance", "type": "I64"}]}},
                     {"name": "destination", "shape": {"fields": [{"name": "balance", "type": "I64"}]}},
                 ],
                 "compatibility": "runtime"},
             "rules": [{"kind": "transition",
                        "predicate": "after.source.balance == before.source.balance - 1",
                        "check_boundary": "transaction_commit"}]},
            {"op": "put_contract", "id": "fn_contract", "rules": []},
            {"op": "put_function", "id": "answer", "signature": "() -> I64",
             "canonical_body": [["return", ["i64", 42]]],
             "provided_contract": {"local": "fn_contract"}},
        ]))
        .unwrap();
        let contract = &package.tables["contracts"][&result.identities["domain_contract"]];
        assert_eq!(contract["contract_kind"], json!("domain"));
        let rule = package.tables["contract_rules"].values().next().unwrap();
        assert_eq!(rule["kind"], json!("transition"));
        assert_eq!(rule["check_boundary"], json!("transaction_commit"));
        check_identities(&package, &selection).unwrap();

        // Scalar editions do not define state contracts.
        let mut scalar = Package::empty(Manifest {
            language_version: llmlang_spg::LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let mut scalar_selection = Selection::default();
        let error = apply(&mut scalar, &mut scalar_selection, json!([
            {"op": "put_state_contract", "id": "late", "kind": "domain",
             "state_signature": {
                 "roles": [{"name": "self", "shape": {"fields": []}}],
                 "compatibility": "static"},
             "rules": []},
        ]))
        .unwrap_err();
        assert!(error
                .message
                .contains("state contracts require language edition 1.5.8.0.0"), "{}", error.message);
    }

    /// C09 authoring: the declaration batch binds the receiver structure.
    fn protocol_declaration_operations() -> Value {
        json!([
            {"op": "set_version", "version": "1.0.0", "expected_version": null},
            {"op": "put_structure", "id": "account",
             "declaration": {"name": "bank.Account",
                             "fields": [{"name": "balance", "type": "I64"}],
                             "parents": [], "field_access": "owner",
                             "copy_policy": "structural"},
             "representation_requirements": {}},
            {"op": "bind_structure", "name": "bank.Account",
             "structure": {"local": "account"}, "expected_structure": null},
        ])
    }

    /// C09 authoring: the writer batch stages a provider method, a slot
    /// contract, a protocol, and its exact implementation. Authored catalog
    /// names resolve against the selected version at creation time, so the
    /// declaration batch precedes this one.
    fn protocol_operations(account: &str) -> Value {
        json!([
            {"op": "put_contract", "id": "slot_contract",
             "rules": [{"kind": "requires", "predicate": "amount >= 0"},
                       {"kind": "ensures", "predicate": "result >= 0"}]},
            {"op": "put_function", "id": "provider",
             "signature": "(self: &bank.Account, amount: I64) -> I64",
             "canonical_body": "self.balance + amount",
             "provided_contract": {"local": "slot_contract"}},
            {"op": "put_protocol", "id": "drawable", "name": "bank.Depositable",
             "slots": [{"name": "deposit",
                        "signature": "(self: {\"self\":\"shared\"}, amount: I64) -> I64",
                        "public_contract": {"local": "slot_contract"}}]},
            {"op": "put_protocol_implementation", "id": "impl",
             "protocol": {"local": "drawable"}, "structure": account,
             "providers": {"deposit": {"local": "provider"}}},
        ])
    }

    #[test]
    fn protocols_and_implementations_author_with_deterministic_identities() {
        let mut package = structures_package();
        let mut selection = Selection::default();
        apply(&mut package, &mut selection, protocol_declaration_operations()).unwrap();
        let account = selection.structures["bank.Account"].clone();
        let first = apply(&mut package, &mut selection, protocol_operations(&account)).unwrap();
        let protocol = &first.identities["drawable"];
        let implementation = &first.identities["impl"];
        assert!(protocol.starts_with("sha256:"));
        assert!(implementation.starts_with("sha256:"));
        let provider = &first.identities["provider"];

        // The rows carry the ADR payload; the provider map is stored in
        // protocol slot order.
        let row = &package.tables["protocols"][protocol];
        assert_eq!(row["name"], json!("bank.Depositable"));
        let slot_signature = row["slots"][0]["function_signature_hash"]
            .as_str()
            .unwrap();
        let content = &package.tables["function_signatures"][slot_signature]
            ["function_signature_content"];
        assert_eq!(
            content,
            &json!("(self: {\"self\":\"shared\"}, amount: I64) -> I64"),
        );
        let row = &package.tables["protocol_implementations"][implementation];
        assert_eq!(row["protocol_hash"], json!(protocol));
        assert_eq!(row["struct_impl_hash"], json!(account));
        assert_eq!(
            row["providers"],
            json!([{"slot": "deposit", "impl_hash": provider}])
        );
        check_identities(&package, &selection).unwrap();

        // Restaging identical content is idempotent: the same batch yields
        // the same identities.
        let repackaged = apply(&mut package, &mut selection, protocol_operations(&account)).unwrap();
        assert_eq!(repackaged.identities["drawable"], *protocol);
        assert_eq!(repackaged.identities["impl"], *implementation);

        // A different provider body is a different function and a different
        // implementation identity; the protocol identity is unchanged.
        let mut changed = protocol_operations(&account).to_string();
        changed = changed.replace("self.balance + amount", "amount * 2");
        let changed: Value = serde_json::from_str(&changed).unwrap();
        let second = apply(&mut package, &mut selection, changed).unwrap();
        assert_eq!(second.identities["drawable"], *protocol);
        assert_ne!(second.identities["impl"], *implementation);
        assert_ne!(second.identities["provider"], *provider);
        check_identities(&package, &selection).unwrap();
    }

    #[test]
    fn protocol_batch_negatives_leave_the_revision_intact() {
        let mut package = structures_package();
        let mut selection = Selection::default();
        apply(&mut package, &mut selection, protocol_declaration_operations()).unwrap();
        let account = selection.structures["bank.Account"].clone();
        let accepted = apply(&mut package, &mut selection, protocol_operations(&account)).unwrap();
        let drawable = accepted.identities["drawable"].clone();
        let slot_contract = accepted.identities["slot_contract"].clone();
        let provider_hash = accepted.identities["provider"].clone();

        let previous = package.clone();
        // Duplicate slot names are rejected.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_protocol", "id": "dup", "name": "bank.Dup",
             "slots": [
                 {"name": "deposit",
                  "signature": "(self: {\"self\":\"shared\"}, amount: I64) -> I64",
                  "public_contract": {"local": "slot"}},
                 {"name": "deposit",
                  "signature": "(self: {\"self\":\"shared\"}, amount: I64) -> I64",
                  "public_contract": {"local": "slot"}},
             ]},
            {"op": "put_contract", "id": "slot", "rules": []},
        ]))
        .unwrap_err();
        assert!(error.message.contains("duplicate protocol slot"), "{}", error.message);
        assert_eq!(package, previous);

        // Unsupported Self placement: Self outside the receiver.
        for signature in [
            "(amount: I64, self: {\"self\":\"shared\"}) -> I64",
            "(self: {\"self\":\"shared\"}, other: {\"self\":\"owning\"}) -> I64",
            "(self: {\"self\":\"shared\"}, amount: I64) -> {\"self\":\"owning\"}",
        ] {
            let error = apply(&mut package, &mut selection, json!([
                {"op": "put_protocol", "id": "misplaced", "name": "bank.Misplaced",
                 "slots": [{"name": "deposit", "signature": signature,
                            "public_contract": {"local": "slot"}}]},
                {"op": "put_contract", "id": "slot", "rules": []},
            ]))
            .unwrap_err();
            assert!(
                error.message.contains("Self"),
                "{signature}: {}",
                error.message
            );
            assert_eq!(package, previous);
        }

        // A slot contract must be a function contract.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_state_contract", "id": "state", "kind": "structure",
             "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                 {"name": "balance", "type": "I64"}]}}],
                 "compatibility": "static"},
             "rules": []},
            {"op": "put_protocol", "id": "stateful", "name": "bank.Stateful",
             "slots": [{"name": "deposit",
                        "signature": "(self: {\"self\":\"shared\"}, amount: I64) -> I64",
                        "public_contract": {"local": "state"}}]},
        ]))
        .unwrap_err();
        assert!(error.message.contains("function contract"), "{}", error.message);
        assert_eq!(package, previous);

        // A missing provider slot is rejected; an unknown slot name too.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_protocol_implementation", "id": "incomplete",
             "protocol": drawable, "structure": account,
             "providers": {}},
        ]))
        .unwrap_err();
        assert!(error.message.contains("minProperties") || error.message.contains("incomplete") || error.message.contains("every slot"), "{}", error.message);
        assert_eq!(package, previous);
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_protocol_implementation", "id": "incomplete",
             "protocol": drawable, "structure": account,
             "providers": {"deposit": provider_hash, "steal": provider_hash}},
        ]))
        .unwrap_err();
        assert!(error.message.contains("outside the protocol"), "{}", error.message);
        assert_eq!(package, previous);

        // A wrong receiver: the provider's receiver mode disagrees with the
        // slot.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_function", "id": "exclusive_provider",
             "signature": "(self: &mut bank.Account, amount: I64) -> I64",
             "canonical_body": "self.balance + amount",
             "provided_contract": slot_contract},
            {"op": "put_protocol_implementation", "id": "wrong",
             "protocol": drawable, "structure": account,
             "providers": {"deposit": {"local": "exclusive_provider"}}},
        ]))
        .unwrap_err();
        assert!(
            error.message.contains("does not match the slot signature"),
            "{}",
            error.message
        );
        assert_eq!(package, previous);

        // A platform-scoped function cannot provide a slot directly.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_function", "id": "scoped_provider",
             "signature": "(self: &bank.Account, amount: I64) -> I64",
             "canonical_body": "self.balance + amount",
             "provided_contract": slot_contract,
             "arch": "x86_64", "os": "linux"},
            {"op": "put_protocol_implementation", "id": "scoped",
             "protocol": drawable, "structure": account,
             "providers": {"deposit": {"local": "scoped_provider"}}},
        ]))
        .unwrap_err();
        assert!(error.message.contains("platform-independent"), "{}", error.message);
        assert_eq!(package, previous);

        // An unresolved provider reference fails the batch.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_protocol_implementation", "id": "unresolved",
             "protocol": drawable, "structure": account,
             "providers": {"deposit": {"local": "ghost"}}},
        ]))
        .unwrap_err();
        assert_eq!(error.code, "MissingReference");
        assert_eq!(package, previous);

        // A different receiver revision is a wrong receiver.
        let error = apply(&mut package, &mut selection, json!([
            {"op": "put_structure", "id": "vault",
             "declaration": {"name": "bank.Vault",
                             "fields": [{"name": "balance", "type": "I64"}],
                             "parents": [], "field_access": "owner",
                             "copy_policy": "structural"},
             "representation_requirements": {}},
            {"op": "put_protocol_implementation", "id": "other",
             "protocol": drawable, "structure": {"local": "vault"},
             "providers": {"deposit": provider_hash}},
        ]))
        .unwrap_err();
        assert!(
            error.message.contains("does not match the slot signature"),
            "{}",
            error.message
        );
        assert_eq!(package, previous);
    }

    #[test]
    fn removing_a_protocol_revision_is_rejected() {
        let mut package = structures_package();
        let mut selection = Selection::default();
        apply(&mut package, &mut selection, protocol_declaration_operations()).unwrap();
        let account = selection.structures["bank.Account"].clone();
        let accepted = apply(&mut package, &mut selection, protocol_operations(&account)).unwrap();
        let drawable = accepted.identities["drawable"].clone();
        let previous = package.clone();
        let error = apply(&mut package, &mut selection, json!([
            {"op": "remove_object", "table": "protocols", "identity": drawable,
             "expected_hash": drawable},
        ]))
        .unwrap_err();
        assert!(error.message.contains("immutable"), "{}", error.message);
        assert_eq!(package, previous);
    }
}
