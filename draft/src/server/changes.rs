//! Typed workspace changes and their canonical identities.
#[path = "foreign_loan.rs"]
pub(super) mod foreign_loan;
#[path = "fixed_output_diagnostic.rs"]
mod fixed_output_diagnostic;
pub(super) mod checked_callback;
pub(crate) mod required_contract;
mod contract_input;
mod function_case_input;
pub(crate) use function_case_input::literal as case_literal;
pub(super) use function_case_input::{
    check_bound_cases, check_use as check_case_use, sum_case, validate_function_cases, validate_sum_cases,
};
mod darwin_file;
pub(super) mod application_abi;

use crate::{native, native_record, scalar_source, ServerError};
use llmlang_spg::{
    authored_constant_names, authored_structure_names, content_hash,
    named_function_text::dispatch_identifiers,
    parse_authored_function_signature_with_constants, Package,
};
use llmlang_spg::structure_layout::{
    admit_exact_structure_rows, admit_unified_structure_rows, exact_declaration_row, record_enum_geometry,
    ByteOrder, ExactLayout, TargetAbiProfile,
};
use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote, ToTokens};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, ServerError>;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    /// Version label of the selected binding set.
    #[serde(rename = "version")]
    pub binding_version: Option<String>,
    pub entry_point: Option<String>,
    /// Opt in to closure checks on historical candidates. Unified
    /// publications always require closure. Omitting a false flag keeps
    /// historical state and package metadata unchanged.
    #[serde(default, skip_serializing_if = "is_false")]
    pub publication_projection: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Serialize)]
pub(crate) struct ChangeResult {
    pub identities: BTreeMap<String, String>,
    pub affected_functions: Vec<String>,
    /// Validated put_function requests in author order, including repeated
    /// identities. Admission and diagnostics use only the rows still present.
    #[serde(skip)]
    pub proposed_functions: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum Reference {
    Hash(String),
    Local { local: String },
}

/// The two shapes of the `put_import` operation (plan item 101). The
/// historical shape stages a C import provider row of the V17 profiles and
/// keeps its local ID. The unified shape authors one canonical IMPORTS row
/// of a unified candidate: `type` selects the linkage policy from the
/// closed ADR-073 list, and the optional `version` pins the exact selected
/// version — for `native_package` the provider's content-addressed
/// VersionHash, for the four native-library types the stored native-library
/// version (U-IMP-3, U-IMP-4). The shapes never mix: each rejects the
/// other's fields, so a unified candidate cannot stage a V17 provider row
/// and a historical candidate cannot author a flat import row.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum ImportPut {
    Provider {
        id: String,
        provider: llmlang_spg::CImportProvider,
    },
    Unified {
        library: String,
        #[serde(rename = "type")]
        kind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Table {
    Constants,
    Contracts,
    Functions,
    Imports,
    Interfaces,
    StaticVariables,
    Structures,
    StructureLayouts,
    StructureTypes,
}

impl Table {
    fn table(self) -> &'static str {
        match self {
            Self::Constants => "constants",
            Self::Contracts => "contracts",
            Self::Functions => "functions",
            Self::Imports => "imports",
            Self::Interfaces => "interfaces",
            Self::StaticVariables => "static_variables",
            Self::Structures => "structures",
            Self::StructureLayouts => "structure_layouts",
            Self::StructureTypes => "structure_types",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    allowed_features: Option<Vec<String>>,
    kind: RuleKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    predicate: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutField {
    name: String,
    options: Vec<LayoutOption>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum LayoutOption {
    ByteOrder { byte_order: ByteOrder },
    Nested { layout_hash: Reference },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum RuleKind {
    OnlyFeatures,
    SchedulingEffects,
    Requires,
    Ensures,
    ErrorDeclaration,
    ErrorGuard,
    ProcessCase,
    FunctionCase,
    ConversionCheck,
    SyscallBoundary,
    ForeignEffect,
    ForeignAbi,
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
        version: String,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        expected_version: Option<String>,
    },
    UnpinDependency {
        name: String,
        expected_version: String,
    },
    PutContract {
        id: String,
        #[serde(deserialize_with = "contract_input::rules")]
        rules: Vec<Rule>,
        #[serde(default)]
        user_request_texts: Vec<String>,
        previous: Option<String>,
        expected_hash: Option<String>,
    },
    PutStateContract {
        id: String,
        kind: llmlang_spg::state_contract::Kind,
        state_signature: Value,
        rules: Vec<llmlang_spg::state_contract::Rule>,
    },
    PutImport(ImportPut),
    /// Remove one unified IMPORTS row by its exact `(library, type)` key
    /// (plan item 101). The referenced row must exist; nothing is
    /// substituted and no alias is accepted.
    RemoveImport {
        library: String,
        #[serde(rename = "type")]
        kind: String,
    },
    PutFunction {
        id: String,
        signature: String,
        #[serde(default)]
        canonical_body: Value,
        c_import: Option<llmlang_spg::CImport>,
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
        /// A unified prototype can be declared independently of any
        /// implementation, or pinned to a canonical signature already staged.
        signature: Option<String>,
        function_signature_hash: Option<String>,
        previous: Option<String>,
        expected_hash: Option<String>,
    },
    PutExport {
        interface: Reference,
        declaration: llmlang_spg::CExport,
    },
    RemoveExport {
        interface: Reference,
    },
    PutConstant {
        id: String,
        name: String,
        #[serde(rename = "type")]
        kind: String,
        value: Value,
    },
    PutEnum {
        id: String,
        name: String,
        copy_policy: llmlang_spg::structure::CopyPolicy,
        variants: Vec<llmlang_spg::structure::Variant>,
    },
    PutStaticVariable {
        id: String,
        name: String,
        structure: Reference,
        canonical_initializer: String,
        previous: Option<String>,
        expected_hash: Option<String>,
    },
    PutStructure {
        id: String,
        name: String,
        fields: Vec<Value>,
        parents: Vec<Value>,
        copy_policy: llmlang_spg::structure::CopyPolicy,
        cleanup: Option<String>,
        resource: Option<llmlang_spg::structure::Resource>,
        contract_hash: Option<Reference>,
    },
    PutStructureLayout {
        id: String,
        structure: Reference,
        target_abi_profile: TargetAbiProfile,
        #[serde(default)]
        fields: Vec<LayoutField>,
    },
    PutStructureType {
        id: String,
        layout: Reference,
    },
    BindStructureType {
        name: String,
        target_abi_profile: TargetAbiProfile,
        chosen_type: Reference,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        expected_type: Option<String>,
    },
    BindStructure {
        name: String,
        structure: Reference,
        #[serde(default)]
        arch: String,
        #[serde(default)]
        os: String,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        expected_structure: Option<String>,
    },
    UnbindStructure {
        name: String,
        #[serde(default)]
        arch: String,
        #[serde(default)]
        os: String,
        expected_structure: String,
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
type StructureKey = (String, String, String);
type StructureSelections = BTreeMap<StructureKey, String>;
type StructureCatalog = BTreeMap<StructureKey, Vec<Reference>>;
type ConstantCatalog = BTreeMap<String, Vec<Reference>>;
pub(super) type ImportedLiterals<'a> = BTreeMap<&'a str, &'a Value>;

pub(super) struct AuthoringCatalog<'a> {
    structures: StructureCatalog,
    constants: ConstantCatalog,
    imported_literals: ImportedLiterals<'a>,
    providers: Option<(&'a super::Server, &'a super::Program)>,
    exact_layouts: bool,
}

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredForeignBody {
    import: Reference,
    symbol: String,
}

fn authored_foreign_body(body: &Value) -> Result<Option<AuthoredForeignBody>> {
    let Some(foreign) = body.get("foreign") else { return Ok(None) };
    if body.as_object().is_none_or(|fields| fields.len() != 1) {
        return Err(invalid("canonical body must select one implementation"));
    }
    Ok(Some(serde_json::from_value(foreign.clone())?))
}

fn require_hash(value: &str, what: &str) -> Result<()> {
    if value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Ok(());
    }
    Err(invalid(format!("{what} must be a lowercase SHA-256 hash")))
}

/// Author one unified IMPORTS row through a change set (plan item 101).
/// Creation and modification share the operation: an existing
/// `(library, type)` row is replaced in place, which is how the exact
/// selected version changes between declaring a slot and pinning it.
/// Validation is strict and closed: the type spelling comes from the
/// ADR-073 list, the library is a nonempty name without whitespace, a
/// `native_package` library is exactly the package name (U-IMP-1), and the
/// optional version is nonempty — for `native_package` a content-addressed
/// Hash (U-IMP-3), for the native-library types the stored nonempty
/// constraint string (U-IMP-4). The single-row check rejects the remaining
/// row rules before anything is staged; the stored content is the canonical
/// `Import` wire spelling `from_rows` admits, so the row never differs from
/// the read-path projection. Linkage policy selection is the row's own
/// `type`: the profile stores no separate linkage column (U-IMP-5).
fn apply_unified_import(
    package: &mut Package, library: &str, kind: &str, version: Option<&str>,
) -> Result<()> {
    if !package.is_unified_profile() {
        return Err(invalid(
            "unified import operations require a unified-profile candidate",
        ));
    }
    let kind = llmlang_spg::unified_imports::ImportType::parse(kind)
        .map_err(|error| invalid(error.to_string()))?;
    require_text(library, "import library")?;
    if library.chars().any(char::is_whitespace) {
        return Err(invalid("import library must not contain whitespace"));
    }
    if kind == llmlang_spg::unified_imports::ImportType::NativePackage {
        // U-IMP-1: the library is exactly the LLMLang package name, without
        // aliases; native-library names keep their logical spellings.
        super::safe_name(library)?;
    }
    let version = match version {
        None => None,
        Some(version) => {
            require_text(version, "import version")?;
            if kind == llmlang_spg::unified_imports::ImportType::NativePackage {
                require_hash(version, "native package import version")?;
            }
            Some(version.to_owned())
        }
    };
    let row = llmlang_spg::unified_imports::Import { library: library.to_owned(), kind, version };
    llmlang_spg::unified_imports::validate_imports(std::slice::from_ref(&row), false)
        .map_err(crate::validation)?;
    let key = row.key();
    let content = serde_json::to_value(&row)?;
    package
        .tables
        .get_mut("imports")
        .ok_or_else(|| invalid("the candidate carries no imports table"))?
        .insert(key, content);
    Ok(())
}

/// Remove one unified IMPORTS row by its exact `(library, type)` key (plan
/// item 101). A missing row fails; a foreign declaration that references
/// the row fails the change set instead of staging a dangling reference
/// (U-FN-10). Package-call slots keep their graph-level admission: the
/// declared-slot check runs over the candidate's declared imports at
/// verification, so a removed slot fails there with its exact diagnostic.
fn remove_unified_import(package: &mut Package, library: &str, kind: &str) -> Result<()> {
    if !package.is_unified_profile() {
        return Err(invalid(
            "unified import operations require a unified-profile candidate",
        ));
    }
    let kind = llmlang_spg::unified_imports::ImportType::parse(kind)
        .map_err(|error| invalid(error.to_string()))?;
    let key = llmlang_spg::unified_imports::Import {
        library: library.to_owned(),
        kind,
        version: None,
    }
    .key();
    let removed = package
        .tables
        .get_mut("imports")
        .ok_or_else(|| invalid("the candidate carries no imports table"))?
        .remove(&key)
        .is_some();
    if !removed {
        return Err(missing(format!("imports has no row {key}")));
    }
    for (identity, row) in &package.tables["functions"] {
        let Some(declaration) = row["canonical_body"].get("foreign") else { continue };
        if declaration["library"].as_str() == Some(library)
            && declaration["type"].as_str().is_some_and(|spelling| {
                llmlang_spg::unified_imports::ImportType::parse(spelling)
                    .map(|parsed| parsed == kind)
                    .unwrap_or(false)
            })
        {
            return Err(conflict(format!(
                "cannot remove {key}; the foreign declaration of {identity} references it"
            )));
        }
    }
    Ok(())
}

fn hash(domain: &str, value: &Value) -> Result<String> {
    content_hash(domain, value).map_err(|error| invalid(error.to_string()))
}

fn canonical_rule(rule: &Rule, stored: bool) -> Result<Value> {
    if matches!(rule.kind, RuleKind::SchedulingEffects) {
        use llmlang_spg::scheduling::SchedulingClause;
        if rule.allowed_features.is_some() || rule.error_label.is_some() {
            return Err(invalid("scheduling_effects accepts only a predicate"));
        }
        let predicate = rule.predicate.as_ref().ok_or_else(|| invalid("missing scheduling clause"))?;
        let bound = if stored {
            let mask = predicate["scheduling_effects"]["allowed_mask"].as_u64()
                .and_then(|n| u32::try_from(n).ok()).ok_or_else(|| invalid("missing scheduling effect mask"))?;
            let value = SchedulingClause::from_mask(mask).map_err(|e| invalid(e.to_string()))?;
            if value.canonical_rule()["predicate"] != *predicate {
                return Err(invalid("noncanonical scheduling predicate"));
            }
            value
        } else {
            predicate.as_str().ok_or_else(|| invalid("expected scheduling clause string"))?
                .parse::<SchedulingClause>().map_err(|e| invalid(e.to_string()))?
        };
        return Ok(bound.canonical_rule());
    }
    match (&rule.allowed_features, rule.kind) {
        (Some(names), RuleKind::OnlyFeatures) if rule.predicate.is_none() && rule.error_label.is_none() => {
            let mut names = names.clone();
            names.sort();
            llmlang_spg::capabilities::validate(&names).map_err(invalid)?;
            return Ok(json!({"kind":"only_features","allowed_features":names}));
        }
        (Some(_), _) | (_, RuleKind::OnlyFeatures) => return Err(invalid("only_features requires just allowed_features")),
        _ => {}
    }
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
    if let Some(value) = predicate.and_then(Value::as_str).filter(|text| {
        text.trim_start().starts_with("read_writes_prefix(")
    }) {
        if !matches!(rule.kind, RuleKind::Ensures)
            || llmlang_spg::canonical_ast::file_transfer::prefix_operand(value).is_none()
        {
            return Err(invalid("expected read_writes_prefix with one destination in an ensures rule"));
        }
    }
    let supported = predicate.is_some_and(|value| value.is_string() || value.is_boolean());
    match (rule.kind, label, predicate, supported) {
        (RuleKind::FunctionCase, None, Some(case), _) => {
            if !stored {
                let mut content = json!(rule);
                let normalized = crate::record_case::normalize(case).map_err(|e| invalid(e.message))?;
                llmlang_spg::validate_function_case(&normalized).map_err(crate::validation)?;
                content["predicate"] = normalized;
                return Ok(content);
            }
            llmlang_spg::validate_function_case(case).map_err(crate::validation)?;
        }
        (RuleKind::ProcessCase, None, Some(case), _) => {
            super::process_contract::validate_case(case)?
        }
        (RuleKind::SyscallBoundary, None, Some(fact), _) => {
            super::syscall_contracts::validate_rule(fact)?;
        }
        (RuleKind::ForeignEffect, None, Some(effect), _) => {
            serde_json::from_value::<llmlang_spg::CImportEffect>(effect.clone())?;
        }
        (RuleKind::ForeignAbi, None, Some(abi), _) => {
            serde_json::from_value::<llmlang_spg::CImportCallAbi>(abi.clone())?;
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

pub(super) fn contract_identity<'a>(
    manifest: &llmlang_spg::Manifest,
    kind: &str,
    state_signature: &Value,
    rule_hashes: impl Iterator<Item = &'a String>,
) -> Result<String> {
    hash(
        "llmlang-server-contract-v3",
        &json!({
            "kind": kind, "state_signature": state_signature,
            "language_version": manifest.language_version,
            // The v3 hash input keeps its original registry encoding.
            "language_component_registry_digest": format!("sha256:{}", manifest.language_component_registry_digest),
            "rules": rule_hashes.collect::<Vec<_>>(),
        }),
    )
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

pub(super) fn foreign_identity(
    signature: &Value, mut import: llmlang_spg::CImport, provided: &str, legacy: bool,
) -> Result<String> {
    if !legacy {
        // The provided-contract pin already identifies the foreign effect.
        import.effect = None;
        import.call_abi = None;
    }
    hash(
        "llmlang-server-c-import-v1",
        &json!({"signature": signature, "c_import": import, "provided_contract_hash": provided}),
    )
}

pub(super) fn interface_identity(name: &str, public: &str) -> Result<String> {
    hash(
        "llmlang-server-interface-v1",
        &json!({"name": name, "public_contract_hash": public}),
    )
}

pub(super) fn version_identity(version: &str) -> Result<String> {
    hash("llmlang-server-version-v1", &json!({"version": version}))
}

pub(super) fn binding_identity(package: &Package, version_hash: &str) -> Result<String> {
    let rows: Vec<_> = package.tables["bindings"]
        .values()
        .filter(|row| row["version_hash"] == version_hash)
        .collect();
    let exact = exact_layout_edition(package);
    if structure_edition(package) || exact {
        let structures: Vec<_> = package.tables["structure_bindings"].values()
            .filter(|row| row["version_hash"] == version_hash)
            .collect();
        let native_exports: Vec<_> = package.tables["exports"].values()
            .filter(|row| row["version_hash"] == version_hash).collect();
        if exact || !native_exports.is_empty() {
            let domain = if exact { "llmlang-server-bindings-v6" } else { "llmlang-server-bindings-v5" };
            return hash(domain, &json!({
                "bindings": rows, "structure_bindings": structures,
                "exports": native_exports,
            }));
        }
        return hash("llmlang-server-bindings-v4", &json!({"bindings": rows, "structure_bindings": structures}));
    }
    hash("llmlang-server-bindings-v3", &json!({"bindings": rows}))
}

fn structure_edition(package: &Package) -> bool {
    package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
}

fn exact_layout_edition(package: &Package) -> bool {
    package.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
}

fn check_expected<T: PartialEq + std::fmt::Debug + ?Sized>(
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
    package.tables.get(table.table())
        .and_then(|rows| rows.get(key))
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

// The structure catalog carries target scopes, never a host default.
fn exact_structure_target(abi: &Value) -> Result<native::Target<'static>> {
    match (abi["abi"].as_str(), abi["version"].as_u64()) {
        (Some(llmlang_spg::LINUX_X86_64_C_ABI), Some(1)) => Ok(native::LINUX_X86_64),
        (Some(llmlang_spg::MACOS_AARCH64_C_ABI), Some(1)) => Ok(native::MACOS_AARCH64),
        _ => Err(invalid("unsupported exact structure binding target")),
    }
}

pub(super) fn structure_selections(package: &Package) -> Result<StructureSelections> {
    let mut selections = StructureSelections::new();
    if package.is_unified_profile() {
        // Unified publication stores the exact type. Declaration-level
        // compare-and-swap and named discovery need its logical revision.
        for binding in package.tables["structure_bindings"].values() {
            let abi = &binding["target_abi_profile"];
            let (arch, os) = exact_structure_target(abi)?;
            let selected = row(package, Table::StructureTypes, string(binding, "type_hash")?)?;
            let layout = row(package, Table::StructureLayouts, string(selected, "layout_hash")?)?;
            let name = string(binding, "structure_name")?;
            let key = (name.into(), arch.into(), os.into());
            if layout["target_abi_profile"] != *abi
                || selections.insert(key, string(layout, "struct_impl_hash")?.into()).is_some()
            {
                return Err(conflict(format!("invalid exact structure selection {name}")));
            }
        }
        return Ok(selections);
    }
    if structure_edition(package) {
        for binding in package.tables["structure_bindings"].values() {
            let name = string(binding, "name")?;
            let (arch, os) = llmlang_spg::structure::binding_scope(binding).map_err(crate::validation)?;
            let key = (name.into(), arch.into(), os.into());
            if selections.insert(key, string(binding, "struct_impl_hash")?.into()).is_some() {
                return Err(conflict(format!("duplicate structure selection {name}")));
            }
        }
    } else if exact_layout_edition(package) {
        for binding in package.tables["structure_bindings"].values() {
            let name = string(binding, "structure_name")?.to_owned();
            let key = (name.clone(), "x86_64".into(), "linux".into());
            if selections.insert(key, string(binding, "type_hash")?.into()).is_some() {
                return Err(conflict(format!("duplicate exact structure selection {name}")));
            }
        }
    }
    Ok(selections)
}

fn authoring_catalog<'a>(
    package: &Package, operations: &[Operation], dependencies: &[&llmlang_spg::Tables],
    imported_literals: ImportedLiterals<'a>, literal_owner: Option<&str>,
) -> Result<AuthoringCatalog<'a>> {
    let mut local: BTreeMap<_, _> = structure_selections(package)?.into_iter()
        .map(|(name, hash)| (name, Reference::Hash(hash)))
        .collect();
    for operation in operations {
        match operation {
            Operation::BindStructure { name, structure, arch, os, .. } => {
                local.insert((name.clone(), arch.clone(), os.clone()), structure.clone());
            }
            Operation::UnbindStructure { name, arch, os, .. } => {
                local.remove(&(name.clone(), arch.clone(), os.clone()));
            }
            Operation::BindStructureType { name, chosen_type, .. } if exact_layout_edition(package) => {
                local.insert((name.clone(), "x86_64".into(), "linux".into()), chosen_type.clone());
            }
            _ => {}
        }
    }
    let mut catalog = StructureCatalog::new();
    for tables in dependencies {
        for binding in tables["structure_bindings"].values() {
            let (name, hash, (arch, os)) = if exact_layout_edition(package) {
                (string(binding, "structure_name")?, string(binding, "type_hash")?, ("x86_64", "linux"))
            } else if binding.get("target_abi_profile").is_some() {
                let selected = string(binding, "type_hash")?;
                let selected = tables["structure_types"].get(selected)
                    .ok_or_else(|| missing("missing imported exact structure type"))?;
                let layout = tables["structure_layouts"].get(string(selected, "layout_hash")?)
                    .ok_or_else(|| missing("missing imported exact structure layout"))?;
                let declaration = string(layout, "struct_impl_hash")?;
                if layout["target_abi_profile"] != binding["target_abi_profile"] {
                    return Err(invalid("imported exact structure target differs from layout"));
                }
                (string(binding, "structure_name")?, declaration, exact_structure_target(&binding["target_abi_profile"])?)
            } else {
                (string(binding, "name")?, string(binding, "struct_impl_hash")?,
                 llmlang_spg::structure::binding_scope(binding).map_err(crate::validation)?)
            };
            let bindings = catalog.entry((name.into(), arch.into(), os.into())).or_default();
            let reference = Reference::Hash(hash.into());
            if !bindings.contains(&reference) {
                bindings.push(reference);
            }
        }
    }
    catalog.extend(local.into_iter().map(|(name, reference)| (name, vec![reference])));
    let mut constants = ConstantCatalog::new();
    for tables in std::iter::once(&package.tables).chain(dependencies.iter().copied()) {
        if let Some(rows) = tables.get("constants") {
            for (hash, row) in rows {
                // A previous exact use may have retained a different revision
                // of this name. Only the candidate's selected import may
                // introduce the name again, even when replacing the last use.
                if literal_owner.is_some_and(|owner| external_literal(owner, row)) {
                    continue;
                }
                let name = string(row, "name")?;
                let references = constants.entry(name.into()).or_default();
                let reference = Reference::Hash(hash.clone());
                if !references.contains(&reference) {
                    references.push(reference);
                }
            }
        }
    }
    for (&pin, row) in &imported_literals {
        let references = constants.entry(string(row, "name")?.into()).or_default();
        let reference = Reference::Hash(pin.into());
        if !references.contains(&reference) {
            references.push(reference);
        }
    }
    let mut introduced = BTreeSet::new();
    for operation in operations {
        if let Operation::PutConstant { id, name, .. } | Operation::PutEnum { id, name, .. } = operation {
            if !introduced.insert(name) {
                return Err(conflict(format!("duplicate constant declaration {name}")));
            }
            constants.insert(name.clone(), vec![Reference::Local { local: id.clone() }]);
        }
    }
    Ok(AuthoringCatalog {
        structures: catalog, constants, imported_literals, providers: None, exact_layouts: exact_layout_edition(package),
    })
}

impl AuthoringCatalog<'_> {
    pub(super) fn for_discovery(package: &Package, dependencies: &[&llmlang_spg::Tables]) -> Result<Self> {
        authoring_catalog(package, &[], dependencies, BTreeMap::new(), None)
    }

    pub(super) fn discovery_type(
        &self, package: &Package, name: &str, scope: native::Target<'_>,
    ) -> Result<Value> {
        let structure = match selected_structure(&self.structures, name, scope) {
            Ok(reference) => Some(reference),
            Err(error) if error.code == "MissingReference" => None,
            Err(error) => return Err(error),
        };
        let constant = selected_constant(&self.constants, name)?.filter(|reference| {
            matches!(reference, Reference::Hash(pin)
                if package.tables["constants"][pin]["canonical_declaration"]["kind"] == "enum")
        });
        match (structure, constant) {
            (Some(_), Some(_)) => Err(conflict(format!("ambiguous named type {name}"))),
            (Some(Reference::Hash(pin)), None) if self.exact_layouts => Ok(json!({"type_hash": pin})),
            (Some(Reference::Hash(pin)), None) => Ok(json!({"struct_impl_hash": pin})),
            (None, Some(Reference::Hash(pin))) => Ok(json!({"constant_hash": pin})),
            _ => Err(missing(format!("no selected type {name} for target scope {scope:?}"))),
        }
    }
}

fn selected_constant<'a>(catalog: &'a ConstantCatalog, name: &str) -> Result<Option<&'a Reference>> {
    match catalog.get(name).map(Vec::as_slice) {
        Some([reference]) => Ok(Some(reference)),
        Some(_) => Err(conflict(format!("ambiguous constant name {name}"))),
        None => Ok(None),
    }
}

fn required_constant<'a>(catalog: &'a ConstantCatalog, name: &str) -> Result<&'a Reference> {
    selected_constant(catalog, name)?.ok_or_else(|| missing(format!("no constant named {name}")))
}

pub(super) fn external_literal_owner<'a>(owner: &str, row: &'a Value) -> Option<&'a str> {
    let (slot, _) = row["name"].as_str()?.rsplit_once('.')?;
    (slot != owner && row["canonical_declaration"]["kind"] == "literal").then_some(slot)
}

pub(super) fn external_literal(owner: &str, row: &Value) -> bool {
    external_literal_owner(owner, row).is_some()
}

fn used_literals(functions: &llmlang_spg::Rows) -> Result<BTreeSet<String>> {
    let mut used = BTreeSet::new();
    for row in functions.values() {
        let types = llmlang_spg::constant::scalar_constant_types(&row["canonical_body"])
            .map_err(crate::validation)?;
        used.extend(types.into_keys());
    }
    Ok(used)
}

/// Reconstruct a saved caller even if the live provider has moved. Its
/// exact literal uses and pinned package slots must still be present locally.
/// Live admission also compares each declaration with the selected provider.
pub(super) fn check_retained_literals(owner: &str, tables: &llmlang_spg::Tables) -> Result<()> {
    use llmlang_spg::unified_imports;
    let mut retained = tables["constants"].iter()
        .filter_map(|(pin, row)| external_literal_owner(owner, row).map(|slot| (pin, slot))).peekable();
    if retained.peek().is_none() {
        return Ok(());
    }
    let imports = unified_imports::from_rows(&tables["imports"], false).map_err(crate::validation)?;
    let used = used_literals(&tables["functions"])?;
    for (pin, slot) in retained {
        unified_imports::selected_package_version(&imports, slot).map_err(crate::validation)?;
        if !used.contains(pin) {
            return Err(crate::validation("retained literal requires an exact use"));
        }
    }
    Ok(())
}

// Free Constant_<hash> expressions denote declaration rows in scalar bodies.
// Nominal forms resolve their own exact operands, including flag and enum pins.
fn scalar_literal_scope(signature: &llmlang_spg::FunctionSignature) -> bool {
    signature.typed["result"] == "ExitStatus" || signature.unified_scalar_contract_types().is_ok()
}

fn has_authored_constant(source: &str) -> Result<bool> {
    fn scan(tokens: TokenStream) -> bool {
        let tokens: Vec<_> = tokens.into_iter().collect();
        tokens.iter().any(|token| matches!(token, TokenTree::Group(group) if scan(group.stream())))
            || tokens.windows(3).any(|window| matches!(window,
                [TokenTree::Ident(name), TokenTree::Punct(a), TokenTree::Punct(b)]
                    if name == "constant" && a.as_char() == ':' && b.as_char() == ':'))
    }
    Ok(source.contains("constant") && scan(source.parse().map_err(crate::validation)?))
}

fn visit_authored_constants<'a>(
    source: &str,
    catalog: &'a ConstantCatalog,
    signature: Option<&llmlang_spg::FunctionSignature>,
    bind: &mut dyn FnMut(&'a Reference) -> Result<Option<String>>,
) -> Result<(Option<String>, BTreeSet<String>)> {
    use llmlang_spg::constant::source_constant_pin;
    use syn::visit_mut::{self, VisitMut};

    struct Constants<'a, 'b> {
        catalog: &'a ConstantCatalog,
        bind: &'b mut dyn FnMut(&'a Reference) -> Result<Option<String>>,
        error: Option<ServerError>,
        changed: bool,
        locals: Vec<String>,
        pins: BTreeSet<String>,
    }

    impl Constants<'_, '_> {
        fn bind_local(&mut self, pattern: &mut syn::Pat) {
            // A binding may be nested inside a typed pattern or enum payload.
            struct Bindings<'a>(&'a mut Vec<String>);
            impl VisitMut for Bindings<'_> {
                fn visit_pat_ident_mut(&mut self, binding: &mut syn::PatIdent) {
                    if let Some(pin) = source_constant_pin(&binding.ident.to_string()) {
                        self.0.push(pin.into());
                    }
                    visit_mut::visit_pat_ident_mut(self, binding);
                }
            }
            Bindings(&mut self.locals).visit_pat_mut(pattern);
        }

        fn resolve(&mut self, path: &mut syn::Path) -> Result<()> {
            let names: Vec<_> = path.segments.iter().skip(1)
                .map(|part| part.ident.to_string()).collect();
            let name = names.join(".");
            let exact = selected_constant(self.catalog, &name)?;
            let aggregate = if names.len() >= 3 {
                selected_constant(self.catalog, &names[..names.len() - 1].join("."))?
            } else {
                None
            };
            let (reference, variant) = match (exact, aggregate) {
                (Some(_), Some(_)) => return Err(conflict(format!("ambiguous constant path {name}"))),
                (Some(reference), None) => (reference, None),
                (None, Some(reference)) => (reference, Some(path.segments.last().unwrap().ident.clone())),
                (None, None) => return Err(missing(format!("no constant named {name}"))),
            };
            if let Some(hash) = (self.bind)(reference)? {
                if variant.is_none() {
                    if self.locals.contains(&hash) {
                        return Err(conflict(format!("constant {name} would be captured by local Constant_{hash}")));
                    }
                    self.pins.insert(hash.clone());
                }
                let symbol = format_ident!("Constant_{hash}");
                *path = match variant {
                    Some(variant) => syn::parse_quote!(#symbol::#variant),
                    None => syn::parse_quote!(#symbol),
                };
                self.changed = true;
            }
            Ok(())
        }
    }

    impl VisitMut for Constants<'_, '_> {
        // The initializer and the loop range see the outer scope. Only a
        // free exact identifier can denote a declaration in CONSTANTS.
        fn visit_block_mut(&mut self, block: &mut syn::Block) {
            let outside = self.locals.len();
            for statement in &mut block.stmts {
                self.visit_stmt_mut(statement);
                if let syn::Stmt::Local(local) = statement {
                    self.bind_local(&mut local.pat);
                }
            }
            self.locals.truncate(outside);
        }

        fn visit_expr_for_loop_mut(&mut self, expr: &mut syn::ExprForLoop) {
            self.visit_expr_mut(&mut expr.expr);
            let outside = self.locals.len();
            self.bind_local(&mut expr.pat);
            self.visit_block_mut(&mut expr.body);
            self.locals.truncate(outside);
        }

        fn visit_expr_let_mut(&mut self, expr: &mut syn::ExprLet) {
            visit_mut::visit_expr_let_mut(self, expr);
            self.bind_local(&mut expr.pat);
        }

        fn visit_expr_if_mut(&mut self, expr: &mut syn::ExprIf) {
            let outside = self.locals.len();
            self.visit_expr_mut(&mut expr.cond);
            self.visit_block_mut(&mut expr.then_branch);
            self.locals.truncate(outside);
            if let Some((_, otherwise)) = &mut expr.else_branch {
                self.visit_expr_mut(otherwise);
            }
        }

        fn visit_expr_while_mut(&mut self, expr: &mut syn::ExprWhile) {
            let outside = self.locals.len();
            visit_mut::visit_expr_while_mut(self, expr);
            self.locals.truncate(outside);
        }

        fn visit_arm_mut(&mut self, arm: &mut syn::Arm) {
            let outside = self.locals.len();
            self.bind_local(&mut arm.pat);
            visit_mut::visit_arm_mut(self, arm);
            self.locals.truncate(outside);
        }

        fn visit_expr_closure_mut(&mut self, expr: &mut syn::ExprClosure) {
            let outside = self.locals.len();
            for input in &mut expr.inputs {
                self.bind_local(input);
            }
            visit_mut::visit_expr_closure_mut(self, expr);
            self.locals.truncate(outside);
        }

        fn visit_expr_path_mut(&mut self, expr: &mut syn::ExprPath) {
            if let Some(ident) = expr.path.get_ident().filter(|_| expr.qself.is_none()) {
                if let Some(pin) = source_constant_pin(&ident.to_string()) {
                    if !self.locals.iter().any(|local| local == pin) {
                        self.pins.insert(pin.into());
                    }
                }
            }
            visit_mut::visit_expr_path_mut(self, expr);
        }

        fn visit_path_mut(&mut self, path: &mut syn::Path) {
            if path.leading_colon.is_none()
                && path.segments.first().is_some_and(|part| part.ident == "constant")
                && path.segments.len() >= 3
                && path.segments.iter().all(|part| part.arguments.is_none())
            {
                if let Err(error) = self.resolve(path) {
                    self.error.get_or_insert(error);
                }
            } else {
                visit_mut::visit_path_mut(self, path);
            }
        }
    }

    if !has_authored_constant(source)? && !(signature.is_some() && source.contains("Constant_")) {
        return Ok((None, BTreeSet::new()));
    }
    let mut body: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
    let locals = signature.into_iter().flat_map(|s| s.typed["parameters"].as_array()).flatten()
        .filter_map(|p| source_constant_pin(p["name"].as_str()?).map(str::to_owned)).collect();
    let mut visit = Constants { catalog, bind, error: None, changed: false, locals, pins: BTreeSet::new() };
    visit.visit_block_mut(&mut body);
    if let Some(error) = visit.error {
        return Err(error);
    }
    Ok((visit.changed.then(|| quote!(#body).to_string()), visit.pins))
}

fn selected_structure<'a>(
    catalog: &'a StructureCatalog, name: &str, scope: (&str, &str),
) -> Result<&'a Reference> {
    match llmlang_spg::structure::select_target(scope, |arch, os| {
        Ok(catalog.get(&(name.into(), arch.into(), os.into())).map(Vec::as_slice))
    }).map_err(crate::validation)? {
        Some([reference]) => Ok(reference),
        Some(_) => Err(conflict(format!("ambiguous structure selection {name}"))),
        None => Err(missing(format!("no selected structure {name} for target scope {scope:?}"))),
    }
}

fn write_selection(
    owner: &str,
    package: &mut Package, selection: &Selection, exports: &Exports, structures: &StructureSelections,
) -> Result<()> {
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
    if structure_edition(package) && !package.is_unified_profile() {
        package.tables.get_mut("structure_bindings").unwrap().clear();
    }
    if package.is_unified_profile() {
        // The unified profile publishes the content-addressed selection
        // (W-4 to W-7): the VersionHash over the candidate's own
        // publication closure, the self-verifying VERSIONS row and the
        // stamped BINDINGS rows. Plan item 068: the stamp computes the
        // VersionHash from the selection itself, so no binding-version
        // label is required before selecting exports or an entry point —
        // set_version stays an optional alias operation that records the
        // label for the historical resolver and human-readable listings,
        // and the label never enters the projection (U-VER-1, plan item
        // 063). The historical branch below keeps the manual label
        // requirement.
        let bindings = exports.iter().map(|((_, arch, os), (interface, implementation))| {
            (interface.clone(), arch.clone(), os.clone(), implementation.clone())
        });
        return stamp_unified_selection(owner, package, selection.entry_point.as_deref(), bindings);
    }
    if let Some(version) = &selection.binding_version {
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
        for ((name, arch, os), structure) in structures {
            let mut key = format!("{version_hash}:{name}");
            let mut row = json!({"version_hash": version_hash, "name": name, "struct_impl_hash": structure});
            if !arch.is_empty() || !os.is_empty() {
                key.push_str(&format!(":{arch}:{os}"));
                row["arch"] = json!(arch);
                row["os"] = json!(os);
            }
            insert_row(
                package, "structure_bindings", &key, row,
            )?;
        }
        let native_exports = package.tables.get_mut("exports").unwrap();
        for (_, mut row) in std::mem::take(native_exports) {
            let interface = string(&row, "interface_hash")?;
            let key = format!("{version_hash}:{interface}");
            row["version_hash"] = json!(version_hash);
            if native_exports.insert(key, row).is_some() {
                return Err(invalid("duplicate native export for one interface"));
            }
        }
        let binding_hash = binding_identity(package, &version_hash)?;
        insert_row(
            package,
            "versions",
            &version_hash,
            json!({"version_hash": version_hash, "version": version, "binding_hash": binding_hash}),
        )?;
    } else if !exports.is_empty() || !structures.is_empty() || selection.entry_point.is_some()
        || !package.tables["exports"].is_empty() {
        return Err(invalid(
            "set a binding version before selecting exports or an entry point",
        ));
    }
    Ok(())
}

/// Compute the unified-profile publication stamp (the write path W-4 to
/// W-7 of the profile specification): the content-addressed VersionHash over
/// the candidate's own publication closure, the self-verifying unified
/// VERSIONS row, and the stamped BINDINGS, STRUCTURE_BINDINGS and EXPORTS
/// rows. The selection is the candidate's authoring state: its declared
/// function bindings, its staged C export declarations, its staged exact
/// structure bindings and the entry point. The projection view drops the
/// selection tables, whose rows the stamp itself rewrites; every semantic
/// row stays exactly as authored, so re-stamping an unchanged candidate is
/// idempotent and re-stamping after any semantic edit recomputes the hash.
/// Data publications retain all declared constants (plan item 057).
/// A repeated provider literal follows its selected expression.
/// Publications with selected callable roots follow their constant edges.
///
/// The VersionHash is computed from the unversioned projection before any
/// foreign key is written (plan items 061/021): the hashed manifest carries
/// no version fields at all, and only afterwards does the stamp add the
/// computed hash to the BINDINGS, STRUCTURE_BINDINGS and EXPORTS rows and
/// the self-verifying VERSIONS row — there is no self-reference and no
/// iterative hashing.
pub(crate) fn stamp_unified_selection(
    owner: &str,
    package: &mut Package,
    entry_point: Option<&str>,
    bindings: impl IntoIterator<Item = (String, String, String, String)>,
) -> Result<()> {
    stamp_unified_selection_in(owner, package, entry_point, bindings, None)
}

/// Reuse the ordinary selection, pre-stamp graph and tuple stamping rules.
/// The candidate remains private until the post-stamp graph has resolved
/// every selected member under the same borrow scope.
#[cfg(any())]
pub(super) fn stamp_dispatch_candidate(
    owner: &str, package: &mut Package, selection: &Selection,
    scope: &llmlang_spg::hosted_vector::SelectedDispatch,
) -> Result<()> {
    let mut bindings: Vec<_> = exports(package)?.into_iter().map(|((_, arch, os), (api, pin))|
        (api, arch, os, pin)).collect();
    let f = scope.function();
    let api = string(&scope.selection()["candidate"], "interface")?;
    bindings.push((api.into(), f.arch.clone(), f.os.clone(), f.impl_hash.clone()));
    let mut next = package.clone();
    stamp_unified_selection_in(owner, &mut next, selection.entry_point.as_deref(), bindings, Some(scope))?;
    llmlang_spg::Graph::from_selected_dispatch(&next, owner, scope).map_err(crate::validation)?;
    *package = next;
    Ok(())
}

fn stamp_unified_selection_in(
    owner: &str,
    package: &mut Package,
    entry_point: Option<&str>,
    bindings: impl IntoIterator<Item = (String, String, String, String)>,
    scope: Option<&llmlang_spg::hosted_vector::SelectedDispatch>,
) -> Result<()> {
    use llmlang_spg::graph_membership::{
        ExportRoot, FunctionBindingRoot, PublicationSelection,
        StructureBindingRoot,
    };
    let mut selection = PublicationSelection::default();
    selection.entry_point = entry_point.map(str::to_owned);
    for (interface_hash, arch, os, impl_hash) in bindings {
        selection.bindings.push(FunctionBindingRoot { interface_hash, arch, os, impl_hash });
    }
    for row in package.tables["exports"].values() {
        selection.exports.push(ExportRoot {
            interface_hash: string(row, "interface_hash")?.to_owned(),
            declaration: row["declaration"].clone(),
        });
    }
    // The staged exact structure bindings are selection roots (plan items
    // 057/061): the stamp reads the staged tuples, computes the VersionHash
    // over the closure and stamps every selected tuple with it. The staged
    // rows carry no version field of their own; the enclosing version is
    // added below, after the hash exists.
    for row in package.tables["structure_bindings"].values() {
        let profile: llmlang_spg::structure_layout::TargetAbiProfile =
            serde_json::from_value(row["target_abi_profile"].clone())?;
        selection.structure_bindings.push(StructureBindingRoot {
            structure_name: string(row, "structure_name")?.to_owned(),
            target_abi_profile: profile,
            type_hash: string(row, "type_hash")?.to_owned(),
        });
    }
    super::publication::select_data_roots(
        &mut selection, &package.manifest, &package.tables, package.is_unified_profile().then_some(owner),
    );
    let mut view = package.clone();
    view.tables.get_mut("versions").expect("version table").clear();
    view.tables.get_mut("bindings").expect("binding table").clear();
    let staged_exports = std::mem::take(view.tables.get_mut("exports").expect("export table"));
    let staged_structures = std::mem::take(
        view.tables.get_mut("structure_bindings").expect("structure binding table"),
    );
    // Public proof history references a binding. The temporary manifest
    // graph has no bindings until the version is stamped. Keep the original
    // evidence in the package for validation against the stamped graph.
    let public_cases: BTreeSet<_> = view.tables["verification_obligations"].iter()
        .filter(|(_, row)| row["kind"] == "function_case" && row["public_contract_hash"].is_string())
        .map(|(hash, _)| hash.clone()).collect();
    view.tables.get_mut("verification_obligations").unwrap()
        .retain(|hash, _| !public_cases.contains(hash));
    view.tables.get_mut("verification_runs").unwrap()
        .retain(|_, row| row["obligation_hash"].as_str().is_none_or(|id| !public_cases.contains(id)));
    super::publication::prune_external_verification(&mut view);
    let graph = llmlang_spg::Graph::from_staged_selection(
        &view, owner, &selection.structure_bindings, scope,
    ).map_err(crate::validation)?;
    // Replay can require both a selected cleanup function and the ABI
    // of a bound record. Give the private view a consistent first stamp.
    // Only the completed selection, including private types, is published.
    let manifest = super::publication::complete_manifest(
        &graph, selection, owner, &package.tables, |initial| {
            view.tables.insert("exports".into(), staged_exports);
            view.tables.insert("structure_bindings".into(), staged_structures);
            install_unified_selection(&mut view, initial)?;
            Ok(view)
        },
    )?;
    install_unified_selection(package, &manifest)
}

fn install_unified_selection(
    package: &mut Package,
    manifest: &llmlang_spg::selected_manifest::SelectedManifest,
) -> Result<()> {
    let (version_hash, projection) = manifest.versioned_projection().map_err(crate::validation)?;
    package.tables.get_mut("versions").expect("version table").clear();
    package.tables.get_mut("bindings").expect("binding table").clear();
    insert_row(
        package,
        "versions",
        &version_hash,
        json!({"version_hash": version_hash, "selected_manifest": projection}),
    )?;
    let exports = package.tables.get_mut("exports").expect("export table");
    for (_, row) in std::mem::take(exports) {
        let interface = string(&row, "interface_hash")?.to_owned();
        let mut stamped = row;
        stamped["version_hash"] = json!(version_hash);
        if exports.insert(format!("{version_hash}:{interface}"), stamped).is_some() {
            return Err(invalid("duplicate native export for one interface"));
        }
    }
    let structure_bindings = package
        .tables
        .get_mut("structure_bindings")
        .expect("structure binding table");
    for (_, row) in std::mem::take(structure_bindings) {
        let name = string(&row, "structure_name")?.to_owned();
        let profile: llmlang_spg::structure_layout::TargetAbiProfile =
            serde_json::from_value(row["target_abi_profile"].clone())?;
        let key = profile.binding_key(&version_hash, &name).map_err(crate::validation)?;
        let mut stamped = row;
        stamped["version_hash"] = json!(version_hash);
        if structure_bindings.insert(key, stamped).is_some() {
            return Err(invalid("duplicate structure binding for one target ABI profile"));
        }
    }
    for binding in &manifest.bindings {
        let key = format!("{version_hash}:{}:{}:{}", binding.interface_hash, binding.arch, binding.os);
        let mut row = serde_json::to_value(binding)?;
        row["version_hash"] = json!(version_hash);
        insert_row(package, "bindings", &key, row)?;
    }
    Ok(())
}

/// Use the normal operation decoder. A selected source proposal is a
/// single creation with the existing contract already present in the base.
#[cfg(any())]
pub(super) fn source_creation(value: &Value) -> Result<(String, String, String, String, String)> {
    let Operation::PutFunction {
        id, signature, canonical_body: Value::String(body), arch, os,
        provided_contract: Reference::Hash(contract), c_import: None, previous: None, expected_hash: None,
    }
        = serde_json::from_value(value.clone())? else {
        return Err(invalid("expected one new named source function with exact contract"));
    };
    require_text(&id, "local ID")?;
    Ok((signature, body, arch, os, contract))
}

/// Recover a proposed function body for diagnostic replay. The caller
/// supplies its evidence identity and still checks all source semantics.
pub(super) fn proposed_body(
    request: &Value,
    mut matches: impl FnMut(&str) -> Result<bool>,
) -> Result<String> {
    let operations: Vec<Operation> = serde_json::from_value(request.clone())?;
    for operation in operations {
        if let Operation::PutFunction { canonical_body: Value::String(body), .. } = operation {
            if matches(&body)? {
                return Ok(body);
            }
        }
    }
    Err(invalid("missing source for diagnostic replay"))
}

/// Check a closed entry declaration against a requested interface and target.
/// Local IDs are batch-scoped references, never persistent interface names.
/// No operations are applied and no function body is accepted by this check.
pub(super) fn local_entry_source(
    request: &Value,
    interface: &str,
    prototype: &str,
    contract: &str,
    target: (&str, &str),
) -> Result<String> {
    let bad = || invalid("expected one local entry declaration, binding and selection");
    if !request.is_array() { return Err(bad()); }
    let operations: [Operation; 4] = serde_json::from_value(request.clone()).map_err(|_| bad())?;
    let [
        Operation::PutFunction {
            id, signature, canonical_body: Value::String(body),
            provided_contract: Reference::Hash(provided), arch, os,
            previous: None, expected_hash: None, c_import: None,
        },
        Operation::PutInterface {
            id: api, name, signature: Some(declared), public_contract: Reference::Hash(public),
            function_signature_hash: None, previous: None, expected_hash: None,
        },
        Operation::Bind {
            interface: Reference::Local { local: bound },
            implementation: Reference::Local { local: implementation },
            arch: selected_arch, os: selected_os, expected_implementation: None,
        },
        Operation::SetEntryPoint {
            implementation: Some(Reference::Local { local: selected }),
            expected_implementation: None,
        },
    ] = operations else { return Err(bad()) };
    require_text(&id, "local ID")?;
    require_text(&api, "local ID")?;
    // Optional update fields, including explicit null, are outside this
    // creation-only request. Serde rejects unknown fields on each operation.
    if ["previous", "expected_hash", "c_import", "function_signature_hash"].iter()
        .any(|key| request[0].get(*key).is_some() || request[1].get(*key).is_some())
        || id == api || bound != api || implementation != id || selected != id
        || name != interface || signature != prototype || declared != prototype
        || provided != contract || public != contract || (arch.as_str(), os.as_str()) != target
        || selected_arch != arch || selected_os != os
    {
        return Err(bad());
    }
    Ok(body)
}

fn local_id(operation: &Operation) -> Option<(&str, Table)> {
    match operation {
        Operation::PutContract { id, .. } | Operation::PutStateContract { id, .. } => Some((id, Table::Contracts)),
        Operation::PutFunction { id, .. } => Some((id, Table::Functions)),
        // Only the historical provider shape is a creation with a local ID;
        // the unified IMPORTS rows are keyed by their own `(library, type)`
        // columns and mutate directly (plan item 101).
        Operation::PutImport(ImportPut::Provider { id, .. }) => Some((id, Table::Imports)),
        Operation::PutInterface { id, .. } => Some((id, Table::Interfaces)),
        Operation::PutStaticVariable { id, .. } => Some((id, Table::StaticVariables)),
        Operation::PutStructure { id, .. } => Some((id, Table::Structures)),
        Operation::PutStructureLayout { id, .. } => Some((id, Table::StructureLayouts)),
        Operation::PutStructureType { id, .. } => Some((id, Table::StructureTypes)),
        Operation::PutConstant { id, .. } | Operation::PutEnum { id, .. } => Some((id, Table::Constants)),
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

fn local_references<'a>(operation: &'a Operation, catalog: &'a AuthoringCatalog<'_>) -> Result<Vec<(&'a str, Table)>> {
    fn push<'a>(reference: &'a Reference, table: Table, refs: &mut Vec<(&'a str, Table)>) {
        if let Reference::Local { local } = reference {
            refs.push((local, table));
        }
    }
    fn pins<'a>(node: &'a Value, refs: &mut Vec<(&'a str, Table)>) -> Result<()> {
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
                        "struct_impl_hash" => Table::Structures,
                        "constant_hash" => Table::Constants,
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
                            refs.push((id, table));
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
    let signature_scope = match operation {
        Operation::PutFunction { signature, arch, os, .. } =>
            Some((signature.as_str(), (arch.as_str(), os.as_str()))),
        Operation::PutInterface { signature: Some(signature), .. } =>
            Some((signature.as_str(), ("", ""))),
        _ => None,
    };
    let table = if catalog.exact_layouts { Table::StructureTypes } else { Table::Structures };
    if let Some((signature, scope)) = signature_scope {
        for name in authored_structure_names(signature).map_err(crate::validation)? {
            push(selected_structure(&catalog.structures, &name, scope)?, table, &mut refs);
        }
        for name in authored_constant_names(signature).map_err(crate::validation)? {
            push(required_constant(&catalog.constants, &name)?, Table::Constants, &mut refs);
        }
    }
    match operation {
        Operation::PutFunction { canonical_body, provided_contract, arch, os, .. } => {
            push(provided_contract, Table::Contracts, &mut refs);
            if let Some(local) = canonical_body["foreign"]["import"]["local"].as_str() {
                refs.push((local, Table::Imports));
            }
            if let Some(source) = canonical_body.as_str() {
                for name in native_record::authored_names(source)? {
                    push(selected_structure(&catalog.structures, &name, (arch, os))?, table, &mut refs);
                }
                visit_authored_constants(source, &catalog.constants, None, &mut |reference| {
                    push(reference, Table::Constants, &mut refs);
                    Ok(None)
                })?;
            }
            pins(canonical_body, &mut refs)?;
        }
        Operation::PutInterface {
            public_contract, ..
        } => push(public_contract, Table::Contracts, &mut refs),
        Operation::PutStateContract { state_signature, .. } => pins(state_signature, &mut refs)?,
        Operation::PutStructure { fields, parents, contract_hash, .. } => {
            if let Some(contract) = contract_hash {
                push(contract, Table::Contracts, &mut refs);
            }
            for entry in fields.iter().chain(parents) {
                pins(entry, &mut refs)?;
            }
        }
        Operation::PutStaticVariable { structure, .. } => push(structure, Table::Structures, &mut refs),
        Operation::PutStructureLayout { structure, fields, .. } => {
            push(structure, Table::Structures, &mut refs);
            for field in fields {
                for option in &field.options {
                    if let LayoutOption::Nested { layout_hash } = option {
                        push(layout_hash, Table::StructureLayouts, &mut refs);
                    }
                }
            }
        }
        Operation::PutStructureType { layout, .. } => push(layout, Table::StructureLayouts, &mut refs),
        _ => {}
    }
    Ok(refs)
}

struct Locals {
    // Caller ID -> (qualified interface, bound implementation ID). These
    // are scheduling edges only. Selection must reproduce them after staging.
    calls: BTreeMap<String, (String, String)>,
    identities: BTreeMap<String, String>,
    kinds: BTreeMap<String, Table>,
}

fn exact_row<'a>(
    package: &'a Package, dependencies: &[&'a llmlang_spg::Tables], table: Table, key: &str,
) -> Result<&'a Value> {
    std::iter::once(&package.tables).chain(dependencies.iter().copied())
        .find_map(|tables| tables[table.table()].get(key))
        .ok_or_else(|| missing(format!("{} has no object {key}", table.table())))
}

pub(super) fn exact_layouts(package: &Package, dependencies: &[&llmlang_spg::Tables]) -> Result<BTreeMap<String, ExactLayout>> {
    let mut linked = Package::empty(package.manifest.clone());
    for table in ["structures", "structure_layouts", "structure_types", "contracts", "constants"] {
        let rows = linked.tables.get_mut(table).unwrap();
        for source in std::iter::once(&package.tables).chain(dependencies.iter().copied()) {
            for (key, row) in &source[table] {
                if let Some(existing) = rows.get(key) {
                    if existing != row && !(table == "contracts"
                        && existing["contract_kind"] == row["contract_kind"]
                        && existing["state_signature"] == row["state_signature"])
                    {
                        return Err(conflict(format!("conflicting dependency row {table}/{key}")));
                    }
                    continue;
                }
                rows.insert(key.clone(), row.clone());
            }
        }
    }
    let admit = if package.is_unified_profile() {
        admit_unified_structure_rows
    } else {
        admit_exact_structure_rows
    };
    admit(&linked.tables).map_err(crate::validation)
}

impl Locals {
    fn resolve(&self, reference: &Reference, table: Table) -> Result<String> {
        match reference {
            Reference::Hash(key) => {
                require_hash(key, "reference")?;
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
                        "struct_impl_hash" => Table::Structures,
                        "constant_hash" => Table::Constants,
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

fn authored_signature(
    package: &mut Package,
    signature: &str,
    scope: native::Target<'_>,
    locals: &Locals,
    catalog: &AuthoringCatalog<'_>,
) -> Result<llmlang_spg::FunctionSignature> {
    // Both a declaration and its implementation own the inline callback's
    // signature. Canonical hash operands still require a separately staged row.
    if signature.contains("Callable") && signature.matches("->").count() > 1 {
        let callback = llmlang_spg::checked_callback::Authored::from_source(signature)
            .map_err(crate::validation)?;
        checked_callback::retain(package, callback.required_contract_hash(), catalog)?;
        return llmlang_spg::checked_callback::stage(package, callback).map_err(crate::validation);
    }
    let table = if catalog.exact_layouts { Table::StructureTypes } else { Table::Structures };
    let structures = authored_structure_names(signature).map_err(crate::validation)?
        .into_iter().map(|name| {
            let hash = locals.resolve(selected_structure(&catalog.structures, &name, scope)?, table)?;
            Ok((name, hash))
        }).collect::<Result<BTreeMap<_, _>>>()?;
    let constants = authored_constant_names(signature).map_err(crate::validation)?
        .into_iter().map(|name| {
            let hash = locals.resolve(required_constant(&catalog.constants, &name)?, Table::Constants)?;
            Ok((name, hash))
        }).collect::<Result<BTreeMap<_, _>>>()?;
    let parsed = parse_authored_function_signature_with_constants(
        &package.manifest, signature,
        |name| Ok(structures[name].clone()),
        |name| Ok(constants[name].clone()),
    ).map_err(|error| invalid(error.to_string()))?;
    if package.is_unified_profile() {
        parsed.check_unified_size_types().map_err(|error| invalid(error.to_string()))?;
        if let Some(pin) = llmlang_spg::checked_callback::requirement(&parsed.typed["parameters"][1]["type"])
            .map_err(crate::validation)?
        {
            checked_callback::retain(package, &pin.required_contract_hash, catalog)?;
        }
    }
    Ok(parsed)
}

fn put_foreign_function(
    package: &mut Package, signature: &llmlang_spg::FunctionSignature,
    import_hash: &str, symbol: &str, provided: &str, scope: native::Target<'_>,
) -> Result<String> {
    let signature_hash = package.stage_function_signature(&signature.typed).map_err(crate::validation)?;
    let mut content = json!({
        "function_signature_hash": signature_hash, "provided_contract_hash": provided,
        "canonical_body": {"foreign": {"import_hash": import_hash, "symbol": symbol}},
        "arch": scope.0, "os": scope.1,
    });
    let declaration = package.c_import(&content).map_err(crate::validation)?.expect("foreign body");
    declaration.check_signature(signature).map_err(crate::validation)?;
    let identity = foreign_identity(&signature.typed, declaration, provided, false)?;
    content["impl_hash"] = json!(identity);
    if let Some(existing) = package.tables.get_mut("functions").unwrap().get_mut(&identity) {
        if llmlang_spg::same_imported_function(existing, &content).map_err(crate::validation)? {
            *existing = content;
            return Ok(identity);
        }
    }
    insert_row(package, "functions", &identity, content)?;
    Ok(identity)
}

pub(super) fn local_interface<'a>(
    package: &'a Package, authored: &str,
) -> Result<Option<(&'a String, &'a Value)>> {
    llmlang_spg::unified_imports::local_interface(&package.tables["interfaces"], authored)
        .map_err(crate::validation)
}

/// Check the candidate's namespace as well as the selected catalog checked
/// at replay. A new native slot covers its source path even before the
/// package retains a prototype. Foreign library slots do not introduce names.
pub(super) fn check_intrinsic_path(package: &Package, path: &str) -> Result<()> {
    use llmlang_spg::unified_imports::{from_rows, retained_qualified_candidates};
    let imports = from_rows(&package.tables["imports"], false).map_err(crate::validation)?;
    if retained_qualified_candidates(&imports, &package.tables["interfaces"], path)
        .map_err(crate::validation)?.is_some()
        || local_interface(package, path)?.is_some()
    {
        return Err(invalid(format!("ambiguous intrinsic source path {path}")));
    }
    Ok(())
}

pub(super) fn named_local_provider<'a>(
    package: &'a Package, authored: &str, contract: &str,
) -> Result<&'a Value> {
    let retained = local_interface(package, authored)?.and_then(|(_, row)| row["name"].as_str())
        .ok_or_else(|| crate::validation(format!("missing exact {authored} binding")))?;
    super::decimal_write::provider(package, retained, contract)
}

/// Repeat the lookup in the caller's selected catalog. Never resolve
/// against a combined set of provider bindings at link time.
pub(super) fn selected_local_name<'a>(
    catalog: &'a native::Catalog, authored: &str,
) -> Result<&'a str> {
    llmlang_spg::unified_imports::unique_qualified_path(
        authored, catalog.keys().map(|name| (name.as_str(), name.as_str())),
    ).map_err(crate::validation)?
        .ok_or_else(|| crate::validation(format!("missing selected {authored} binding")))
}

/// An imported type may be retained by an unbound public prototype from
/// its declaring package. A local export with a common prefix cannot
/// supply that evidence. Resolve nested namespaces just as for a call.
pub(super) fn retained_type_prototype(
    package: &Package, slot: &str, interface: &Value,
) -> Result<Option<llmlang_spg::canonical_ast::PackageCall>> {
    let name = string(interface, "name")?;
    let key = string(interface, "interface_hash")?;
    if !llmlang_spg::unified_imports::slot_prefixes_interface(slot, name).map_err(crate::validation)?
        || package.tables["bindings"].values().any(|b| b["interface_hash"] == key)
    {
        return Ok(None);
    }
    let missing = || invalid(format!("missing retained {name} prototype"));
    let Some((reference, _)) = qualified_package_requirement(package, name, missing)? else {
        return Ok(None);
    };
    if reference.package_slot != slot || reference.required_interface_hash != key {
        return Err(crate::validation("retained prototype differs from its declaring package"));
    }
    Ok(Some(reference))
}

pub(super) fn io_requirement(package:&Package,name:&str)->Result<llmlang_spg::canonical_ast::PackageCall>{
    let missing=|| invalid(format!("missing I/O requirement {name}"));
    qualified_package_requirement(package,name,missing)?.map(|(call,_)|call).ok_or_else(missing)
}

/// Resolve an authored path against the caller's import slots and retained
/// prototypes before any tables are merged. A missing prefix permits a local
/// lookup. Multiple matching slots never select the longest or first one.
/// The caller classifies an absent prototype as an incomplete change set
/// or a failed comparison, without altering the resolution rules.
pub(super) fn qualified_package_requirement(
    package: &Package, authored: &str, missing_prototype: impl FnOnce() -> ServerError,
) -> Result<Option<(llmlang_spg::canonical_ast::PackageCall, String)>> {
    use llmlang_spg::unified_imports::{
        from_rows, retained_qualified_candidates, resolve_qualified_interface, selected_package_version,
    };
    let imports = from_rows(&package.tables["imports"], false).map_err(crate::validation)?;
    let Some(candidates) = retained_qualified_candidates(&imports, &package.tables["interfaces"], authored)
        .map_err(crate::validation)? else { return Ok(None); };
    if candidates.is_empty() {
        return Err(missing_prototype());
    }
    let (slot, name) = resolve_qualified_interface(authored, &imports, &candidates)
        .map_err(crate::validation)?;
    let reference = pinned_package_requirement(package, slot, name)?;
    let version = selected_package_version(&imports, slot).map_err(crate::validation)?;
    Ok(Some((reference, version.to_owned())))
}

/// A local binding cannot silently replace a retained import, or vice
/// versa, when their package names have a common segment prefix.
pub(super) fn qualified_call_reference(
    package: &Package, owner: &str, name: &str,
) -> Result<Option<llmlang_spg::canonical_ast::PackageCall>> {
    let reference = imported_call_reference(package, owner, name)?;
    if reference.is_none()
        && !llmlang_spg::unified_imports::slot_prefixes_interface(owner, name).map_err(crate::validation)?
    {
        return Err(crate::validation("missing native package slot"));
    }
    Ok(reference)
}

// A syntax shared by local operations, intrinsics and imports is an
// imported call only when a native slot covers the authored path.
pub(super) fn imported_call_reference(
    package: &Package, owner: &str, name: &str,
) -> Result<Option<llmlang_spg::canonical_ast::PackageCall>> {
    let local = llmlang_spg::unified_imports::slot_prefixes_interface(owner, name)
        .map_err(crate::validation)?;
    let missing = || invalid(format!("operation requires the exact {name} prototype"));
    let Some((reference, _)) = qualified_package_requirement(package, name, missing)? else {
        return Ok(None);
    };
    if reference.package_slot == owner {
        return Err(crate::validation("self import in qualified call"));
    }
    if local && package.tables["bindings"].values().any(|binding| {
        binding["interface_hash"].as_str()
            .and_then(|key| package.tables["interfaces"].get(key))
            .is_some_and(|api| api["name"] == reference.qualified_interface)
    }) {
        return Err(crate::validation("ambiguous local and imported interface"));
    }
    Ok(Some(reference))
}

/// Return the single explicitly called interface for this typed use.
/// Repeated uses of the same path are checked by the full body projection.
pub(super) fn descriptor_path(
    paths: &std::collections::BTreeSet<String>,
    required: super::syscall_contracts::DescriptorUse,
) -> Result<Option<&str>> {
    let mut candidates = paths.iter().filter(|path| required.reviewed_role(path).is_some());
    let selected = candidates.next();
    if candidates.next().is_some() {
        return Err(crate::validation("ambiguous descriptor providers for the same use"));
    }
    Ok(selected.map(String::as_str))
}

pub(super) fn descriptor_call(
    package: &Package, owner: &str, path: &str, required: super::syscall_contracts::DescriptorUse,
) -> Result<llmlang_spg::canonical_ast::PackageCall> {
    let call = imported_call_reference(package, owner, path)?
        .filter(|call| required.matches(call))
        .ok_or_else(|| crate::validation("missing reviewed descriptor import"))?;
    let import = pinned_native_import(package, &call.package_slot)?;
    if import.version.as_deref() != Some(super::syscall_contracts::descriptor_version()?) {
        return Err(invalid("descriptor version differs from the selected review"));
    }
    required.check_signature(package, &call.function_signature_hash).map_err(crate::validation)?;
    Ok(call)
}

fn source_descriptor_call(
    package: &Package, owner: &str, source: &str, required: super::syscall_contracts::DescriptorUse,
) -> Result<llmlang_spg::canonical_ast::PackageCall> {
    let (paths, _) = super::scalar_source::qualified_calls(source);
    let path = descriptor_path(&paths, required)?
        .ok_or_else(|| invalid("missing typed descriptor call"))?;
    descriptor_call(package, owner, path, required)
}

pub(super) fn abort_requirement(
    package: &Package, source: &str,
) -> Result<llmlang_spg::canonical_ast::PackageCall> {
    let block = syn::parse_str(source).map_err(crate::validation)?;
    let path = llmlang_spg::canonical_ast::c_string::abort_name(&block).map_err(crate::validation)?;
    let missing = || invalid("missing qualified abort import");
    let (call, _) = qualified_package_requirement(package, &path, missing)?.ok_or_else(missing)?;
    Ok(call)
}

pub(super) fn pinned_package_requirement(
    package: &Package, slot: &str, name: &str,
) -> Result<llmlang_spg::canonical_ast::PackageCall> {
    pinned_native_import(package, slot)?;
    let mut interfaces = package.tables["interfaces"].iter()
        .filter(|(_, row)| row["name"] == name);
    let (key, row) = interfaces.next()
        .ok_or_else(|| invalid(format!("operation requires the exact {name} prototype")))?;
    if interfaces.next().is_some() {
        return Err(invalid(format!("ambiguous {name} prototype")));
    }
    let interface = llmlang_spg::semantic_identity::UnifiedInterface::from_row(key, row)
        .map_err(crate::validation)?;
    let reference = llmlang_spg::canonical_ast::PackageCall {
        package_slot: slot.into(),
        qualified_interface: interface.name,
        required_interface_hash: interface.interface_hash,
        required_contract_hash: interface.public_contract_hash,
        function_signature_hash: interface.function_signature_hash,
    };
    exact_package_requirement_admission(package)(&reference).map_err(crate::validation)?;
    Ok(reference)
}

/// Resolve an owner-defined Linux descriptor through its typed parameter or result.
/// An imported prototype can use the resource but cannot define its lifecycle.
fn owns_descriptor(package: &Package, owner: &str, ty: &Value) -> Result<bool> {
    use llmlang_spg::structure::{receiver_type, ResourceProfile};
    let Some((pin, _)) = receiver_type(ty) else { return Ok(false) };
    let Some(row) = package.tables["structures"].get(pin) else { return Ok(false) };
    let declaration = &row["canonical_declaration"];
    if declaration["resource"].is_null()
        || string(declaration, "name")?
            .rsplit_once('.')
            .map(|(slot, _)| slot)
            != Some(owner)
    {
        return Ok(false);
    }
    super::native_resource::descriptor(package, pin, ResourceProfile::LinuxFileDescriptor)?;
    Ok(true)
}

/// Read the proposed exact native package pin from the candidate's imports.
pub(super) fn pinned_native_import(package: &Package, slot: &str) -> Result<llmlang_spg::unified_imports::Import> {
    use llmlang_spg::unified_imports::{from_rows, ImportType};

    from_rows(&package.tables["imports"], false).map_err(crate::validation)?
        .into_iter().find(|import| {
            import.kind == ImportType::NativePackage && import.library == slot && import.version.is_some()
        }).ok_or_else(|| invalid(format!("operation requires an exact {slot} version pin")))
}

/// A qualified integer-leading call becomes a syscall candidate only when
/// its selected import declares the registered seven-word prototype.
/// Selection of the actual primitive and its correspondence follows staging.
fn syscall_requirement(
    package: &Package, owner: &str, path: &str,
) -> Result<Option<llmlang_spg::canonical_ast::PackageCall>> {
    let Some(authority) = llmlang_spg::primitive::authority() else { return Ok(None) };
    if !llmlang_spg::unified_imports::slot_prefixes_interface(authority, path)
        .map_err(crate::validation)?
    {
        return Ok(None);
    }
    let Some(call) = imported_call_reference(package, owner, path)? else {
        return Ok(None);
    };
    if !llmlang_spg::primitive::authorized_owner(&call.package_slot)
        || llmlang_spg::resolve_function_signature(
            &package.manifest, &call.function_signature_hash, llmlang_spg::primitive::SYSCALL_I64_SIGNATURE,
        ).is_err()
    {
        return Ok(None);
    }
    llmlang_spg::primitive::wrapper_body("builtin__syscall", &call.required_contract_hash)
        .map_err(crate::validation)?;
    Ok(Some(call))
}

fn project_unified_scoped_syscall(
    reference: llmlang_spg::canonical_ast::PackageCall,
    parsed: &llmlang_spg::FunctionSignature,
    tail: &llmlang_spg::canonical_ast::syscall_adapter::SyscallTail,
    target: native::Target<'_>,
) -> Result<(llmlang_spg::canonical_ast::AstEnvelope, llmlang_spg::named_function_text::NamedFunctionText)> {
    if target != ("x86_64", "linux") {
        return Err(invalid("dependent read/write requires Linux x86-64 scope"));
    }
    let body = super::dependent_syscall::Call::project(tail, parsed, reference.clone())?.ordinary_body(parsed)?;
    let (named, reconstructed) = llmlang_spg::named_function_text::NamedFunctionText::from_ordinary_scoped_syscall(
        tail, parsed, reference,
    ).map_err(crate::validation)?;
    if reconstructed != body {
        return Err(crate::validation("named syscall differs from its ordinary ABI projection"));
    }
    Ok((body, named))
}

/// During object creation selection rows do not exist yet. Follow a
/// unique exact-target bind through its declaration, never an ID spelling.
/// General target fallback remains the responsibility of normal selection.
fn local_call_target<'a>(
    operations: &'a [Operation], name: &str, target: native::Target<'_>,
) -> Result<Option<&'a str>> {
    let declarations = operations.iter().filter_map(|op| match op {
        Operation::PutInterface { id, name: declared, .. } => Some((declared.as_str(), id)),
        _ => None,
    });
    let Some(api) = llmlang_spg::unified_imports::unique_qualified_path(name, declarations)
        .map_err(crate::validation)? else { return Ok(None) };
    let mut bindings = operations.iter().filter_map(|op| match op {
        Operation::Bind {
            interface: Reference::Local { local },
            implementation: Reference::Local { local: function },
            arch, os, expected_implementation: None,
        } if local == api && (arch.as_str(), os.as_str()) == target => Some(function.as_str()),
        _ => None,
    });
    let selected = bindings.next();
    if bindings.next().is_some() {
        return Err(crate::validation("ambiguous local call binding"));
    }
    Ok(selected)
}

fn stage_scoped_entry(
    caller: &str, owner: &str, package: &mut Package, parsed: &llmlang_spg::FunctionSignature,
    body: &Value, provided: &str, scope: native::Target<'_>, locals: &Locals,
) -> Result<Option<String>> {
    use llmlang_spg::named_function_text::scoped_read;
    if scope != native::LINUX_X86_64
        || provided != llmlang_spg::canonical_ast::memory_read::plain_contract()
        || parsed.typed["result"] != "ExitStatus"
        || !package.tables["functions"].values().any(|row|
            row["canonical_body"]["body"]["kind"] == scoped_read::HELPER)
    {
        return Ok(None);
    }
    let Some(source) = body.as_str() else { return Ok(None) };
    let Some((package_name, member)) = scoped_read::entry_callee(source) else { return Ok(None) };
    if package_name != owner
        || llmlang_spg::function_signature_text(&parsed.typed)
            .map_err(crate::validation)? != scoped_read::ENTRY_SIGNATURE
    {
        return Err(crate::validation("expected a local scoped result call"));
    }
    let (name, implementation) = locals.calls.get(caller)
        .filter(|(name, _)| *name == format!("{owner}.{member}"))
        .ok_or_else(|| missing("missing scoped call binding"))?;
    local_interface(package, name)?.ok_or_else(|| missing("missing scoped call declaration"))?;
    let pin = locals.resolve(&Reference::Local { local: implementation.clone() }, Table::Functions)?;
    let helper = package.tables["functions"].get(&pin)
        .ok_or_else(|| missing("missing scoped result provider"))?;
    if helper["canonical_body"]["body"]["kind"] != scoped_read::HELPER
        || helper["provided_contract_hash"] != provided
        || llmlang_spg::target_scope(helper).map_err(crate::validation)? != scope
    {
        return Err(crate::validation("wrong scoped result provider"));
    }
    let transfer = scoped_read::transfer_hash(&helper["canonical_body"]).map_err(crate::validation)?;
    let (named, ast) = scoped_read::entry(source, owner, &pin, transfer).map_err(crate::validation)?;
    stage_unified_function(package, parsed, ast, provided, scope, Some(named)).map(Some)
}

/// Restore an unlinked observation only from the caller's own retained
/// functions. A source spelling or a matching declaration cannot create it.
fn retained_observation(
    caller: &super::Program,
    package: &Package,
    parsed: &llmlang_spg::FunctionSignature,
    source: &str,
    provided: &str,
) -> Result<Option<llmlang_spg::semantic_identity::SemanticFunction>> {
    use llmlang_spg::semantic_identity::SemanticFunction;
    if !caller.unified || caller.manifest != package.manifest {
        return Ok(None);
    }
    let header = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
    if llmlang_spg::named_function_text::sequence_empty::signature(&header).is_none() {
        return Ok(None);
    }
    let syntax = syn::parse_str::<syn::Block>(source).map_err(crate::validation)?;
    let text = syntax.to_token_stream().to_string();
    for (key, row) in &caller.tables["functions"] {
        if row["named_text"]["scalar_signature"] != header || row["named_text"]["text"] != text
            || row["provided_contract_hash"] != provided || !super::unified_source::is_empty_sequence(row)
        {
            continue;
        }
        let retained = SemanticFunction::from_row(key, row).map_err(crate::validation)?;
        check_exact_function_contract(package, provided)?;
        check_intrinsic_path(package, native::SLICE_LEN)?;
        // Replay checks the typed projection, exact text envelope and portable target.
        super::unified_source::reference_ir(package, row)?;
        if package.function_signature(row).map_err(crate::validation)?.typed != parsed.typed {
            return Err(invalid("retained observation declaration changed"));
        }
        return Ok(Some(retained));
    }
    Ok(None)
}

/// Project an authored unified function and stage it with its semantic
/// identity. Supported named bodies also retain their formatted source.
pub(super) fn put_unified_function(
    owner: &str,
    package: &mut Package,
    parsed: &llmlang_spg::FunctionSignature,
    source: &Value,
    providers: Option<(&super::Server, &super::Program)>,
    provided: &str,
    (arch, os): (&str, &str),
) -> Result<String> {
    let Some(source) = source.as_str() else {
        return Err(invalid("a unified-profile function requires a braced source body"));
    };
    if let Some((server, caller)) = providers {
        if let Some((named, body)) = super::bootstrap_stdio_forward::project(
            server, caller, package, parsed, source, provided, (arch, os),
        )? {
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
    }
    let dispatch = dispatch_identifiers(source).map_err(crate::validation)?;
    if (arch, os) == ("", "") && dispatch.calls.contains(native::SLICE_LEN) {
        if let Some((_, caller)) = providers.filter(|(_, caller)| caller.name == owner) {
            if let Some(prior) = retained_observation(caller, package, parsed, source, provided)? {
                return stage_unified_function(
                    package, parsed, prior.canonical_body, provided, (arch, os), prior.named_text,
                );
            }
        }
    }
    let names = &dispatch.names;
    if names.iter().any(|name| {
        ["builtin__atomic_", "builtin__task_", "builtin__thread_"]
            .iter().any(|prefix| name.starts_with(prefix))
    }) {
        if let Some(ast) = super::unified_source::project_primitive(source, &parsed.typed, provided)? {
            let text = super::unified_source::named_primitive(source, provided)?;
            return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
        }
    }
    if (arch, os) == native::LINUX_X86_64 && super::hosted::uses_operations(source) {
        if parsed.callable_kind() == llmlang_spg::CallableKind::Async
            && parsed.typed["parameters"].as_array().into_iter().flatten()
                .any(|p| p["type"]["struct_impl_hash"].is_string())
            && !package.tables["contract_rules"].values()
                .any(|r| r["contract_hash"] == provided && r["kind"] == "ensures")
        {
            return Err(invalid("hosted record owner has no selected frame release proof without a checked result contract"));
        }
        let signature = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        let (text, ast) = super::hosted::author(package, &signature, source, provided, (arch, os))?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    parsed.check_unified_computation_signature().map_err(crate::validation)?;
    if (dispatch.calls.contains("total_scalar") || dispatch.calls.contains("try_arithmetic"))
        && parsed.typed.get("type_parameters").is_none()
    {
        if let Some((text, ast)) = scalar_source::closed_scalar(
            parsed, source, &package.manifest.language_version, (arch, os),
        )? {
            check_exact_function_contract(package, provided)?;
            return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
        }
    }
    if dispatch.calls.contains("slice::as_c_str") && names.contains("match") {
        if dispatch.calls.contains(native::SLICE_LEN) {
            let (named, ast) = llmlang_spg::named_function_text::bounded_c_str::author(parsed, source, provided)
                .map_err(crate::validation)?;
            check_exact_function_contract(package, provided)?;
            super::guarded_byte_read::check_c_str_guard(package)?;
            return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(named));
        }
        let (named, ast) = llmlang_spg::named_function_text::NamedFunctionText::from_c_str_match(parsed,source)
            .map_err(crate::validation)?;
        super::unified_source::check_c_str_intrinsic(package)?;
        return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), Some(named));
    }
    if (arch, os) == native::LINUX_X86_64
        && provided == llmlang_spg::canonical_ast::memory_read::plain_contract()
    {
        use llmlang_spg::named_function_text::scoped_read;
        let operands = super::memory_read::lexical::prototype(&parsed.typed)
            .then(|| llmlang_spg::named_function_text::scoped_callees(source)).flatten();
        if let Some(paths) = operands {
            let [open, read] = paths.map(|name| qualified_call_reference(package, owner, &name));
            let refs = match (open?, read?) {
                (Some(open), Some(read)) => vec![open, read],
                (None, None) => return super::memory_read::lexical::refusal(package, parsed, source, provided),
                _ => return Err(crate::validation("mixed local and imported scoped read calls")),
            };
            let transfer = parsed.typed["result"]["result"][1]["struct_impl_hash"].as_str()
                .ok_or_else(|| crate::validation("missing scoped result record"))?;
            let (named, body) = scoped_read::helper(source, refs,
                llmlang_spg::canonical_ast::ordinary_run_frame::Acquisition::Signatures(&package.tables["function_signatures"]),
                transfer).map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
    }
    if parsed.callable_kind() == llmlang_spg::CallableKind::Async {
        check_exact_function_contract(package, provided)?;
        let (ast, text) = super::unified_computation::author(package, parsed, source)?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    if parsed.callable_kind() == llmlang_spg::CallableKind::Suspending {
        if !super::scalar_source::has_qualified_calls(source) {
            return Err(invalid("stackful suspension requires an admitted fiber boundary"));
        }
        return put_scalar_function(owner, package, parsed, source, provided, (arch, os));
    }
    if (arch, os) == ("aarch64", "macos") {
        darwin_file::check(owner, package, parsed, source, provided, providers)?;
    }
    if let Some(body) = checked_callback::project(package, owner, &parsed.typed, source)? {
        let named = llmlang_spg::named_function_text::NamedFunctionText::from_checked_forward(source, parsed, &body)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if (arch, os) == native::LINUX_X86_64 && provided == llmlang_spg::canonical_ast::empty_length_contract()
        && llmlang_spg::canonical_ast::file_buffer::prototype(&parsed.typed).is_some()
    {
        if let Some(paths) = llmlang_spg::named_function_text::scoped_callees(source) {
            let sig = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
            let [first, second] = paths.map(|name| io_requirement(package, &name));
            let refs = vec![first?, second?];
            llmlang_spg::canonical_ast::ordinary_run_frame::Catalog::selected(
                &package.tables["imports"], &refs[0].package_slot,
            ).map_err(crate::validation)?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_buffer(source, &sig, refs,
                llmlang_spg::canonical_ast::ordinary_run_frame::Acquisition::Signatures(&package.tables["function_signatures"]))
                .map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
    }
    if names.contains("while")
        && llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? == "() -> ExitStatus"
        && llmlang_spg::canonical_ast::write_loop::WriteLoop::candidate(source)
    {
        let write = source_descriptor_call(
            package, owner, source, llmlang_spg::canonical_ast::file_transfer::Mode::Write.descriptor_use(),
        )?;
        let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_write_loop(source, parsed, write)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if dispatch.calls.contains("call") && dispatch.calls.contains("allocation::try_values")
        && llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|s| s == "() -> ExitStatus")
    {
        check_exact_function_contract(package, provided)?;
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("numeric entry requires its exact Linux process cases"));
        }
        let calls = llmlang_spg::canonical_ast::stdio_entry::Numeric::paths(source).map_err(crate::validation)?
            .into_iter().map(|name| qualified_call_reference(package, owner, &name)?
                .ok_or_else(|| invalid("missing numeric import"))).collect::<Result<Vec<_>>>()?;
        let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_numeric(source, calls, provided)
            .map_err(crate::validation)?;
        let entry = llmlang_spg::canonical_ast::stdio_entry::StdioEntry::from_body(&body).map_err(crate::validation)?;
        let profile = entry.numeric.ok_or_else(|| invalid("missing numeric entry calls"))?;
        profile.check_contract(package).map_err(crate::validation)?;
        profile.read_result(&package.tables["function_signatures"], source).map_err(crate::validation)?;
        super::numeric_entry::local_calls(package, &profile)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    let output_calls = if parsed.typed["result"] == "ExitStatus" {
        llmlang_spg::canonical_ast::stdio_entry::output_calls(source)
    } else {
        None
    };
    let output_reference = |name: &str| qualified_call_reference(package, owner, name)?
        .ok_or_else(|| invalid("output requires an imported provider"));
    if let Some([stdout, write, join]) = output_calls.as_deref().filter(|_|
        llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|s| s == "(args: LaunchArgs) -> ExitStatus"))
    {
        let [stdout, write, join] = [output_reference(stdout)?, output_reference(write)?, output_reference(join)?];
        let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_echo(source, [stdout, write, join])
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if (arch, os) == native::LINUX_X86_64
        && llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|s| s == "() -> ExitStatus")
    {
        if dispatch.calls.iter().any(|path| !path.contains("::")) {
            super::application_frames::preflight(package, source)?;
        }
        super::bounded_transfer::echo(package, source)?;
    }
    if let Some([stdout, write]) = output_calls.as_deref().filter(|_|
        llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|s| s == "() -> ExitStatus"))
    {
        let [stdout, write] = [output_reference(stdout)?, output_reference(write)?];
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("hosted stdio entry requires Linux x86-64 scope"));
        }
        let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_stdio_entry(source, parsed, [stdout, write])
            .map_err(crate::validation)?;
        let operation = llmlang_spg::canonical_ast::stdio_entry::StdioEntry::from_body(&body).map_err(crate::validation)?;
        super::stdio_entry::check_requirements(package, &operation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if (arch, os) == native::LINUX_X86_64
        && llmlang_spg::function_signature_text(&parsed.typed)
            .is_ok_and(|s| llmlang_spg::canonical_ast::dispatch::candidate(&s))
        && (llmlang_spg::named_function_text::launch_args_parameter(&parsed.typed).is_none()
            || super::stream_dispatch::calls_command(source))
    {
        let sig = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        let (named, canonical) = super::stream_dispatch::author(package, &sig, source, provided)?;
        return stage_unified_function(package, parsed, canonical, provided, (arch, os), Some(named));
    }
    if let Some(parameter) = llmlang_spg::named_function_text::launch_args_parameter(&parsed.typed) {
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("LaunchArgs dispatch requires explicit Linux x86-64 scope"));
        }
        let body = syn::parse_str::<syn::Block>(source).map_err(crate::validation)?;
        if llmlang_spg::canonical_ast::bootstrap_launcher::check_ordinary_launch_source(&body).is_ok() {
            super::launch_arguments::check_contract(package, provided)?;
            if llmlang_spg::canonical_ast::ordinary_run_frame::source_owner(&body).map_err(crate::validation)? != owner {
                return Err(invalid("launcher requires local dispatch bindings"));
            }
            let (named, canonical) = super::startup_frame::ordinary_launcher::author(
                package, parsed, &body, provided,
            )?;
            return stage_unified_function(package, parsed, canonical, provided, (arch, os), Some(named));
        }
        super::startup_frame::launcher_receive::preflight(owner, package, &parsed.typed, source, provided)?;
        let source = super::launch_arguments::resolve_source(package, source)?;
        super::launch_arguments::check_path_prefix(package, owner, parameter, &source)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_launch_arguments(&source, parsed)
            .map_err(crate::validation)?;
        let body = text.launch_arguments_body().map_err(crate::validation)?
            .ok_or_else(|| invalid("missing named LaunchArgs dispatch"))?;
        let dispatch = llmlang_spg::canonical_ast::launch_arguments::EntryDispatch::from_body(&body.body)
            .map_err(crate::validation)?;
        super::launch_arguments::check_dispatch_contract(package, provided, &dispatch)?;
        super::launch_arguments::frame_ref(&dispatch, package)?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?,
            provided, (arch, os), Some(text));
    }
    if llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|text|
        text == llmlang_spg::canonical_ast::byte_renderer_source::reserved::SIGNATURE)
    {
        let function = super::startup_frame::author_reserved(owner, package, parsed, source, provided, (arch, os))?;
        return stage_unified_function(package, parsed, function.canonical_body, provided,
            (arch, os), function.named_text);
    }
    if let Some((named, body)) = super::startup_frame::project_helper::try_author(
        package, parsed, source, provided, (arch, os),
    )? {
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if let Some((named, body)) = super::startup_frame::check_requirements(owner, package, parsed, source, provided, (arch, os))? {
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if let Some(ast) = super::unified_source::project_primitive(source, &parsed.typed, provided)? {
        let named_text = super::unified_source::named_primitive(source, provided)?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(named_text));
    }
    use llmlang_spg::canonical_ast::syscall_adapter::SyscallTail;
    let dependent = !parsed.dependent_byte_buffers().map_err(crate::validation)?.is_empty();
    if let Ok(tail) = syn::parse_str::<SyscallTail>(source) {
        if let Some(reference) = syscall_requirement(package, owner, &tail.main)? {
            if (arch, os) == native::LINUX_X86_64 {
                application_abi::preflight(owner, package, parsed, &tail, provided)?;
            }
            use llmlang_spg::canonical_ast::scoped_syscall::{family, Family};
            if dependent || family(tail.number).is_some_and(|kind| kind != Family::Transfer) {
                let (ast, named) = project_unified_scoped_syscall(reference, parsed, &tail, (arch, os))?;
                return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), Some(named));
            }
        }
    }
    if !dependent {
        fixed_output_diagnostic::check(package, parsed, source, (arch, os))?;
    }
    if dependent {
        let projection = super::dependent_buffer_source::project_forwarding(
            package, parsed, source, owner, provided, (arch, os),
        )?;
        let mut report = serde_json::to_value(projection)?;
        let rules = super::dependent_buffer_source::declared_forwarding_rules(package, provided)?;
        if let Value::Object(fields) = serde_json::to_value(rules)? {
            report.as_object_mut().expect("forwarding projection object").extend(fields);
        }
        return Err(crate::validation(
            "ordinary dependent byte-buffer calls require checked extent, outcome and frame evidence",
        ).with_verification(json!({
            "dependent_buffer_forwarding": report,
        })));
    }
    if (llmlang_spg::canonical_ast::foreign_tail::candidate(parsed)
        || (parsed.typed["safety"] == "unsafe" && names.contains("CFunction")))
        && super::scalar_source::has_qualified_calls(source)
    {
        let (named, body) = super::foreign_tail::author(package, owner, parsed, source, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if llmlang_spg::named_function_text::parametric_move::parameter(&parsed.typed).is_some() {
        let text = llmlang_spg::named_function_text::parametric_move::project(&parsed.typed, source).map_err(crate::validation)?;
        super::parent_record::check_move_contract(package, provided, (arch, os))?;
        return stage_unified_function(package, parsed, llmlang_spg::named_function_text::parametric_move::body(), provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::vector_clone_parameter(&parsed.typed).is_some() {
        if (arch, os) != native::LINUX_X86_64 && !llmlang_spg::source_member(arch, os) {
            return Err(invalid("generic vector clone requires Linux x86-64 or an explicit source member"));
        }
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let path = llmlang_spg::named_function_text::NamedFunctionText::vector_trap_path(
            named.to_token_stream(),
        ).map_err(crate::validation)?;
        let missing = || invalid("vector clone requires a retained trap import");
        let (trap, _) = qualified_package_requirement(package, &path, missing)?.ok_or_else(missing)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_vector_clone(
            named.to_token_stream(), parsed, trap,
        ).map_err(crate::validation)?;
        super::unified_source::check_vector_contract(package, provided, &parsed.typed, true)?;
        return stage_unified_function(
            package, parsed, text.vector_clone_body().map_err(crate::validation)?, provided, (arch, os), Some(text),
        );
    }
    if llmlang_spg::named_function_text::vector_push_parameters(&parsed.typed).is_some() {
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_vector_push(
            named.to_token_stream(), parsed,
        ).map_err(crate::validation)?;
        super::unified_source::check_vector_push_contract(package, provided, &parsed.typed)?;
        return stage_unified_function(
            package, parsed, llmlang_spg::canonical_ast::vector_push_body(),
            provided, (arch, os), Some(text),
        );
    }
    if llmlang_spg::named_function_text::vector_extend_parameters(&parsed.typed).is_some() {
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_vector_extend(
            named.to_token_stream(), parsed,
        ).map_err(crate::validation)?;
        super::unified_source::check_vector_contract(package, provided, &parsed.typed, false)?;
        return stage_unified_function(
            package, parsed, llmlang_spg::canonical_ast::vector_extend_body(), provided, (arch, os), Some(text),
        );
    }
    if dispatch.calls.contains("resource::release")
        && llmlang_spg::named_function_text::file_close_signature(parsed)
        && owns_descriptor(package, owner, &parsed.typed["parameters"][0]["type"])?
    {
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("explicit File close requires Linux x86-64 scope"));
        }
        let reference = source_descriptor_call(package, owner, source, super::syscall_contracts::DescriptorUse::RELEASE)?;
        let (pin, _) =
            llmlang_spg::structure::receiver_type(&parsed.typed["parameters"][0]["type"])
                .ok_or_else(|| invalid("missing owned close receiver"))?;
        let slot = super::native_resource::linux_descriptor(package, pin, owner)?
            .resource
            .ok_or_else(|| invalid("missing owned close resource"))?;
        let (named, body) =
            llmlang_spg::named_function_text::NamedFunctionText::from_file_close_field(
                source,
                parsed,
                reference,
                &slot.field,
            )
            .map_err(crate::validation)?;
        let empty = contract_identity(
            &package.manifest,
            "function",
            &Value::Null,
            std::iter::empty(),
        )?;
        if provided != empty {
            return Err(invalid("owned File close requires the reviewed rule-free contract"));
        }
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if (arch, os) == native::LINUX_X86_64 && dispatch.calls.contains("resource::release")
        && super::native_resource::stdio_shape::has_file_cleanup_receiver(package, &parsed.typed)?
        && owns_descriptor(package, owner, &parsed.typed["parameters"][0]["type"])?
    {
        let reference = source_descriptor_call(package, owner, source, super::syscall_contracts::DescriptorUse::RELEASE)?;
        super::native_resource::stdio_shape::check_cleanup(source, &reference)?;
        let import = pinned_native_import(package, &reference.package_slot)?;
        let ownership = super::native_resource::stdio_shape::check_cleanup_helper(package, &parsed.typed)?;
        let operation = llmlang_spg::canonical_ast::file_release::FileRelease {
            record_impl_hash: string(&ownership, "record_impl_hash")?.into(),
            field: string(&ownership, "field")?.into(),
            close: reference.clone(),
        };
        let named = llmlang_spg::named_function_text::NamedFunctionText::from_file_release(source, parsed, &operation)
            .map_err(crate::validation)?;
        let empty = contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty())?;
        let ast = operation.canonical_body().map_err(crate::validation)?;
        if named.is_some() && provided == empty && reference.required_contract_hash == empty {
            return stage_unified_function(package, parsed, ast, provided, (arch, os), named);
        }
        let signature = package.stage_function_signature(&parsed.typed).map_err(crate::validation)?;
        let candidate = llmlang_spg::semantic_identity::SemanticFunction::from_projection(
            &signature, ast, provided, arch, os, named,
        ).map_err(crate::validation)?;
        candidate.validate().map_err(crate::validation)?;
        let source_digest = crate::hash(&("llmlang-file-cleanup-source/v1", owner,
            &package.manifest.language_version, &package.manifest.language_component_registry_digest,
            (arch, os), &parsed.typed, provided, source))?;
        return Err(invalid("File cleanup requires the admitted exact close provider")
            .with_verification(json!({"file_cleanup": {
                "status": "REQUIRES_OWNERSHIP_PROOF",
                "source_digest": source_digest,
                "canonical_candidate": candidate,
                "retained_import": import,
                "required_release": reference,
                "ownership": ownership,
            }})));
    }
    if parsed.typed.get("type_parameters").is_some() {
        let prototype = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        if let Some(declaration) = llmlang_spg::canonical_ast::borrowed_iterators::Declaration::parse(&prototype)
            .filter(|d| d.typed == parsed.typed)
        {
            if (arch, os) != ("", "") { return Err(invalid("expected portable sequence provider")); }
            super::unified_source::sequence_contract(package, &declaration.predicate(), provided)?;
            let text = declaration.named(source).map_err(crate::validation)?;
            return stage_unified_function(package, parsed, declaration.profile.body(), provided, (arch, os), Some(text));
        }
    }
    if names.contains("loan") || crate::syscall_contracts::descriptor_owner()
        .is_ok_and(|slot| slot.split('.').all(|part| names.contains(part))) {
        foreign_loan::check(owner, package, parsed, source, provided, (arch, os))?;
    }
    // All errno adapters choose between task and thread storage. A call
    // to just one of those names can be an ordinary package operation.
    use llmlang_spg::canonical_ast::errno_adapter::{TASK, THREAD};
    if dispatch.calls.contains("c_is_null") && dispatch.calls_named(TASK) && dispatch.calls_named(THREAD) {
        let prototype = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        use super::errno_adapter::Op;
        let op = Op::operations().into_iter().find(|op| {
            op.signature() == prototype && package.tables["contract_rules"].values().any(|rule| {
                rule["contract_hash"] == provided && rule["kind"] == "ensures" && rule["predicate"] == op.predicate()
            })
        }).ok_or_else(|| invalid(format!("invalid errno prototype or effect {prototype}")))?;
        super::errno_adapter::contract(package, op, provided, (arch, os))?;
        let calls = Op::paths(source).map_err(crate::validation)?.into_iter().map(|path| {
            qualified_call_reference(package, owner, &path)?.ok_or_else(|| invalid("missing errno provider"))
        }).collect::<Result<Vec<_>>>()?;
        let (named, body) = op.project(source, calls).map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    {
        let prototype = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        if let Some(op) = super::byte_output::Operation::recognize(&prototype) {
            super::byte_output::check_contract(package, op, provided, (arch, os))?;
            let text = op.named(source).map_err(crate::validation)?;
            return stage_unified_function(package, parsed, op.body(), provided, (arch, os), Some(text));
        }
    }
    if llmlang_spg::named_function_text::owned_cursor::signature(parsed) {
        super::byte_reservation::check_contract(package, provided, (arch, os))?;
        let (text, body, _) = llmlang_spg::named_function_text::owned_cursor::author(source, parsed)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?, provided, (arch, os), Some(text));
    }
    if super::fallible_copy::covers(&parsed.typed) {
        let text = llmlang_spg::named_function_text::fallible_copy::author(source)
            .map_err(crate::validation)?;
        let body = text.fallible_copy(&parsed).map_err(crate::validation)?;
        super::fallible_copy::resolve(package, provided, (arch, os), &body)?;
        let ast = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
            encoding_version: 1, body,
        })?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::byte_reservation_signature(parsed) {
        super::byte_reservation::check_contract(package, provided, (arch, os))?;
        let (text, body) = llmlang_spg::named_function_text::NamedFunctionText::from_byte_reservation(source, parsed)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?, provided, (arch, os), Some(text));
    }
    if llmlang_spg::canonical_ast::utf8_transfer::signature(parsed) {
        super::utf8_transfer::check_contract(package, provided, (arch, os))?;
        let (text, body) = llmlang_spg::named_function_text::NamedFunctionText::from_utf8_transfer(source, parsed)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?, provided, (arch, os), Some(text));
    }
    if llmlang_spg::canonical_ast::c_string::is_signature(parsed)
        || llmlang_spg::canonical_ast::byte_join::parameters(&parsed.typed).is_some()
    {
        let (text, body) = super::owned_c_string::project(package, parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if llmlang_spg::canonical_ast::owned_text::Form::of_signature(parsed).is_some() {
        let (text, body) = super::owned_text::project(package, parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if parsed.typed["parameters"][0]["type"].get("managed_region").is_some() {
        let (text, ast) = llmlang_spg::named_function_text::managed_read::project(&parsed.typed, source).map_err(crate::validation)?;
        let hash = stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text))?;
        super::native_region::observation(package, &package.tables["functions"][&hash])?;
        return Ok(hash);
    }
    if llmlang_spg::named_function_text::vector_call::recognize(&parsed.typed).is_some() {
        let (text, body) = llmlang_spg::named_function_text::vector_call::project(&parsed.typed, source).map_err(crate::validation)?;
        super::vector_call::validate(package, &parsed.typed, &body, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::observation_call::recognize(&parsed.typed).is_some() {
        let (text, body) = llmlang_spg::named_function_text::observation_call::project(&parsed.typed, source).map_err(crate::validation)?;
        super::observation_call::validate(package, &parsed.typed, &body, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::zip_consumer::recognize(&parsed.typed).is_some() {
        let (text, body) = llmlang_spg::named_function_text::zip_consumer::project(&parsed.typed, source).map_err(crate::validation)?;
        super::zip_consumer::validate(package, &body, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::owned_event::cursor(&parsed.typed).is_some() {
        let (text, body) = llmlang_spg::named_function_text::owned_event::project(&parsed.typed, source).map_err(crate::validation)?;
        super::owned_event::validate(package, &body, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::iterator_chain::candidate(&parsed.typed, source) {
        let (text, body) = llmlang_spg::named_function_text::iterator_chain::project(&parsed.typed, source).map_err(crate::validation)?;
        super::iterator_chain::validate(package, &body, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if let Some((text, body)) = super::sum_call::author(package, owner, parsed, provided, source, (arch, os))? {
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if let Some(name) = llmlang_spg::named_function_text::shared_call::candidate(parsed, source) {
        if let Some(reference) = imported_call_reference(package, owner, &name)? {
            let retained = package.retained_function_signature(&reference.function_signature_hash)
                .map_err(crate::validation)?;
            if retained.typed.get("type_parameters").is_some() {
                let declaration = llmlang_spg::function_signature_text(&retained.typed).map_err(crate::validation)?;
                let (text, body) = llmlang_spg::named_function_text::shared_call::project(
                    parsed, source, reference, &declaration,
                ).map_err(crate::validation)?;
                return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
            }
        }
    }
    if let Some(name) = llmlang_spg::named_function_text::shared_forward::candidate(parsed, source) {
        if let Some(reference) = imported_call_reference(package, owner, &name)? {
            super::unified_source::check_shared_contract(package, provided, (arch, os))?;
            let (text, body) = llmlang_spg::named_function_text::shared_forward::project(
                parsed, source, reference, provided,
            ).map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
        }
    }
    if llmlang_spg::named_function_text::nominal::covers(&parsed.typed) {
        use super::structural_result::nominal::{project, CallScope};
        let (text, body, _) = project(package, CallScope::Owner(owner), parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, body.ast().map_err(crate::validation)?, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::record_sum::candidate(&parsed.typed, source) {
        let (text, ast, _) = super::structural_result::project_record_sum(
            package, super::structural_result::record_sum::Scope::Owner(owner), parsed, provided, source, (arch, os),
        )?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::record_call::candidate(&parsed.typed, source) {
        let (text, body) = super::record_call::author(package, owner, parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if parsed.typed["result"]["struct_impl_hash"].is_string() && llmlang_spg::named_function_text::managed::candidate(source) {
        let (text, ast) = llmlang_spg::named_function_text::transaction::project(&parsed.typed, source).map_err(crate::validation)?;
        let hash = stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text))?;
        super::native_region::transaction::check(package, &package.tables["functions"][&hash])?;
        return Ok(hash);
    }
    if parsed.typed["result"] == "Bool" && llmlang_spg::named_function_text::managed::candidate(source) {
        let (text, ast) = llmlang_spg::named_function_text::managed::project(&parsed.typed, source).map_err(crate::validation)?;
        let hash = stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text))?;
        super::native_region::checked(package, &package.tables["functions"][&hash])?;
        return Ok(hash);
    }
    if llmlang_spg::named_function_text::record_mutation::candidate(&parsed.typed, source) {
        if let Some((text, ast, _)) = super::structural_result::project_sum_identity(
            package, parsed, provided, source, (arch, os),
        )? {
            return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
        }
        let (text, ast, _, _) = super::record_mutation::project(package, parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    if parsed.typed["result"] == "Unit" {
        let (text, body) = llmlang_spg::named_function_text::NamedFunctionText::from_unit_simd_store(
            &package.manifest.language_version, parsed, source,
        ).map_err(crate::validation)?;
        super::unit_simd_store::check(package, &parsed.typed, &body.body, provided, (arch, os))?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::NamedFunctionText::decimal_text_signature(parsed) {
        let (text, body) = super::decimal_text::project(package, parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::NamedFunctionText::decimal_write_signature(parsed) {
        let (text, body) = super::decimal_write::project(package, parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?, provided, (arch, os), Some(text));
    }
    let success_record = parsed.typed["result"]["result"][0]["struct_impl_hash"].as_str()
        .filter(|pin| package.tables["structures"].contains_key(*pin));
    if let Some(pin) = parsed.typed["result"]["struct_impl_hash"].as_str().or(success_record) {
        let declaration = super::native_record::declaration(package, pin)?;
        if !declaration.parents.is_empty()
            || llmlang_spg::named_function_text::parent_record::projection_candidate(&parsed.typed, source)
            || (parsed.typed["parameters"] == json!([]) && declaration.fields.iter().any(|f| matches!(f.kind, llmlang_spg::structure::MemberType::Structure { .. })))
            || (declaration.fields.iter().any(|f| matches!(f.kind, llmlang_spg::structure::MemberType::Structure { .. }))
                && (llmlang_spg::named_function_text::parent_record::conditional_candidate(source)
                    || parsed.typed["parameters"] == json!([])))
        {
            let pinned;
            let source = if llmlang_spg::named_function_text::parent_record::projection_candidate(&parsed.typed, source) {
                pinned = super::structural_result::calls::pin_local(package, owner, source)?;
                &pinned
            } else { source };
            let (text, body, _, _) = super::parent_record::project(package, parsed, provided, source, (arch, os))?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
        }
    }
    if parsed.typed["result"]["struct_impl_hash"].is_string() {
        let (text, body, _) = super::structural_result::project_constructor(
            package, parsed, provided, source, (arch, os),
        )?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?,
            provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::record_field_parameter(&parsed.typed).is_some()
        || llmlang_spg::named_function_text::record_suffix_parameters(&parsed.typed).is_some()
    {
        let (text, body, _) = super::structural_result::project_record(
            package, parsed, provided, source, (arch, os),
        )?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?,
            provided, (arch, os), Some(text));
    }
    if super::structural_result::covers_sum_try(&parsed.typed) {
        let source = super::structural_result::calls::pin_local(package, owner, source)?;
        let (text, body) = super::structural_result::project_sum_try(package, parsed, provided, &source, None)?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?,
            provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::parametric_sum::covers(&parsed.typed) {
        let (text, body) = super::structural_result::project_generic_sum(package, parsed, provided, source)?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?,
            provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::result_option_parameter(&parsed.typed).is_some() {
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_result_option(source, parsed)
            .map_err(crate::validation)?;
        let body = super::structural_result::check_option_projection(package, parsed, provided, &text)?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?,
            provided, (arch, os), Some(text));
    }
    if parsed.typed["result"]["result"].is_array() {
        use llmlang_spg::canonical_ast::memory_read as stream;
        let memory = stream::receiver(&parsed.typed).and_then(|pin| stream::record(package, pin).ok());
        if (memory.is_some() && stream::reader_signature(&parsed.typed))
            || (names.contains("while") && stream::loop_signature(&parsed.typed))
        {
            let receiver = &parsed.typed["parameters"][0]["type"];
            let local = if let Some(declaration) = memory {
                declaration.name.rsplit_once('.').is_some_and(|(slot, _)| slot == owner)
            } else {
                owns_descriptor(package, owner, receiver)?
            };
            if (arch, os) != native::LINUX_X86_64 || !local {
                return Err(crate::validation(
                    "exact read requires its scoped record owner",
                ));
            }
            check_intrinsic_path(package, native::SLICE_LEN)?;
            let (named, body) = super::memory_read::project(package, parsed, source, provided)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if let Some((receiver, _)) =
            llmlang_spg::canonical_ast::file_write_all::prototype(&parsed.typed)
                .filter(|_| names.contains("while"))
        {
            if (arch, os) != native::LINUX_X86_64 {
                return Err(invalid("named File write_all requires Linux x86-64 scope"));
            }
            check_intrinsic_path(package, native::SLICE_LEN)?;
            let target = llmlang_spg::canonical_ast::file_write_all::writer_target(source)
                .map_err(crate::validation)?;
            let (writer_name, writer) = super::write_all::writer(package, owner, receiver, &target)?;
            let (named, body) =
                llmlang_spg::named_function_text::NamedFunctionText::from_file_write_all(
                    source, parsed, &writer_name, writer,
                )
                .map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if (arch, os) == native::LINUX_X86_64
            && llmlang_spg::canonical_ast::file_transfer::Mode::from_signature(&parsed.typed)
                == Some(llmlang_spg::canonical_ast::file_transfer::Mode::Write)
            && owns_descriptor(package, owner, &parsed.typed["parameters"][0]["type"])?
        {
            if (arch, os) != native::LINUX_X86_64 {
                return Err(invalid("named Linux File write requires Linux x86-64 scope"));
            }
            check_intrinsic_path(package, native::SLICE_LEN)?;
            let reference = source_descriptor_call(
                package, owner, source, llmlang_spg::canonical_ast::file_transfer::Mode::Write.descriptor_use(),
            )?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_transfer(source, parsed, reference)
                .map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if llmlang_spg::canonical_ast::file_open_active::matches_signature(&parsed.typed)
            .map_err(crate::validation)?
            && owns_descriptor(package, owner, &parsed.typed["result"]["result"][0])?
        {
            let (paths, _) = super::scalar_source::qualified_calls(source);
            let calls = llmlang_spg::canonical_ast::file_open_active::SITES.into_iter()
                .map(|(_, required)| {
                    let path = descriptor_path(&paths, required)?
                        .ok_or_else(|| invalid("missing descriptor call in File open"))?;
                    descriptor_call(package, owner, path, required)
                }).collect::<Result<Vec<_>>>()?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_open(
                source, parsed, calls, llmlang_spg::canonical_ast::file_open_active::conversion(package, source)
                    .map_err(crate::validation)?,
            ).map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if llmlang_spg::canonical_ast::file_seek_active::matches_signature(&parsed.typed)
            && owns_descriptor(package, owner, &parsed.typed["parameters"][0]["type"])?
        {
            if let Some(path) = super::file_seek_native::authoring::candidate(source)? {
                let candidate = super::file_seek_native::authoring::prepare(
                    owner, package, parsed, source, provided, (arch, os), &path,
                )?;
                return stage_unified_function(package, parsed, candidate.canonical_body,
                    provided, (arch, os), candidate.named_text);
            }
        }
        super::structural_result::check_payloads(package, &parsed.typed)?;
        if (arch, os) == native::LINUX_X86_64 && dispatch.calls.contains("resource::acquire")
            && super::native_resource::movable_stdio_result(package, &parsed.typed)?
            && owns_descriptor(package, owner, &parsed.typed["result"]["result"][0])?
        {
            let projection = super::native_resource::stdio_shape::check_acquisition(package, &parsed.typed, source)?;
            let reference = source_descriptor_call(package, owner, source, super::syscall_contracts::DescriptorUse::COMMAND)?;
            let import = pinned_native_import(package, &reference.package_slot)?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_acquisition(source, parsed, reference.clone())
                .map_err(crate::validation)?;
            let signature = package.stage_function_signature(&parsed.typed).map_err(crate::validation)?;
            let candidate = llmlang_spg::semantic_identity::SemanticFunction::from_projection(
                &signature, body, provided, arch, os, Some(named),
            ).map_err(crate::validation)?;
            candidate.validate().map_err(crate::validation)?;
            let empty = contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty())?;
            if provided == empty {
                return stage_unified_function(package, parsed, candidate.canonical_body, provided, (arch, os), candidate.named_text);
            }
            return Err(invalid("File acquisition requires checked ownership and native lowering")
                .with_verification(json!({"file_acquisition": {
                    "status": "REQUIRES_OWNERSHIP_AND_LOWERING", "source": projection,
                    "canonical_candidate": candidate,
                    "required_fcntl": reference, "retained_import": import,
                    "provided_contract_hash": provided, "target": [arch, os],
                }})));
        }
        let claims_read_prefix = package.tables["contract_rules"].values().any(|rule| {
            rule["contract_hash"] == provided && rule["kind"] == "ensures"
                && rule["predicate"].as_str().and_then(llmlang_spg::canonical_ast::file_transfer::prefix_operand).is_some()
        });
        if claims_read_prefix {
            super::read_prefix::file_rule(package, provided, &parsed.typed)?;
            if (arch, os) != native::LINUX_X86_64 {
                return Err(invalid("named Linux read Result requires Linux x86-64 scope"));
            }
            check_intrinsic_path(package, native::SLICE_LEN)?;
            match super::read_prefix::check_linux_source(package, &parsed.typed, source) {
                Some(super::read_prefix::Proof::Proved) => {}
                Some(super::read_prefix::Proof::WritesSuffix { .. }) => {
                    return Err(invalid("read Result writes outside the successfully transferred prefix"));
                }
                None => return Err(invalid("read Result does not preserve the exact resource and outcome branches")),
            }
            let reference = source_descriptor_call(
                package, owner, source, llmlang_spg::canonical_ast::file_transfer::Mode::Read.descriptor_use(),
            )?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_transfer(source, parsed, reference)
                .map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_record_outcome(source, parsed)
            .map_err(crate::validation)?;
        super::structural_result::check_moves(package, parsed, provided, &text, (arch, os))?;
        let body = text.record_outcome_body().map_err(crate::validation)?
            .ok_or_else(|| invalid("missing structural Result branch body"))?;
        return stage_unified_function(package, parsed, serde_json::to_value(body)?,
            provided, (arch, os), Some(text));
    }
    if super::owned_byte_update::covers(&parsed.typed) {
        if (arch, os) != ("", "") {
            return Err(invalid("the owned byte update requires a portable caller"));
        }
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(
            named.to_token_stream(),
        ).map_err(crate::validation)?;
        let body = text.owned_update(&parsed).map_err(crate::validation)?;
        super::owned_byte_update::resolve(package, provided, &body)?;
        let ast = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
            encoding_version: 1, body,
        })?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    let byte_search = super::byte_search::covers(&parsed.typed);
    if byte_search || super::byte_update::covers(&parsed.typed) {
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(
            named.to_token_stream(),
        ).map_err(crate::validation)?;
        let body = match text.borrowed_update(&parsed).map_err(crate::validation)? {
            Some(body) => body,
            None => super::callable_source::project_named_byte_body(package, parsed.clone(), &named)?,
        };
        if byte_search {
            super::byte_search::check(package, &parsed.typed, &body, provided)?;
        } else {
            super::byte_update::check(package, &parsed.typed, &body, provided)?;
        }
        let ast = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
            encoding_version: 1, body,
        })?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    // Only Linux-targeted byte record programs can select local
    // platform bindings. Keep existing dedicated forms on their own route.
    // A malformed prefix rewrite must still reach its exact writer below.
    // Otherwise the general record printer can admit a changed bound,
    // source or suffix under the dedicated bootstrap prototype.
    use llmlang_spg::canonical_ast::ByteVectorOperation as VectorOp;
    let vectors = std::cell::OnceCell::new();
    let vectors = || vectors.get_or_init(|| super::vector_requirements::Requirements::new(package, owner, source))
        .as_ref().map_err(|error| crate::validation(error.message.clone()));
    let prefix_rewrite = super::unified_source::prefix_rewrite_signature(&parsed.typed)
        && vectors()?.available();
    if !prefix_rewrite && (arch, os) == native::LINUX_X86_64
        && llmlang_spg::canonical_ast::byte_program::refusal::admitted(provided)
        && llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|s|
            llmlang_spg::canonical_ast::byte_program::records::prototype(&s).is_ok())
    {
        use llmlang_spg::named_function_text::NamedFunctionText;
        let syntax: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let tokens = syntax.to_token_stream();
        if NamedFunctionText::from_source_tokens(tokens).is_err() {
            let refs = vectors()?.used()?;
            if let Ok((text, body)) = NamedFunctionText::from_byte_record(package, parsed, source, refs) {
                super::unified_source::byte_program_calls(package, &body)?;
                return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
            }
        }
    }
    // A typed byte record may have the same prototype as the frame
    // validator. Only the latter requires the validator's own providers.
    let validator = if (arch, os) == native::LINUX_X86_64 {
        llmlang_spg::canonical_ast::ordinary_validator_source::supports(parsed)
    } else {
        llmlang_spg::function_signature_text(&parsed.typed)
            .is_ok_and(|text| text == llmlang_spg::canonical_ast::frame_validator::SIGNATURE)
    };
    if validator
    {
        if llmlang_spg::source_member(arch, os) {
            check_exact_function_contract(package, provided)?;
            if provided != llmlang_spg::canonical_ast::empty_length_contract() {
                return Err(invalid("source validator requires its empty contract"));
            }
            let signature = package.clone().stage_function_signature(&parsed.typed).map_err(crate::validation)?;
            let function = llmlang_spg::named_function_text::validator_member::candidate(
                &signature, source, os,
            ).map_err(crate::validation)?;
            let row = function.to_row().map_err(crate::validation)?;
            super::validator_member::calls(package, &row)?
                .ok_or_else(|| invalid("missing source validator providers"))?;
            return stage_unified_function(package, parsed, function.canonical_body, provided,
                (arch, os), function.named_text);
        }
        if let Some(function) = super::frame_validator::author_ordinary(
            owner, package, parsed, source, provided, (arch, os),
        )? {
            return stage_unified_function(package, parsed, function.canonical_body, provided,
                (arch, os), function.named_text);
        }
        return super::frame_validator::require_whole_body_verification(
            package, parsed, source, provided, (arch, os),
        );
    }
    // Existing token consumers and shared table searches use the same
    // prototypes. Preserve their exact scanner/comparator resolution.
    if llmlang_spg::named_function_text::byte_program::parameters(parsed).is_some() {
        use llmlang_spg::named_function_text::NamedFunctionText;
        let syntax: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        if NamedFunctionText::from_source_tokens(syntax.to_token_stream()).is_err() {
            if !matches!((arch, os), ("", "") | native::LINUX_X86_64)
                || !llmlang_spg::canonical_ast::byte_program::refusal::admitted(provided)
            {
                return Err(invalid("checked byte programs require portable or Linux x86-64 scope and a supported contract"));
            }
            let (text, body) = NamedFunctionText::from_byte_program(parsed, source).map_err(crate::validation)?;
            super::unified_source::byte_program_calls(package, &body)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
        }
    }
    if super::shared_byte_order::covers(&parsed.typed) {
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(
            named.to_token_stream(),
        ).map_err(crate::validation)?;
        let (body, reference) = text.shared_order(parsed).map_err(crate::validation)?;
        super::shared_byte_order::resolve(package, provided, reference)?;
        return stage_unified_function(
            package, parsed, serde_json::to_value(body)?, provided, (arch, os), Some(text),
        );
    }
    if super::token_guard::is_call_operands(&parsed.typed) {
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(
            named.to_token_stream(),
        ).map_err(crate::validation)?;
        let (body, references) = text.call_operands(parsed).map_err(crate::validation)?;
        super::token_guard::resolve_call_operands(package, provided, references)?;
        return stage_unified_function(
            package, parsed, serde_json::to_value(body)?, provided, (arch, os), Some(text),
        );
    }
    if super::token_guard::is_binary_helper(&parsed.typed) {
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(
            named.to_token_stream(),
        ).map_err(crate::validation)?;
        let (body, scanner, operator) = text.binary_helper(parsed).map_err(crate::validation)?;
        super::token_guard::resolve_binary(package, provided, &scanner, operator)?;
        return stage_unified_function(
            package, parsed, serde_json::to_value(body)?, provided, (arch, os), Some(text),
        );
    }
    let quoted_pin = super::guarded_byte_read::is_token_scan(&parsed.typed)
        && syn::parse_str::<syn::Block>(source).ok().and_then(|named|
            llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(named.to_token_stream()).ok())
            .is_some_and(|text| text.is_quoted_pin());
    if quoted_pin || super::token_guard::covers(&parsed.typed) {
        use llmlang_spg::named_function_text::NamedFunctionText;
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let text = NamedFunctionText::from_source_tokens(named.to_token_stream()).map_err(crate::validation)?;
        let (envelope, reference) = text.token_consumer(parsed).map_err(crate::validation)?;
        super::token_guard::resolve_for(package, provided, &reference, (arch, os))?;
        let ast = serde_json::to_value(envelope)?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    if super::guarded_byte_read::covers(&parsed.typed) {
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        if let Some(text) = llmlang_spg::named_function_text::NamedFunctionText::from_frame_layout(
            named.to_token_stream(), parsed,
        ).map_err(crate::validation)? {
            let (envelope, calls) = text.frame_layout_body().map_err(crate::validation)?
                .ok_or_else(|| invalid("missing named frame layout body"))?;
            super::frame_layout::calls(package, provided, &calls, (arch, os))?;
            return stage_unified_function(package, parsed, serde_json::to_value(envelope)?, provided, (arch, os), Some(text));
        }
        let named_source = llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(named.to_token_stream());
        if let Ok(text) = &named_source {
            if text.framing_utf8_scan() {
                let body = llmlang_spg::canonical_ast::framing_utf8::scan();
                super::guarded_byte_read::checked_lowering(package, provided, &parsed.typed, &body)?;
                let ast = llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body };
                ast.validate().map_err(crate::validation)?;
                return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), Some(text.clone()));
            }
        }
        let body = super::callable_source::project_named_byte_body(package, parsed.clone(), &named)?;
        super::guarded_byte_read::checked_lowering(package, provided, &parsed.typed, &body)?;
        let range = llmlang_spg::canonical_ast::GuardedByteRange::check(&body);
        let inline = match range {
            Some(llmlang_spg::canonical_ast::GuardedByteRange::BoundedInline { bytes, .. }) =>
                llmlang_spg::named_function_text::NamedFunctionText::from_inline_guarded_range(parsed, bytes, &body)
                    .map_err(crate::validation)?,
            _ => None,
        };
        let ast = llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body };
        let named_text = if let Some(inline) = inline {
            Some(inline)
        } else if super::guarded_byte_read::is_field_end(&parsed.typed)
            || super::guarded_byte_read::is_framing_header(&parsed.typed)
            || super::guarded_byte_read::is_token_scan(&parsed.typed)
            || (parsed.typed["result"] == "I32" && parsed.typed["parameters"][1]["type"] == "I32") {
            Some(named_source.map_err(crate::validation)?)
        } else if let Some(text) = named_source.ok().filter(|text| text.is_framing_scan()) {
            Some(text)
        } else {
            llmlang_spg::named_function_text::NamedFunctionText::from_typed_compound(source, parsed, &ast)
                .map_err(crate::validation)?
        };
        return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), named_text);
    }
    if super::bootstrap_byte_emitter::signature(parsed)
        && vectors()?.available()
    {
        use llmlang_spg::named_function_text::NamedFunctionText;
        if let Ok(named) = syn::parse_str::<syn::Block>(source) {
            let tokens = named.to_token_stream();
            if let Some(named) = NamedFunctionText::from_source_tokens(tokens.clone())
                .ok()
                .filter(NamedFunctionText::has_bootstrap_emitter_shape)
            {
                // An incomplete projector is outside source scope before
                // any replacement of its reader pin or lookup of imports.
                // Preserve that refusal even when individual leaves qualify.
                if (arch, os) != native::LINUX_X86_64
                    && (named.row_projector_calls().map_err(crate::validation)?.is_some()
                        || named.call_projector_calls().map_err(crate::validation)?.is_some())
                {
                    return Err(invalid("the exact bootstrap byte emitter requires Linux x86-64 scope"));
                }
                let clone = vectors()?.get(VectorOp::Clone)?;
                let (text, envelope) = if named.literal_choice().map_err(crate::validation)?.is_some() {
                    NamedFunctionText::from_literal_choice(tokens, parsed, clone)
                } else if named.framing_json_call().map_err(crate::validation)?.is_some() {
                    let append = vectors()?.get(VectorOp::Extend)?;
                    let push = vectors()?.get(VectorOp::Push)?;
                    named.from_framing_json(parsed, [clone, append, push])
                } else if llmlang_spg::function_signature_text(&parsed.typed)
                    .is_ok_and(|text| text == llmlang_spg::canonical_ast::guard_projector::DISPATCH_SIGNATURE
                        || text == llmlang_spg::canonical_ast::command_dispatch::SIGNATURE)
                {
                    NamedFunctionText::from_bootstrap_dispatch(tokens, parsed, clone)
                } else {
                    let operation = if llmlang_spg::function_signature_text(&parsed.typed)
                        .is_ok_and(|text| text == llmlang_spg::canonical_ast::framing_decimal::SIGNATURE)
                    { VectorOp::Push } else { VectorOp::Extend };
                    let second = vectors()?.get(operation)?;
                    NamedFunctionText::from_bootstrap_emitter(tokens, parsed, clone, second)
                }.map_err(crate::validation)?;
                // Recheck the bound form so the guarded literal walk is
                // replayed with the actual copy and append requirements.
                if (arch, os) != native::LINUX_X86_64
                    && !(llmlang_spg::source_member(arch, os) && (text.link_join().map_err(crate::validation)?.is_some()
                        || text.link_validator().map_err(crate::validation)?.is_some()
                        || text.checked_source_windows().map_err(crate::validation)?.is_some()
                        || text.decimal_emitter_calls().map_err(crate::validation)?.is_some()))
                {
                    return Err(invalid("the exact bootstrap byte emitter requires Linux x86-64 scope"));
                }
                super::bootstrap_byte_emitter::check(package, parsed, provided, &text, (arch, os))?;
                return stage_unified_function(package, parsed, serde_json::to_value(envelope)?,
                    provided, (arch, os), Some(text));
            }
        }
    }
    if llmlang_spg::named_function_text::NamedFunctionText::vector_concat_signature(parsed)
        && vectors()?.available()
    {
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("vector concatenation requires Linux x86-64 scope"));
        }
        use llmlang_spg::named_function_text::NamedFunctionText;
        let vectors = vectors()?;
        let clone = vectors.get(VectorOp::Clone)?;
        let concat = vectors.get(VectorOp::Extend).and_then(|append|
            NamedFunctionText::from_vector_concat_in(package, source, parsed, clone, append)
                .map_err(crate::validation));
        let (text, envelope) = match concat {
            Ok(pair) => pair,
            Err(_) => {
                let (text, body) = NamedFunctionText::from_byte_program_in(
                    package, parsed, source, vectors.used()?,
                ).map_err(crate::validation)?;
                check_exact_function_contract(package, provided)?;
                if !llmlang_spg::canonical_ast::byte_program::refusal::admitted(provided) {
                    return Err(invalid("unsupported byte builder contract"));
                }
                super::unified_source::byte_program_calls(package, &body)?;
                return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
            }
        };
        super::bootstrap_byte_emitter::check(package, parsed, provided, &text, (arch, os))?;
        return stage_unified_function(package, parsed, serde_json::to_value(envelope)?,
            provided, (arch, os), Some(text));
    }
    if super::owned_byte_vec::covers(&parsed.typed) {
        let input = &parsed.typed["parameters"][0]["type"];
        if input == "Allocation<U8>" && (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("allocation-to-vector requires Linux x86-64 scope"));
        }
        let body = super::callable_source::project_byte_collection(package, parsed.clone(), source)?;
        super::owned_byte_vec::checked_lowering(package, provided, &parsed.typed, &body)?;
        let ast = llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body };
        let text = if input != "ByteSlice" {
            llmlang_spg::named_function_text::NamedFunctionText::from_typed_compound(source, parsed, &ast)
                .map_err(crate::validation)?
        } else {
            llmlang_spg::named_function_text::NamedFunctionText::from_checked_byte_copy(source, parsed, &ast)
                .map_err(crate::validation)?
        };
        if input == "Allocation<U8>" && text.is_none() {
            return Err(invalid("allocation-to-vector requires its checked named source"));
        }
        return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), text);
    }
    if super::bounded_byte_append::covers(&parsed.typed) {
        let body = super::callable_source::project_byte_collection(package, parsed.clone(), source)?;
        super::bounded_byte_append::check_contract(package, provided, &parsed.typed)?;
        super::bounded_byte_append::byte(&body)?;
        let ast = llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body };
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_typed_compound(
            source, parsed, &ast,
        ).map_err(crate::validation)?;
        return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), text);
    }
    if dispatch.calls.contains("try_arithmetic")
        && llmlang_spg::named_function_text::checked_integer::generic_arithmetic_parameter(&parsed.typed).is_some()
    {
        if (arch, os) != ("", "") {
            return Err(invalid("checked fixed integer arithmetic requires portable scope"));
        }
        check_exact_function_contract(package, provided)?;
        let (text, body) = llmlang_spg::named_function_text::NamedFunctionText::from_checked_integer(parsed, source, provided)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if dispatch.calls.contains("try_arithmetic") {
        return Err(invalid("unsupported overflow-option signature"));
    }
    if matches!(parsed.typed["result"].as_str(), Some("U8" | "USize")) {
        use llmlang_spg::named_function_text::NamedFunctionText;
        if let Ok(syntax) = syn::parse_str::<syn::Block>(source) {
            if let Some(text) = NamedFunctionText::from_byte_control(syntax.to_token_stream(), parsed)
                .map_err(crate::validation)?
            {
                let body = super::callable_source::project_named_byte_body(package, parsed.clone(), &syntax)?;
                let restored = text.byte_control_body().map_err(crate::validation)?
                    .ok_or_else(|| invalid("missing named byte control body"))?;
                if restored.body != body {
                    return Err(invalid("named byte control text changes the typed AST"));
                }
                return stage_unified_function(package, parsed, serde_json::to_value(restored)?,
                    provided, (arch, os), Some(text));
            }
        }
    }
    if prefix_rewrite {
        if (arch, os) != native::LINUX_X86_64 && !llmlang_spg::source_member(arch, os) {
            return Err(invalid("the exact bootstrap prefix rewrite requires Linux x86-64 or an explicit source member"));
        }
        let imports = [vectors()?.get(VectorOp::Clone)?, vectors()?.get(VectorOp::Extend)?]
            .into_iter().map(|call| (call.qualified_interface.clone(), call)).collect();
        let body = super::callable_source::project_prefix_rewrite(package, parsed.clone(), source, &imports)?;
        let (clone, append) = llmlang_spg::canonical_ast::prefix_rewrite::requirements(&body)
            .ok_or_else(|| invalid("expected the exact guarded bootstrap prefix rewrite"))?;
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let (text, envelope) = llmlang_spg::named_function_text::NamedFunctionText::from_prefix_rewrite(
            named.to_token_stream(), parsed, clone.clone(), append.clone(),
        ).map_err(crate::validation)?;
        if envelope.body != body {
            return Err(invalid("named prefix rewrite changes the checked body"));
        }
        let ast = serde_json::to_value(envelope)?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    let instruction = llmlang_spg::primitive::authority()
        .filter(|owner| owner.split('.').all(|segment| names.contains(segment)))
        .and_then(|_| super::unified_simd::forward::authored_call(source));
    if instruction.is_some() || llmlang_spg::named_function_text::simd::recognizes_with(
        &llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?,
        |name| dispatch.calls.contains(name),
    ) {
        let source = instruction.as_deref().unwrap_or(source);
        let (text, ast) = super::unified_simd::author(package, parsed, source, provided, (arch, os))?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::floating::signature(parsed).is_some() {
        let (text, ast) = super::unified_float::author(package, parsed, source, provided, (arch, os))?;
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    put_scalar_function(owner, package, parsed, source, provided, (arch, os))
}

fn put_scalar_function(
    owner: &str,
    package: &mut Package,
    parsed: &llmlang_spg::FunctionSignature,
    source: &str,
    provided: &str,
    (arch, os): (&str, &str),
) -> Result<String> {
    let scalar_type = |spelling: &str| {
        if matches!(spelling.to_ascii_lowercase().as_str(), "iword" | "uword")
            && !matches!(spelling, "IWord" | "UWord") {
            return Err(invalid("word names require IWord or UWord"));
        }
        serde_json::from_value::<llmlang_spg::canonical_ast::ScalarType>(
            json!(spelling.to_lowercase()),
        )
        .map_err(|_| {
            invalid(format!("the unified profile does not admit the {spelling} type"))
        })
    };
    // The body surface of this increment: every parameter and the result are
    // scalar types. The hosted main keeps its ADR-032 ExitStatus signature;
    // its body is an ordinary scalar body whose fixed-width integer result
    // is the exit status.
    let body_result = if parsed.typed["result"] == "ExitStatus" {
        llmlang_spg::canonical_ast::ScalarType::I32
    } else {
        let result = parsed.typed["result"].as_str()
            .ok_or_else(|| invalid("missing function result"))?;
        scalar_type(result)?
    };
    let parameters = parsed.typed["parameters"].as_array()
        .ok_or_else(|| invalid("missing function parameters"))?
        .iter()
        .map(|parameter| {
            let name = parameter["name"].as_str()
                .ok_or_else(|| invalid("missing parameter name"))?;
            let kind = parameter["type"].as_str()
                .ok_or_else(|| invalid("unified parameters must be scalar types"))?;
            Ok((name.to_owned(), scalar_type(kind)?))
        })
        .collect::<Result<Vec<_>>>()?;
    // Plan item 102: qualified package/interface calls lower through the
    // candidate's exact retained requirement catalog over its own IMPORTS
    // slots. The named-text reader retains those semantic requirements.
    // Provider versions stay outside the identity (ADR-073).
    // Unknown spellings, ambiguous slots and ambiguous
    // requirement revisions fail closed here.
    // Parameter types determine the width of writes to local copies and
    // check package-call arguments without collapsing the callable kind.
    // Width inference for assignments and package arguments needs the same
    // types as AST projection. Parameters and lexical locals shadow exact pins.
    let mut constants = BTreeMap::new();
    for hash in llmlang_spg::constant::body_constant_pins(source).map_err(crate::validation)? {
        if let Some(row) = package.tables["constants"].get(&hash) {
            if let Some(ty) = llmlang_spg::constant::scalar_literal_type(&row["canonical_declaration"])
                .map_err(crate::validation)?
            {
                constants.insert(hash, ty);
            }
        }
    }
    let tags: Vec<_> = constants.iter()
        .map(|(hash, ty)| (format!("Constant_{hash}"), ty))
        .chain(parameters.iter().map(|(name, ty)| (name.clone(), ty)))
        .map(|(name, ty)| Ok((name, super::unified_source::tag(*ty)?.to_owned())))
        .collect::<Result<_>>()?;
    let (ir, requirement) = super::scalar_source::lower_unified_scalar(package, source, &tags)?;
    if parsed.callable_kind() != llmlang_spg::CallableKind::Synchronous
        && super::scalar_source::requires_array_proof(&ir)
    {
        return Err(invalid("fixed array locals require a synchronous scalar body"));
    }
    if let Some(record) = returned_layout_size(&ir) {
        if parsed.callable_kind() == llmlang_spg::CallableKind::Suspending {
            return Err(invalid("layout query cannot introduce a suspension boundary"));
        }
        let (text, replay) = prepare_local_layout_size(owner, package, record, parsed, provided, (arch, os), &ir)?;
        return stage_unified_function(package, parsed, serde_json::to_value(replay)?, provided, (arch, os), Some(text));
    }
    let mut resolved = BTreeSet::new();
    super::obligations::collect_pins(&ir, &mut resolved);
    let pins: Vec<_> = resolved.into_iter()
        .map(|call| (call.callee_impl_hash, call.required_contract_hash))
        .collect();
    for (callee, required) in &pins {
        function_case_input::check_use(package, required, || {
            let row = package.tables["functions"].get(callee)
                .ok_or_else(|| invalid("missing function_case callee"))?;
            package.function_signature(row).map_err(crate::validation)
        })?;
    }
    // Both the source-member gate and the named writer must recognize
    // the same statement exits as the ordinary scalar projection.
    let frame_scalar = || {
        let mut syntax: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        super::scalar_source::normalize_exits(&mut syntax)?;
        llmlang_spg::named_function_text::NamedFunctionText::from_frame_scalar(
            syntax.to_token_stream(), parsed,
        ).map_err(crate::validation)
    };
    // The exact direct-call catalog of the candidate's own admitted rows:
    // every pinned callee must resolve to an authorized implementation with
    // its complete required contract, and its scalar signature types every
    // argument at authoring.
    let catalog = if llmlang_spg::source_member(arch, os) && pins.is_empty() && requirement.is_none() {
        // No native catalog can resolve a source-member call. Only a
        // fully replayed scalar leaf may proceed with an empty catalog.
        frame_scalar()?.ok_or_else(|| invalid("unsupported source scalar leaf"))?;
        BTreeMap::new()
    } else {
        llmlang_spg::canonical_ast::build_exact_scalar_call_catalog(
            &package.manifest,
            &package.tables["functions"],
            &package.tables["function_signatures"],
            &pins,
            (arch, os),
            exact_direct_contract_admission(package),
        ).map_err(|error| invalid(error.to_string()))?
    };
    let empty_requirements = llmlang_spg::canonical_ast::ScalarPackageCallCatalog::new();
    let requirements = match &requirement {
        Some(context) => context.packages(),
        None => &empty_requirements,
    };
    let body = llmlang_spg::canonical_ast::project_scalar_ir_with_constants(
        &parameters, body_result, &ir, &catalog, requirements, &BTreeMap::new(), &constants,
    ).map_err(|error| invalid(error.to_string()))?;
    let envelope = llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body };
    if parsed.callable_kind() != llmlang_spg::CallableKind::Synchronous
        && super::unified_source::choices::contains(&envelope.body.statements)
    {
        return Err(invalid("ordinary value choices require a synchronous scalar body"));
    }
    if super::unified_source::counted::contains(&envelope.body.statements) {
        if parsed.callable_kind() != llmlang_spg::CallableKind::Synchronous {
            return Err(invalid("ordinary counted loops require a synchronous scalar body"));
        }
        envelope.validate().map_err(crate::validation)?;
        let names = parameters.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
        let mut projected = envelope.body.statements.clone();
        super::unified_source::choices::lower(&mut projected)?;
        let scope = super::unified_source::ScalarScope { parameters: &names, constants: &package.tables["constants"] };
        super::unified_source::counted::expand(&projected, scope, envelope.body.callable_kind)?;
    }
    if parsed.callable_kind() == llmlang_spg::CallableKind::Suspending && !envelope.scalar_package_tail() {
        return Err(invalid("stackful suspension requires an admitted fiber boundary"));
    }
    let ast = serde_json::to_value(&envelope)?;
    let uses_constants = !constants.is_empty()
        && !llmlang_spg::constant::scalar_constant_types(&ast).map_err(crate::validation)?.is_empty();
    if uses_constants && parsed.callable_kind() != llmlang_spg::CallableKind::Synchronous {
        return Err(invalid("literal constants require an ordinary synchronous scalar body"));
    }
    let named_text = if !uses_constants && parsed.typed["result"] == "I32" && pins.is_empty() && requirement.is_none() {
        frame_scalar()?
    } else {
        None
    };
    let named_text = if named_text.is_none() {
        llmlang_spg::named_function_text::NamedFunctionText::from_ordinary_scalar(&ir, parsed, &ast)
            .map_err(crate::validation)?
    } else {
        named_text
    };
    if llmlang_spg::target_word::uses_words(&ast) {
        if named_text.is_none() {
            return Err(invalid("word scalars require canonical named text"));
        }
        super::scalar_source::check_word_initializers(source, &envelope.body.statements)?;
    }
    stage_unified_function(package, parsed, ast, provided, (arch, os), named_text)
}

fn stage_unified_function(
    package: &mut Package, parsed: &llmlang_spg::FunctionSignature,
    ast: Value, provided: &str, (arch, os): native::Target<'_>,
    named_text: Option<llmlang_spg::named_function_text::NamedFunctionText>,
) -> Result<String> {
    stage_unified_function_in(package, parsed, ast, provided, (arch, os), named_text, None)
}

/// Only the private transaction can supply an independently resolved grammar.
/// Ordinary MCP proposals always enter with no selected exception.
#[cfg(any())]
pub(super) fn stage_selected_dispatch(
    package: &mut Package, parsed: &llmlang_spg::FunctionSignature,
    selected: &llmlang_spg::hosted_vector::SelectedDispatch,
) -> Result<String> {
    let f = selected.function();
    if package.tables["functions"].contains_key(&f.impl_hash) {
        return Err(invalid("expected a new staged dispatcher"));
    }
    check_exact_function_contract(package, &f.provided_contract_hash)?;
    stage_unified_function_in(package, parsed, f.canonical_body.clone(), &f.provided_contract_hash,
        (&f.arch, &f.os), f.named_text.clone(), Some(selected))
}

fn stage_unified_function_in(
    package: &mut Package, parsed: &llmlang_spg::FunctionSignature,
    ast: Value, provided: &str, (arch, os): native::Target<'_>,
    named_text: Option<llmlang_spg::named_function_text::NamedFunctionText>,
    selected: Option<&llmlang_spg::hosted_vector::SelectedDispatch>,
) -> Result<String> {
    // A recognized behavioral hash permits a projection, never a missing
    // or inconsistent rule preimage in the workspace.
    if provided != llmlang_spg::canonical_ast::empty_length_contract()
        && llmlang_spg::canonical_ast::byte_program::refusal::direct(provided)
    {
        check_exact_function_contract(package, provided)?;
    }
    let signature_hash = package
        .stage_function_signature(&parsed.typed)
        .map_err(|error| invalid(error.to_string()))?;
    let function = if let Some(scope) = selected {
        // Its identity is derived by full named replay and source borrow
        // validation. The ordinary constructor requires context-free pins.
        let f = scope.function();
        if f.function_signature_hash != signature_hash || f.canonical_body != ast
            || f.provided_contract_hash != provided || f.arch != arch || f.os != os
            || f.named_text != named_text
        {
            return Err(invalid("staged function differs from selected declaration"));
        }
        f.clone()
    } else {
        llmlang_spg::semantic_identity::SemanticFunction::from_projection(
            &signature_hash, ast, provided, arch, os, named_text,
        ).map_err(|error| invalid(error.to_string()))?
    };
    let identity = function.impl_hash.clone();
    let row = match selected {
        Some(scope) => function.to_selected_row(scope),
        None => function.to_row(),
    }.map_err(crate::validation)?;
    // A named alias has its own key. An exact repeat keeps the immutable row.
    if let Some(existing) = package.tables["functions"].get(&identity) {
        if existing != &row {
            return Err(invalid("conflicting immutable implementation"));
        }
        return Ok(identity);
    }
    if function.named_text.is_none() {
        return Err(invalid("new unified functions require reversible named text"));
    }
    insert_row(package, "functions", &identity, row)?;
    Ok(identity)
}

/// Both the named declaration and the single ADR-073 object feed the same
/// exact import resolver. A historical import reference is neither form.
fn unified_foreign_body(
    body: &Value,
) -> Result<Option<llmlang_spg::unified_imports::ForeignDeclaration>> {
    if let Some(source) = body.as_str() {
        return llmlang_spg::named_function_text::NamedFunctionText::authored_foreign(source)
            .map_err(crate::validation);
    }
    let Some(foreign) = body.get("foreign") else { return Ok(None) };
    if body.as_object().is_none_or(|fields| fields.len() != 1) {
        return Err(invalid("canonical body must select one implementation"));
    }
    serde_json::from_value(foreign.clone())
        .map(Some)
        .map_err(|error| invalid(format!("invalid unified foreign declaration: {error}")))
}

/// Check the value predicates of an external declaration before staging it.
/// This creates no proof or assumption. Other profiles and effect clauses
/// retain their separate checks and cannot be discharged by scalar typing.
fn check_foreign_scalar_predicates(
    package: &Package, parsed: &llmlang_spg::FunctionSignature, provided: &str,
) -> Result<()> {
    let Ok(scalar) = parsed.unified_scalar_contract_types() else {
        return Ok(());
    };
    check_exact_function_contract(package, provided)?;
    let prefix = format!("{provided}:");
    let rules: Vec<_> = package.tables["contract_rules"].range(prefix.clone()..)
        .take_while(|(key, _)| key.starts_with(&prefix))
        .map(|(_, rule)| rule)
        .filter(|rule| matches!(rule["kind"].as_str(),
            Some("requires" | "ensures" | "error_declaration" | "error_guard")))
        .collect();
    if rules.is_empty() {
        return Ok(());
    }
    let (params, result) = super::scalar_backend::signature(&scalar)?;
    let clauses = super::scalar_backend::clauses(&rules, &params, result)?;
    super::contract_frontend::compile(&clauses)
        .map(|_| ())
        .map_err(|e| invalid(format!("foreign function contract {provided}: {}", e.message)))
}

/// Author one unified-profile foreign declaration FUNCTIONS row (plan item
/// 102). Under U-FN-10 each symbol declares its own calling convention
/// (C or, for fixed integer signatures on Linux x86-64, Win64). It resolves
/// the exact native-library `(library, type)` row in the candidate's own
/// IMPORTS table, so a declaration without its
/// declared import row fails the change set. The stored body is the
/// canonical foreign envelope and the row identity is the ADR-074 ImplHash
/// over the signature, the envelope BodyHash, the provided contract and the
/// target scope; no provider object, ABI or import hash is stored
/// (U-FN-6, U-IMP-5) — the concrete target ABI and the selected artifact
/// belong to resolution.
fn put_unified_foreign_declaration(
    package: &mut Package,
    parsed: &llmlang_spg::FunctionSignature,
    declaration: llmlang_spg::unified_imports::ForeignDeclaration,
    provided: &str,
    (arch, os): (&str, &str),
) -> Result<String> {
    declaration.validate().map_err(|error| invalid(error.to_string()))?;
    let imports = llmlang_spg::unified_imports::from_rows(&package.tables["imports"], false)
        .map_err(crate::validation)?;
    declaration.resolve(&imports).map_err(|error| invalid(error.to_string()))?;
    check_foreign_scalar_predicates(package, parsed, provided)?;
    let ast = declaration.canonical_body().map_err(crate::validation)?;
    let named_text = llmlang_spg::named_function_text::NamedFunctionText::from_foreign(&declaration)
        .map_err(crate::validation)?;
    stage_unified_function(package, parsed, ast, provided, (arch, os), Some(named_text))
}

pub(crate) fn materialize_imports(package: &mut Package) -> Result<()> {
    let mut legacy = Vec::new();
    for (hash, row) in &package.tables["functions"] {
        let Some(value) = row.get("c_import") else { continue };
        let import: llmlang_spg::CImport = serde_json::from_value(value.clone())?;
        if import.signature.is_some() || import.effect.is_some() {
            if package.tables.contains_key("imports") {
                return Err(crate::validation("re-author legacy imports with C aliases or embedded effects before publishing v17"));
            }
            // Preserve the original identity and physical representation of v15 archives.
            return Ok(());
        }
        legacy.push((hash.clone(), import));
    }
    for (hash, import) in legacy {
        let pin = package.stage_c_import(&import.provider()).map_err(crate::validation)?;
        let row = package.tables.get_mut("functions").unwrap().get_mut(&hash).unwrap();
        let fields = row.as_object_mut().expect("function record");
        fields.remove("c_import");
        fields.insert("canonical_body".into(), json!({"foreign": {"import_hash": pin, "symbol": import.symbol}}));
    }
    Ok(())
}

fn implementation_signature(
    package: &mut Package,
    signature: &str,
    scope: native::Target<'_>,
    locals: &Locals,
    catalog: &AuthoringCatalog<'_>,
) -> Result<llmlang_spg::FunctionSignature> {
    let parsed = authored_signature(package, signature, scope, locals, catalog)?;
    // Both the predeclared and immediate paths must reject a deferred
    // implementation before registering its signature or parsing its body.
    llmlang_spg::signature_bindings::require_concrete(&parsed).map_err(crate::validation)?;
    Ok(parsed)
}

fn put(
    owner: &str,
    package: &mut Package,
    baseline: &Package,
    operation: &Operation,
    locals: &Locals,
    catalog: &AuthoringCatalog<'_>,
    prepared: Option<llmlang_spg::FunctionSignature>,
    providers: Option<(&super::Server, &super::Program)>,
    dependencies: &[&llmlang_spg::Tables],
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
            if rules.iter().filter(|r| matches!(r.kind, RuleKind::OnlyFeatures)).count() > 1 {
                return Err(invalid("duplicate only_features clause"));
            }
            let bounds = rules.iter().filter(|r| matches!(r.kind, RuleKind::SchedulingEffects)).count();
            if bounds > 1 {
                return Err(invalid("duplicate scheduling_effects clause"));
            }
            if bounds != 0 && !package.is_unified_profile() {
                return Err(invalid("scheduling_effects requires a unified contract"));
            }
            for rule in rules {
                let content = canonical_rule(rule, false)?;
                let identity = rule_identity(&content)?;
                if canonical.insert(identity, content).is_some() {
                    return Err(invalid("duplicate contract rule"));
                }
            }
            if rules.iter().any(|rule| matches!(rule.kind, RuleKind::FunctionCase)) {
                function_case_input::check_set(package, &canonical.values().collect::<Vec<_>>())?;
            }
            let identity = contract_identity(
                &package.manifest,
                "function",
                &Value::Null,
                canonical.keys(),
            )?;
            // Fail-closed admission: a previously staged exact function
            // contract must already carry its complete, identity-consistent
            // rule membership. Authoring merges request and review metadata
            // only; it never repairs or extends a corrupted staged contract.
            if package.tables["contracts"].contains_key(&identity) {
                check_exact_function_contract(package, &identity)?;
            }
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
            // Admission re-checks the staged membership as a whole, so a stale
            // row under this contract's key prefix fails the operation even
            // when the operation itself wrote only consistent rows.
            check_exact_function_contract(package, &identity)?;
            Ok(identity)
        }
        Operation::PutStateContract { kind, state_signature, rules, .. } => {
            let mut signature = state_signature.clone();
            locals.rewrite_ir(&mut signature)?;
            let signature = serde_json::from_value(signature)?;
            package.stage_state_contract(*kind, &signature, rules, dependencies).map_err(crate::validation)
        }
        Operation::PutImport(ImportPut::Provider { provider, .. }) => {
            if package.is_unified_profile() {
                // The unified IMPORTS table holds canonical flat rows keyed
                // by `(library, type)` (section 4.2); a V17 provider row has
                // a different shape and no key in this profile.
                return Err(invalid(
                    "a unified candidate authors imports with the put_import (library, type) form",
                ));
            }
            package.stage_c_import(provider).map_err(crate::validation)
        }
        Operation::PutFunction {
            signature,
            canonical_body,
            c_import,
            arch,
            os,
            provided_contract,
            previous,
            expected_hash,
            id,
        } => {
            check_edit(baseline, Table::Functions, previous, expected_hash)?;
            if !llmlang_spg::valid_function_target(arch, os)
                || (!package.is_unified_profile() && llmlang_spg::source_member(arch, os))
            {
                return Err(invalid("unregistered function architecture or OS target"));
            }
            let exact = catalog.exact_layouts;
            if exact && ((arch.as_str(), os.as_str()) != native::LINUX_X86_64
                || c_import.is_some() || !canonical_body.is_string())
            {
                return Err(invalid("exact-layout functions require a Linux x86-64 source implementation"));
            }
            let provided = locals.resolve(provided_contract, Table::Contracts)?;
            let scope = (arch.as_str(), os.as_str());
            let parsed = match prepared {
                Some(parsed) => parsed,
                None => implementation_signature(package, signature, scope, locals, catalog)?,
            };
            if package.is_unified_profile() {
                // Only interfaces may defer a buffer extent proof. This also
                // checks foreign declarations before staging an implementation.
                parsed.dependent_byte_buffers().map_err(crate::validation)?;
                function_case_input::check_use(package, &provided, || Ok(parsed.clone()))?;
                // Unified authoring (plan items 037 and 102): the body is a
                // braced source or the canonical foreign declaration. The
                // historical C-import declaration and foreign-reference
                // shapes never reach this profile — the C import path below
                // stages V17 provider rows, and the unified FUNCTIONS row
                // stores no provider object or import hash (U-FN-6, U-IMP-5).
                if let Some(declaration) = unified_foreign_body(canonical_body)? {
                    return put_unified_foreign_declaration(
                        package, &parsed, declaration, &provided,
                        (arch.as_str(), os.as_str()),
                    );
                }
                // Resolve ADR-066 names in the selected package context before
                // the record reader computes the immutable semantic body.
                let resolved;
                let scalar = canonical_body.as_str().is_some_and(|source| {
                    (source.contains("constant") || source.contains("Constant_")) && scalar_literal_scope(&parsed)
                });
                let canonical_body = if let Some(source) = canonical_body.as_str().filter(|source| {
                    scalar || source.contains("constant")
                        && (llmlang_spg::named_function_text::nominal::covers(&parsed.typed)
                            || parsed.typed["result"]["struct_impl_hash"].is_string()
                            || parsed.typed["result"]["result"][0]["struct_impl_hash"].is_string()
                            || llmlang_spg::named_function_text::record_mutation::candidate(&parsed.typed, source))
                }) {
                    let (authored, pins) = visit_authored_constants(
                        source, &catalog.constants, Some(&parsed),
                        &mut |reference| locals.resolve(reference, Table::Constants).map(Some),
                    )?;
                    if scalar {
                        for pin in pins {
                            if let Some(&row) = catalog.imported_literals.get(pin.as_str()) {
                                insert_row(package, "constants", &pin, row.clone())?;
                            } else if package.tables["constants"].get(&pin).is_none_or(|row| external_literal(owner, row)) {
                                return Err(missing(format!("no local or selected constant {pin}")));
                            }
                        }
                    }
                    resolved = authored.map(Value::String);
                    resolved.as_ref().unwrap_or(canonical_body)
                } else { canonical_body };
                if c_import.is_some() {
                    return Err(invalid("a unified-profile function cannot declare a C import"));
                }
                if let Some(pin) = stage_scoped_entry(id, owner, package, &parsed, canonical_body, &provided, scope, locals)? {
                    return Ok(pin);
                }
                return put_unified_function(
                    owner, package, &parsed, canonical_body, providers, &provided,
                    (arch.as_str(), os.as_str()),
                );
            }
            let table = if exact { Table::StructureTypes } else { Table::Structures };
            if let Some(foreign) = authored_foreign_body(canonical_body)? {
                if c_import.is_some() {
                    return Err(invalid("a function may declare only one foreign implementation"));
                }
                let pin = locals.resolve(&foreign.import, Table::Imports)?;
                return put_foreign_function(package, &parsed, &pin, &foreign.symbol, &provided, scope);
            }
            if let Some(import) = c_import {
                if !canonical_body.is_null() {
                    return Err(invalid("a C import cannot also have a source body"));
                }
                let declaration = serde_json::to_value(import)?;
                let import = llmlang_spg::CImport::from_value(&package.manifest, &declaration, scope)
                    .map_err(crate::validation)?;
                import.check_signature(&parsed).map_err(crate::validation)?;
                if import.effect.is_some() &&
                    import.effect != package.foreign_effect(&provided).map_err(crate::validation)?
                {
                    return Err(invalid("declare C import effects in the provided foreign contract"));
                }
                let hash = package.stage_c_import(&import.provider()).map_err(crate::validation)?;
                return put_foreign_function(package, &parsed, &hash, &import.symbol, &provided, scope);
            }
            if canonical_body.is_null() {
                return Err(invalid("a function requires a source body or C import declaration"));
            }
            if let Some(source) = canonical_body.as_str() {
                if let Some(name) = super::builtin::find_builtin(source, super::builtin::retired_io)? {
                    return Err(crate::validation(format!("{name} has been retired. Import a typed I/O provider")));
                }
                if let Some(name) = super::builtin::find_builtin(source, super::bitcast::retired)? {
                    return Err(crate::validation(format!("{name} has been retired. Use bitcast")));
                }
                if let Some(name) = super::builtin::find_builtin(source, |name| {
                    matches!(name, "builtin__to_f64_f16" | "builtin__to_f64_e5m2" | "builtin__to_f64_e4m3fn"
                        | "builtin__sqrt_f16" | "builtin__sqrt_e5m2" | "builtin__sqrt_e4m3fn" | "builtin__sqrt_f32" | "builtin__sqrt_f64" | "builtin__sqrt_f80"
                        | "builtin__from_f64_f16" | "builtin__from_f64_e5m2" | "builtin__from_f64_e4m3fn" | "builtin__copysign_f80"
                        | "builtin__from_f64_f80" | "builtin__from_f32_f80" | "builtin__from_f16_f80"
                        | "builtin__from_e4m3fn_f80" | "builtin__from_e5m2_f80"
                        | "builtin__to_f64_f80" | "builtin__to_f32_f80" | "builtin__to_f16_f80"
                        | "builtin__to_e4m3fn_f80" | "builtin__to_e5m2_f80")
                        || super::builtin::retired_f80_integer_conversion(name)
                })? {
                    let interface = name.trim_start_matches("builtin__");
                    return Err(crate::validation(format!("{name} has been retired. Use a registered {interface} interface")));
                }
            }
            let mut body = canonical_body.clone();
            if structure_edition(package) || exact {
                if let Some(source) = body.as_str() {
                    if let Some(canonical) = native_record::canonicalize(source, &mut |name| {
                        locals.resolve(selected_structure(&catalog.structures, name, (arch, os))?, table)
                    })? {
                        body = json!(canonical);
                    }
                }
            }
            if let Some(source) = body.as_str() {
                if let Some(canonical) = visit_authored_constants(source, &catalog.constants, None, &mut |reference| {
                    locals.resolve(reference, Table::Constants).map(Some)
                })?.0 {
                    body = json!(canonical);
                }
            }
            if let Some(source) = body.as_str() {
                // Historical source calls keep the owning native interface
                // catalog, even in the callable-effects edition. Unified
                // functions were projected into their ASTs above.
                if !exact && parsed.clone().into_scalar().is_ok()
                    && !super::builtin::uses_source_primitive(source)
                    && !native::uses_native_operation(source, &package.manifest.language_version)
                    && !native_record::uses_source(&package.manifest.language_version, source)
                {
                    scalar_source::lower(source, &package.manifest.language_version)?;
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
            signature,
            function_signature_hash,
            previous,
            expected_hash,
            ..
        } => {
            check_edit(baseline, Table::Interfaces, previous, expected_hash)?;
            require_text(name, "interface name")?;
            let public = locals.resolve(public_contract, Table::Contracts)?;
            let mut object = json!({"name": name, "public_contract_hash": public});
            let identity = if package.is_unified_profile() {
                let prototype = match (signature, function_signature_hash) {
                    (Some(text), None) => {
                        let parsed = authored_signature(package, text, ("", ""), locals, catalog)?;
                        package.stage_function_signature(&parsed.typed).map_err(crate::validation)?
                    }
                    (None, Some(hash)) => hash.clone(),
                    _ => return Err(invalid(
                        "a unified interface requires exactly one of signature and function_signature_hash",
                    )),
                };
                object["function_signature_hash"] = json!(prototype);
                llmlang_spg::semantic_identity::interface_hash(name, &public, &prototype)
                    .map_err(crate::validation)?
            } else {
                if signature.is_some() || function_signature_hash.is_some() {
                    return Err(invalid("an explicit interface prototype requires the unified profile"));
                }
                interface_identity(name, &public)?
            };
            object["interface_hash"] = json!(identity);
            insert_row(
                package,
                "interfaces",
                &identity,
                object,
            )?;
            Ok(identity)
        }
        Operation::PutConstant { name, kind, value, .. } => {
            if package.is_unified_profile() && name.rsplit_once('.').map(|(slot, _)| slot) != Some(owner) {
                return Err(crate::validation("constant declaration must belong to the package namespace"));
            }
            package.stage_constant(
                name, &llmlang_spg::constant::Declaration::Literal { kind: kind.clone(), value: value.clone() },
            ).map_err(crate::validation)
        }
        Operation::PutEnum { name, copy_policy, variants, .. } => package.stage_constant(
            name, &llmlang_spg::constant::Declaration::Enum { copy_policy: *copy_policy, variants: variants.clone() },
        ).map_err(crate::validation),
        Operation::PutStaticVariable {
            name, structure, canonical_initializer, previous, expected_hash, ..
        } => {
            if !package.is_unified_profile() {
                return Err(invalid("static variables require a unified-profile candidate"));
            }
            let structure = locals.resolve(structure, Table::Structures)?;
            row(package, Table::Structures, &structure)?;
            let identity = llmlang_spg::semantic_identity::static_revision_key(owner,
                name, &structure, canonical_initializer,
            ).map_err(crate::validation)?;
            // A static name denotes a single storage location. Replacing
            // the declaration retires its previous row in this candidate.
            check_edit(package, Table::StaticVariables, previous, expected_hash)?;
            if let Some(previous) = previous {
                package.tables.get_mut("static_variables").unwrap().remove(previous);
            }
            insert_row(package, "static_variables", &identity, json!({
                "name": name,
                "struct_impl_hash": structure, "canonical_initializer": canonical_initializer,
            }))?;
            Ok(identity)
        }
        Operation::PutStructure {
            name, fields, parents, copy_policy, contract_hash, cleanup, resource, ..
        } => {
            let mut declaration = json!({
                "name": name, "fields": fields, "parents": parents,
                "copy_policy": copy_policy,
            });
            if let Some(cleanup) = cleanup {
                declaration["cleanup"] = json!(cleanup);
            }
            if let Some(resource) = resource {
                declaration["resource"] = json!(resource);
            }
            locals.rewrite_ir(&mut declaration)?;
            if let Some(contract) = contract_hash {
                declaration["contract_hash"] = json!(locals.resolve(contract, Table::Contracts)?);
            }
            let declaration: llmlang_spg::structure::Declaration = serde_json::from_value(declaration)?;
            if !package.is_unified_profile() && declaration.fields.iter().any(|field|
                matches!(field.kind, llmlang_spg::structure::MemberType::FixedArray { .. }))
            {
                return Err(invalid("fixed structure arrays require unified exact-layout declarations"));
            }
            // Unified STRUCTURES always carries exact declarations (§4.7).
            if package.is_unified_profile() || exact_layout_edition(package) {
                let structure = exact_declaration_row(&declaration, |pin| {
                    let identity = std::iter::once(&package.tables).chain(dependencies.iter().copied())
                        .find_map(|tables| tables["structures"].get(pin))
                        .and_then(|row| row["identity_hash"].as_str())
                        .ok_or_else(|| llmlang_spg::Error::Invalid(format!("missing structure declaration {pin}")))?;
                    Ok(identity.to_owned())
                }).map_err(crate::validation)?;
                let key = string(&structure, "struct_impl_hash")?.to_owned();
                insert_row(package, "structures", &key, structure)?;
                return Ok(key);
            }
            package
                .stage_structure_with_dependencies(&declaration, dependencies)
                .map_err(crate::validation)
        }
        Operation::PutStructureLayout { structure, target_abi_profile, fields, .. } => {
            let pin = locals.resolve(structure, Table::Structures)?;
            let declaration = serde_json::from_value(exact_row(package, dependencies, Table::Structures, &pin)?
                ["canonical_declaration"].clone())?;
            let layouts = exact_layouts(package, dependencies)?;
            let mut field_options = serde_json::Map::new();
            for field in fields {
                let mut options = serde_json::Map::new();
                for option in &field.options {
                    let (key, value) = match option {
                        LayoutOption::ByteOrder { byte_order } => ("byte_order", json!(byte_order)),
                        LayoutOption::Nested { layout_hash } => {
                            ("layout_hash", json!(locals.resolve(layout_hash, Table::StructureLayouts)?))
                        }
                    };
                    if options.insert(key.into(), value).is_some() {
                        return Err(invalid(format!("duplicate layout option {key} for {}", field.name)));
                    }
                }
                if field_options.insert(field.name.clone(), Value::Object(options)).is_some() {
                    return Err(invalid(format!("duplicate layout field {}", field.name)));
                }
            }
            let layout = ExactLayout::derive_record_with_enums(
                &pin, &declaration, target_abi_profile.clone(),
                serde_json::from_value(Value::Object(field_options))?, |hash| layouts.get(hash),
                |hash| {
                    if !package.is_unified_profile() {
                        return Ok(None);
                    }
                    std::iter::once(&package.tables).chain(dependencies.iter().copied())
                        .find_map(|tables| tables["constants"].get(hash))
                        .map(|row| record_enum_geometry(hash, row)).transpose()
                },
            ).map_err(crate::validation)?;
            let key = layout.layout_hash().to_owned();
            insert_row(package, "structure_layouts", &key, json!(layout))?;
            Ok(key)
        }
        Operation::PutStructureType { layout, .. } => {
            let pin = locals.resolve(layout, Table::StructureLayouts)?;
            let layouts = exact_layouts(package, dependencies)?;
            let selected = layouts.get(&pin).ok_or_else(|| missing(format!("missing structure layout {pin}")))?;
            let identity = selected.type_hash().map_err(crate::validation)?;
            insert_row(package, "structure_types", &identity, json!({
                "type_hash": identity, "layout_hash": pin,
            }))?;
            Ok(identity)
        }
        _ => unreachable!("only creations have local IDs"),
    }
}

fn unstaged_direct_pins(package: &Package, operation: &Operation) -> BTreeSet<String> {
    let Operation::PutFunction { canonical_body: Value::String(source), .. } = operation else {
        return BTreeSet::new();
    };
    if !source.contains("call") {
        return BTreeSet::new();
    }
    // Leave non-block forms and syntax errors to their own readers.
    let Ok(pins) = super::obligations::exact_call_pins(source) else {
        return BTreeSet::new();
    };
    pins.into_iter().map(|(_, pin)| pin)
        .filter(|pin| !package.tables["functions"].contains_key(pin))
        .collect()
}

fn create_objects(
    owner: &str,
    package: &mut Package,
    baseline: &Package,
    operations: &[Operation],
    dependencies: &[&llmlang_spg::Tables],
    imported_literals: ImportedLiterals<'_>,
    providers: Option<(&super::Server, &super::Program)>,
) -> Result<Locals> {
    // Resolve all creations before applying selection operations. A request may
    // place a binding or a function before the objects it refers to.
    let mut pending = BTreeMap::new();
    let mut catalog = authoring_catalog(
        baseline, operations, dependencies, imported_literals, package.is_unified_profile().then_some(owner),
    )?;
    catalog.providers = providers;
    let mut locals = Locals {
        calls: BTreeMap::new(),
        identities: BTreeMap::new(),
        kinds: BTreeMap::new(),
    };
    for operation in operations {
        if let Some((id, table)) = local_id(operation) {
            require_text(id, "local ID")?;
            if locals.kinds.insert(id.to_string(), table).is_some() {
                return Err(invalid(format!("duplicate local ID {id}")));
            }
            pending.insert(id, (operation, local_references(operation, &catalog)?));
        }
    }
    // A local entry may sort before its callee. Add the same dependency
    // used for explicit local references before constructing the ready set.
    if package.is_unified_profile() {
        for op in operations {
            let Operation::SetEntryPoint {
                implementation: Some(Reference::Local { local }), ..
            } = op else { continue };
            let Some((Operation::PutFunction {
                canonical_body: Value::String(source), arch, os, ..
            }, refs)) = pending.get_mut(local.as_str()) else { continue };
            let target = (arch.as_str(), os.as_str());
            if target != native::LINUX_X86_64 { continue; }
            let Some((namespace, member)) =
                llmlang_spg::named_function_text::scoped_read::entry_callee(source)
            else { continue };
            if namespace != owner { continue; }
            let name = format!("{namespace}.{member}");
            if let Some(callee) = local_call_target(operations, &name, target)? {
                refs.push((callee, Table::Functions));
                locals.calls.insert(local.clone(), (name, callee.to_owned()));
            }
        }
    }
    let mut remaining = BTreeMap::new();
    let mut dependents = BTreeMap::<&str, Vec<&str>>::new();
    let mut ready = BTreeSet::new();
    // Exact constant pins and qualified calls have no symbolic local ID.
    // Drain ready declarations (including interface prerequisites) before
    // projecting any unified body. Keep explicit dependencies authoritative.
    #[derive(Eq, Ord, PartialEq, PartialOrd)]
    enum Stage { Constant, Declaration, Interface, Prototype, Body }
    let unified = package.is_unified_profile();
    // A required interface can supply just a signature hash. Its exact
    // prototype may come from any function here, even the caller itself.
    // Resolve declared signatures once, after their local prerequisites
    // and before the first body that might consume them.
    let prepare_signatures = unified && operations.iter().any(|operation| matches!(
        operation, Operation::PutInterface { function_signature_hash: Some(_), .. }
    ));
    let mut signatures = BTreeMap::new();
    let priority = |id: &str| match (unified, locals.kinds[id]) {
        (true, Table::Constants) => Stage::Constant,
        // A checked callback names its contract by digest even when the
        // same batch declares it under a lexically later local ID.
        (true, Table::Interfaces) => Stage::Interface,
        (true, Table::Functions) if prepare_signatures => Stage::Prototype,
        (true, Table::Functions) => Stage::Body,
        _ => Stage::Declaration,
    };
    for (&id, (_, refs)) in &pending {
        remaining.insert(id, refs.len());
        if refs.is_empty() {
            ready.insert((priority(id), id));
        }
        for (dependency, table) in refs {
            if locals.kinds.get(*dependency) != Some(table) {
                return Err(missing(format!(
                    "local {dependency} does not identify a {}",
                    table.table()
                )));
            }
            dependents.entry(dependency).or_default().push(id);
        }
    }
    // A braced direct call already holds the callee's final ImplHash.
    // Delay the caller until the batch creates those exact rows. When no
    // producer remains, use normal admission to diagnose an absent pin.
    let mut deferred = BTreeSet::<&str>::new();
    let mut by_pin = BTreeMap::<String, Vec<&str>>::new();
    while let Some((stage, id)) = ready.pop_first().or_else(|| deferred.first().map(|&id| (Stage::Body, id))) {
        let operation = pending[id].0;
        if stage == Stage::Prototype {
            let Operation::PutFunction { signature, arch, os, .. } = operation else {
                unreachable!("only functions need a separate prototype");
            };
            let parsed = implementation_signature(package, signature, (arch, os), &locals, &catalog)?;
            package.stage_function_signature(&parsed.typed).map_err(crate::validation)?;
            signatures.insert(id, parsed);
            ready.insert((Stage::Body, id));
            continue;
        }
        // A woken caller already registered all of its pins on the first pass.
        if unified && !deferred.remove(id) && pending.len() > 1 {
            let pins = unstaged_direct_pins(package, operation);
            if !pins.is_empty() {
                remaining.insert(id, pins.len());
                deferred.insert(id);
                for pin in pins {
                    by_pin.entry(pin).or_default().push(id);
                }
                continue;
            }
        }
        pending.remove(id);
        let identity = put(
            owner, package, baseline, operation, &locals, &catalog, signatures.remove(id), providers, dependencies,
        )?;
        let mut released = dependents.remove(id).unwrap_or_default();
        if locals.kinds[id] == Table::Functions {
            if let Some(callers) = by_pin.remove(&identity) {
                released.extend(callers.into_iter().filter(|caller| deferred.contains(caller)));
            }
        }
        locals.identities.insert(id.to_owned(), identity);
        for dependent in released {
            let count = remaining
                .get_mut(dependent)
                .expect("known local dependency");
            *count -= 1;
            if *count == 0 {
                let stage = if deferred.contains(dependent) { Stage::Body } else { priority(dependent) };
                ready.insert((stage, dependent));
            }
        }
    }
    if !pending.is_empty() {
        return Err(conflict(format!(
            "cyclic local identities: {}",
            pending.keys().copied().collect::<Vec<_>>().join(", ")
        )));
    }
    // An interface can refer by hash to a signature staged by a function
    // in this batch. Shared prototypes get their concrete types at binding.
    if unified {
        for (id, kind) in &locals.kinds {
            if *kind == Table::Interfaces {
                let interface = row(package, Table::Interfaces, &locals.identities[id])?;
                let public = string(interface, "public_contract_hash")?;
                function_case_input::check_prototype(package, public, || {
                    package.function_signature(interface).map_err(crate::validation)
                })?;
            }
        }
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
            Table::Imports => function["canonical_body"]["foreign"]["import_hash"].as_str() == Some(hash),
            _ => false,
        };
        let pin = match table {
            Table::Contracts => Some("required_contract_hash"),
            Table::Functions => Some("callee_impl_hash"),
            _ => None,
        };
        let mut found_in_ir = false;
        if let Some(pin) = pin {
            // Use the same profile-specific body view as obligation derivation.
            let body = if super::unified_source::is_unified_row(package, function) {
                std::borrow::Cow::Owned(super::unified_source::reference_ir(package, function)?)
            } else {
                scalar_source::obligation_body(package, function)?
            };
            references_in_ir(&body, pin, &mut |value| {
                found_in_ir |= value.as_str() == Some(hash);
            });
        }
        if found || found_in_ir {
            references.insert(format!("functions/{id}"));
        }
    }
    if table == Table::Contracts {
        for (id, structure) in &package.tables["structures"] {
            if structure["contract_hash"] == hash {
                references.insert(format!("structures/{id}"));
            }
        }
        for (id, interface) in &package.tables["interfaces"] {
            if interface["public_contract_hash"].as_str() == Some(hash) {
                references.insert(format!("interfaces/{id}"));
            }
        }
    }
    if table == Table::Interfaces {
        for (key, row) in &package.tables["exports"] {
            if row["interface_hash"] == hash {
                references.insert(format!("exports/{key}"));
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
            // Use the same profile-specific body view as obligation derivation.
            let body = if super::unified_source::is_unified_row(graph, function) {
                std::borrow::Cow::Owned(super::unified_source::reference_ir(graph, function)?)
            } else {
                scalar_source::obligation_body(graph, function)?
            };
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

#[cfg(test)]
pub(crate) fn apply<'a>(
    owner: &str,
    package: &mut Package,
    selection: &mut Selection,
    operations: Value,
    dependencies: impl FnOnce(&llmlang_spg::Manifest) -> Result<Vec<&'a llmlang_spg::Tables>>,
) -> Result<ChangeResult> {
    apply_with_provider_check(owner, package, selection, operations, dependencies, |_| Ok(BTreeMap::new()), |_, _| {
        Err(invalid("no builtin provider resolver"))
    }, None)
}

pub(super) fn apply_with_provider_check<'a>(
    owner: &str,
    package: &mut Package,
    selection: &mut Selection,
    operations: Value,
    dependencies: impl FnOnce(&llmlang_spg::Manifest) -> Result<Vec<&'a llmlang_spg::Tables>>,
    select_literals: impl FnOnce(&llmlang_spg::Rows) -> Result<ImportedLiterals<'a>>,
    mut check_builtin: impl FnMut(
        &llmlang_spg::unified_imports::Import,
        &llmlang_spg::canonical_ast::PackageCall,
    ) -> Result<super::obligations::ResolvedCall>,
    providers: Option<(&super::Server, &super::Program)>,
) -> Result<ChangeResult> {
    let operations: Vec<Operation> =
        serde_json::from_value(operations).map_err(|e| invalid(e.to_string()))?;
    if operations.is_empty() {
        return Err(invalid("a change set must contain at least one operation"));
    }
    let baseline = &*package;
    let mut candidate = baseline.clone();
    let mut selected = selection.clone();
    let exact = exact_layout_edition(&candidate);
    for operation in &operations {
        let layout_operation = matches!(operation, Operation::PutStructureLayout { .. }
            | Operation::PutStructureType { .. } | Operation::BindStructureType { .. });
        if !exact && layout_operation && !candidate.is_unified_profile() {
            return Err(invalid("exact layout operations require the exact layouts edition"));
        }
        if !exact && matches!(operation, Operation::BindStructureType { name, .. }
            if name.rsplit_once('.').map(|(module, _)| module) != Some(owner))
        {
            return Err(invalid("unified exact structure selection requires a local record"));
        }
        if exact && !layout_operation && !matches!(operation, Operation::PutStructure { .. } | Operation::PutStateContract { .. }
            | Operation::SetVersion { .. } | Operation::PinDependency { .. } | Operation::UnpinDependency { .. }
            | Operation::PutContract { .. } | Operation::PutFunction { .. } | Operation::PutInterface { .. }
            | Operation::PutExport { .. } | Operation::Bind { .. })
        {
            return Err(invalid("operation requires an unsupported exact-layout capability"));
        }
    }
    // Collect the candidate dependency selection before resolving structure
    // members. The unified IMPORTS rows apply in authored order here too:
    // declarations land before any body of the same change set is projected,
    // so a foreign declaration can reference an import declared in the same
    // change set, and a removal sees the candidate's own retained rows.
    for operation in &operations {
        match operation {
            Operation::PinDependency { name, version, expected_version } => {
                super::safe_name(name)?;
                super::safe_name(version)?;
                let pins = &mut candidate.manifest.dependencies;
                check_expected(pins.get(name), expected_version.as_ref(), "dependency pin")?;
                pins.insert(name.clone(), version.clone());
            }
            Operation::UnpinDependency { name, expected_version } => {
                let pins = &mut candidate.manifest.dependencies;
                check_expected(pins.get(name), Some(expected_version), "dependency pin")?;
                pins.remove(name);
            }
            Operation::PutImport(ImportPut::Unified { library, kind, version }) => {
                apply_unified_import(&mut candidate, library, kind, version.as_deref())?;
            }
            Operation::RemoveImport { library, kind } => {
                remove_unified_import(&mut candidate, library, kind)?;
            }
            _ => {}
        }
    }
    if exact {
        let linked = dependencies(&candidate.manifest)?;
        let locals = create_objects(owner, &mut candidate, baseline, &operations, &linked, BTreeMap::new(), providers)?;
        select_exact_structures(owner, &mut candidate, &mut selected, &locals, &operations, &linked)?;
        *package = candidate;
        *selection = selected;
        return Ok(ChangeResult {
            identities: locals.identities,
            affected_functions: Vec::new(),
            proposed_functions: Vec::new(),
        });
    }
    let named_structure_types = operations.iter().any(|op| matches!(op,
        Operation::PutFunction { signature, .. } if signature.contains("Structure<")
    ));
    if named_structure_types && !structure_edition(&candidate) {
        return Err(invalid("named structure types require the callable-effects edition"));
    }
    let named_structure_bodies = operations.iter().filter_map(|op| match op {
        Operation::PutFunction { canonical_body, .. } => canonical_body.as_str(),
        _ => None,
    }).try_fold(false, |found, source| {
        native_record::authored_names(source).map(|names| found || !names.is_empty())
    })?;
    if named_structure_bodies && !structure_edition(&candidate) {
        return Err(invalid("named record construction requires the callable-effects edition"));
    }
    let named_constants = operations.iter().try_fold(false, |found, operation| match operation {
        Operation::PutFunction { signature, canonical_body, .. } => Ok::<_, ServerError>(found
            || !authored_constant_names(signature).map_err(crate::validation)?.is_empty()
            || canonical_body.as_str().map(has_authored_constant).transpose()?.unwrap_or(false)),
        _ => Ok(found),
    })?;
    if !llmlang_spg::constant::supports(&candidate.manifest.language_version)
        && (named_constants || operations.iter().any(|operation| matches!(operation,
            Operation::PutConstant { .. } | Operation::PutEnum { .. }
        )))
    {
        return Err(invalid("constants require the SIMD or callable-effects edition"));
    }
    let dependencies = if named_structure_types || named_structure_bodies || named_constants || operations.iter().any(|op| matches!(op,
        Operation::PutStructure { .. } | Operation::PutStateContract { .. }
    )) {
        dependencies(&candidate.manifest)?
    } else {
        Vec::new()
    };
    // Resolve literal names from this change set's IMPORTS, independently
    // of the manifest-based structure catalog and before sorting local IDs.
    let literals = if candidate.is_unified_profile() && (named_constants || operations.iter().any(|op| {
        matches!(op, Operation::PutFunction { signature, canonical_body, .. }
            if canonical_body.as_str().is_some_and(|s| s.contains("Constant_"))
                && llmlang_spg::parse_function_signature(&candidate.manifest, signature)
                    .is_ok_and(|parsed| scalar_literal_scope(&parsed)))
    })) {
        select_literals(&candidate.tables["imports"])?
    } else {
        BTreeMap::new()
    };
    let locals = create_objects(owner, &mut candidate, baseline, &operations, &dependencies, literals, providers)
        .map_err(|error| {
            if error.verification.is_none() {
                if let Ok(Some(review)) = application_abi::diagnostic(owner, baseline, &operations, &mut check_builtin) {
                    return error.with_verification(review);
                }
            }
            error
        })?;
    let mut exports = exports(baseline)?;
    let mut structures = structure_selections(baseline)?;
    let mut removed = BTreeMap::new();
    let mut seeds = BTreeSet::new();
    let mut proposed_functions = Vec::new();
    let pins_only = operations.iter().all(|op| match op {
        Operation::PutImport(ImportPut::Unified { kind, version: Some(_), .. }) => kind == "native_package",
        Operation::PutStaticVariable { previous: Some(_), expected_hash: Some(_), .. } => true,
        _ => false,
    });
    for operation in operations {
        match operation {
            Operation::SetVersion {
                version,
                expected_version,
            } => {
                require_text(&version, "version")?;
                check_expected(
                    selected.binding_version.as_ref(),
                    expected_version.as_ref(),
                    "binding version",
                )?;
                selected.binding_version = Some(version);
            }
            Operation::PinDependency { .. } | Operation::UnpinDependency { .. } => {}
            // Both unified import operations apply in the dependency
            // selection loop above, before any body of the change set is
            // projected; the provider-shaped put_import is a creation with
            // a local ID.
            Operation::RemoveImport { .. } | Operation::PutImport(..) => {}
            Operation::PutExport { interface, declaration } => {
                let interface = locals.resolve(&interface, Table::Interfaces)?;
                row(&candidate, Table::Interfaces, &interface)?;
                let declaration = serde_json::to_value(declaration)?;
                llmlang_spg::CExport::from_value(&candidate.manifest, &declaration)
                    .map_err(crate::validation)?;
                let native_exports = candidate.tables.get_mut("exports").unwrap();
                native_exports.retain(|_, row| row["interface_hash"] != interface);
                native_exports.insert(
                    interface.clone(),
                    json!({"interface_hash": interface, "declaration": declaration}),
                );
            }
            Operation::RemoveExport { interface } => {
                let interface = locals.resolve(&interface, Table::Interfaces)?;
                let native_exports = candidate.tables.get_mut("exports").unwrap();
                let count = native_exports.len();
                native_exports.retain(|_, row| row["interface_hash"] != interface);
                if native_exports.len() == count {
                    return Err(missing(format!("no C export declaration for interface {interface}")));
                }
            }
            Operation::Bind {
                interface,
                implementation,
                arch,
                os,
                expected_implementation,
            } => {
                if !llmlang_spg::valid_function_target(&arch, &os) {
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
                if !llmlang_spg::valid_function_target(&arch, &os) {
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
            Operation::BindStructure { name, structure, expected_structure, arch, os } => {
                if !structure_edition(&candidate) {
                    return Err(invalid("structure selections require the callable-effects edition"));
                }
                if !llmlang_spg::valid_binding_target(&arch, &os) {
                    return Err(invalid("unregistered structure binding architecture or OS target"));
                }
                let key = (name, arch, os);
                check_expected(structures.get(&key), expected_structure.as_ref(), "structure selection")?;
                let structure = locals.resolve(&structure, Table::Structures)?;
                let declaration = &row(&candidate, Table::Structures, &structure)?["canonical_declaration"];
                if declaration["name"] != key.0 {
                    return Err(invalid("selected structure name does not match the declaration"));
                }
                if candidate.is_unified_profile() {
                    select_declaration(owner, &mut candidate, &key, Some(&structure))?;
                }
                structures.insert(key, structure);
            }
            Operation::UnbindStructure { name, expected_structure, arch, os } => {
                if !llmlang_spg::valid_binding_target(&arch, &os) {
                    return Err(invalid("unregistered structure binding architecture or OS target"));
                }
                let key = (name, arch, os);
                check_expected(structures.get(&key), Some(&expected_structure), "structure selection")?;
                if candidate.is_unified_profile() {
                    select_declaration(owner, &mut candidate, &key, None)?;
                }
                structures.remove(&key);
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
                match table {
                    Table::Structures | Table::StructureLayouts | Table::StructureTypes =>
                        return Err(invalid("retained structure declarations cannot be removed")),
                    Table::Constants => return Err(invalid("retained constant declarations cannot be removed")),
                    _ => {}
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
            Operation::PutFunction { id, previous, .. } => {
                if candidate.is_unified_profile() {
                    proposed_functions.push(locals.identities[&id].clone());
                }
                seeds.extend(previous);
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
            Operation::PutContract { .. }
            | Operation::PutStateContract { .. }
            | Operation::PutInterface { .. }
            | Operation::PutStructure { .. }
            | Operation::PutStaticVariable { .. }
            | Operation::PutConstant { .. }
            | Operation::PutEnum { .. }
            | Operation::PutStructureLayout { .. } | Operation::PutStructureType { .. } => {}
            Operation::BindStructureType { name, target_abi_profile, chosen_type, expected_type } => {
                let pin = locals.resolve(&chosen_type, Table::StructureTypes)?;
                stage_unified_structure_type(owner, &mut candidate, &name, &target_abi_profile, &pin,
                    expected_type.as_deref(), SelectionSource::ExplicitType)?;
                structures = structure_selections(&candidate)?;
            }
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
    // A repeated provider declaration belongs to the exact uses in the
    // remaining functions. Removing its last consumer also removes the copy.
    if candidate.is_unified_profile() && candidate.tables["constants"].values().any(|row| external_literal(owner, row)) {
        let used = used_literals(&candidate.tables["functions"])?;
        candidate.tables.get_mut("constants").unwrap().retain(|pin, row| {
            !external_literal(owner, row) || used.contains(pin)
        });
    }
    // A pin-only request can reassert a selection without changing any
    // input. Retain history only as lookup candidates, never as a report
    // for the new revision. validate_edit still derives the call rows.
    let unchanged_pins = pins_only && selected == *selection && candidate == *baseline;
    let clear_history = |package: &mut Package| {
        for table in ["verification_obligations", "verification_runs"] {
            package.tables.get_mut(table).expect("verification table").clear();
        }
    };
    if !unchanged_pins {
        clear_history(&mut candidate);
    }
    for implementation in &proposed_functions {
        // A checked remove_object can retire a repeated proposal in this batch.
        let Some(function) = candidate.tables["functions"].get(implementation) else {
            continue;
        };
        let ast = &function["canonical_body"];
        llmlang_spg::canonical_ast::syscall_adapter::check_admission(ast).map_err(crate::validation)?;
        let Some(reference) = super::dependent_syscall::scoped_requirement(ast)? else {
            continue;
        };
        let import = llmlang_spg::unified_imports::from_rows(&candidate.tables["imports"], false)
            .map_err(crate::validation)?.into_iter()
            .find(|import| import.kind == llmlang_spg::unified_imports::ImportType::NativePackage
                && import.library == reference.package_slot && import.version.is_some())
            .ok_or_else(|| invalid("dependent read/write requires an exact builtin version pin"))?;
        let edge = check_builtin(&import, &reference)?;
        let ordinary = llmlang_spg::semantic_identity::SemanticFunction::from_row(implementation, function)
            .map_err(crate::validation)?;
        if super::dependent_syscall::ordinary_review(&candidate, &ordinary, &edge)?.is_none() {
            let evidence = super::dependent_syscall::unreviewed_diagnostic(&candidate, function, &edge)?;
            return Err(crate::validation("ordinary scoped syscall call requires the reviewed builtin publication")
                .with_verification(json!({"dependent_syscall_abi": evidence})));
        }
    }
    write_selection(owner, &mut candidate, &selected, &exports, &structures)?;
    let affected_functions = affected_functions(baseline, &candidate, &seeds)?;
    materialize_imports(&mut candidate)?;
    if !candidate.is_unified_profile()
        && candidate.tables.get("imports").is_some_and(BTreeMap::is_empty)
    {
        // The unified profile carries the closed 17-table set (T-1): its
        // empty IMPORTS table stays, so the table layout never depends on
        // the authoring history.
        candidate.tables.remove("imports");
    }
    // Restamping and materialization must also preserve the entire value.
    if unchanged_pins && candidate != *baseline {
        clear_history(&mut candidate);
    }
    *package = candidate;
    *selection = selected;
    Ok(ChangeResult {
        identities: locals.identities,
        affected_functions,
        proposed_functions,
    })
}

// A declaration alone cannot choose among physical representations.
// Translate only an explicit, unique target type into a publication root.
fn select_declaration(
    owner: &str, package: &mut Package, key: &(String, String, String), revision: Option<&str>,
) -> Result<()> {
    let (name, arch, os) = key;
    if name.rsplit_once('.').map(|(module, _)| module) != Some(owner) {
        return Err(invalid("unified declaration selection requires a local record"));
    }
    let profile = TargetAbiProfile::for_native_target((arch, os)).map_err(crate::validation)?;
    let abi = serde_json::to_value(&profile)?;
    let current = package.tables["structure_bindings"].iter().find(|(_, row)| {
        row["structure_name"] == *name && row["target_abi_profile"] == abi
    }).map(|(key, row)| (key.clone(), row["type_hash"].clone()));
    let Some(revision) = revision else {
        let (key, _) = current.ok_or_else(|| missing("missing exact structure selection"))?;
        package.tables.get_mut("structure_bindings").unwrap().remove(&key);
        return Ok(());
    };
    let layouts = exact_layouts(package, &[])?;
    let mut choices = layouts.values().filter(|layout| {
        layout.declaration_hash() == revision && layout.target_abi_profile() == &profile
    }).map(|layout| layout.type_hash().map_err(crate::validation)).collect::<Result<Vec<_>>>()?;
    choices.retain(|pin| package.tables["structure_types"].contains_key(pin));
    let [pin] = choices.as_slice() else {
        return Err(invalid(format!("expected one exact registered layout type for {name}")));
    };
    stage_unified_structure_type(owner, package, name, &profile, pin,
        current.as_ref().and_then(|(_, ty)| ty.as_str()), SelectionSource::UniqueDeclaration)
}

// Declaration binding has already resolved an unambiguous registered layout.
// An explicit type can select among multiple encodings and needs its own admission.
enum SelectionSource {
    UniqueDeclaration,
    ExplicitType,
}

/// Stage an admitted local layout selection for the ordinary unified publication stamp.
fn stage_unified_structure_type(
    owner: &str, package: &mut Package, name: &str, profile: &TargetAbiProfile, pin: &str,
    expected: Option<&str>, source: SelectionSource,
) -> Result<()> {
    let selected = row(package, Table::StructureTypes, pin)?;
    let layout = row(package, Table::StructureLayouts, string(selected, "layout_hash")?)?;
    let record = string(layout, "struct_impl_hash")?;
    let declaration = &row(package, Table::Structures, record)?["canonical_declaration"];
    let target = serde_json::to_value(profile)?;
    if declaration["name"] != name || name.rsplit_once('.').map(|(module, _)| module) != Some(owner)
        || layout["target_abi_profile"] != target || selected["type_hash"] != pin
        || layout["layout_hash"] != selected["layout_hash"]
    {
        return Err(invalid("structure selection differs from its local declaration, type or target"));
    }
    let linux_sysv = profile.abi == llmlang_spg::LINUX_X86_64_C_ABI && profile.version == 1;
    let selection = match source {
        _ if !declaration["resource"].is_null() => {
            // A type selection establishes the representation. The associated
            // cleanup still needs its own checked binding at publication.
            let descriptor = super::native_resource::descriptor(
                package,
                record,
                profile.descriptor_profile().map_err(crate::validation)?,
            )?;
            let layouts = exact_layouts(package, &[])?;
            let checked = layouts
                .get(string(layout, "layout_hash")?)
                .ok_or_else(|| invalid("missing descriptor layout"))?;
            if checked.target_abi_profile() != profile
                || checked.declaration_hash() != record
                || checked.type_hash().map_err(crate::validation)? != pin
                || descriptor.fields.iter().any(|field| {
                    checked.field_byte_order(&field.name) != ByteOrder::Host
                        || checked.nested_layout_hash(&field.name).is_some()
                })
            {
                return Err(invalid(
                    "descriptor selection requires a flat host-order layout for its target ABI",
                ));
            }
            "resource type selection"
        }
        SelectionSource::ExplicitType => {
            checked_record_layout(record, declaration, layout, pin, profile)?;
            "local record type selection"
        }
        // Only local, data-only Apple arm64 representation metadata.
        // This does not authorize a mutation, cleanup or foreign call.
        _ if profile.abi == llmlang_spg::MACOS_AARCH64_C_ABI && profile.version == 1
            && declaration["cleanup"].is_null() && declaration["resource"].is_null()
            && declaration["variants"].is_null() => "local record type selection",
        _ if linux_sysv && declaration["resource"].is_null()
            && declaration["variants"].is_null() => "local record type selection",
        _ => return Err(invalid("unified exact structure selection requires an admitted local record")),
    };
    let rows = package.tables.get_mut("structure_bindings").expect("structure binding table");
    let current = rows.iter().find(|(_, row)| row["structure_name"] == name && row["target_abi_profile"] == target);
    let current_type = current.map(|(_, row)| string(row, "type_hash")).transpose()?;
    check_expected(current_type, expected, selection)?;
    if let Some(key) = current.map(|(key, _)| key.clone()) {
        rows.remove(&key);
    }
    rows.insert(profile.binding_key("", name).map_err(crate::validation)?,
        json!({"structure_name": name, "target_abi_profile": profile, "type_hash": pin}));
    Ok(())
}

/// Rebuild an ordinary scalar record from its declaration and authored field encodings.
/// Neither geometry nor the supplied declaration, layout and type hashes are trusted.
pub(super) fn checked_record_layout(
    record: &str, declaration: &Value, layout: &Value, pin: &str, profile: &TargetAbiProfile,
) -> Result<ExactLayout> {
    use llmlang_spg::structure::{CopyPolicy, Declaration, MemberType};
    let parsed: Declaration = serde_json::from_value(declaration.clone())?;
    if profile.abi != llmlang_spg::LINUX_X86_64_C_ABI || profile.version != 1
        || parsed.copy_policy != CopyPolicy::Copyable || !parsed.parents.is_empty()
        || parsed.variants.is_some() || parsed.contract_hash.is_some()
        || parsed.resource.is_some() || parsed.cleanup.is_some()
        || !parsed.fields.iter().all(|field| matches!(field.kind, MemberType::Scalar(_)))
    {
        return Err(invalid("ordinary record selection requires a copyable flat scalar Linux x86-64 layout"));
    }
    let canonical = exact_declaration_row(&parsed, |_| {
        Err(llmlang_spg::Error::Invalid("unexpected nested declaration in a scalar record".into()))
    }).map_err(crate::validation)?;
    if canonical["struct_impl_hash"] != record || canonical["canonical_declaration"] != *declaration {
        return Err(invalid("ordinary record declaration differs from its identity"));
    }
    let options = layout["layout_descriptor"].get("fields").cloned()
        .map(serde_json::from_value).transpose()?.unwrap_or_default();
    let expected = ExactLayout::derive_record(record, &parsed, profile.clone(), options, |_| None)
        .map_err(crate::validation)?;
    if expected.type_hash().map_err(crate::validation)? != pin || serde_json::to_value(&expected)? != *layout {
        return Err(invalid("ordinary record differs from its exact layout or selected type"));
    }
    Ok(expected)
}

fn returned_layout_size(ir: &Value) -> Option<&str> {
    let [statement] = ir.as_array()?.as_slice() else { return None; };
    let [tag, value] = statement.as_array()?.as_slice() else { return None; };
    if tag != "return" {
        return None;
    }
    value["exact_layout_size"].as_str()
}

/// Resolve a closed size query against the owning workspace's stamped selection.
fn prepare_local_layout_size(
    owner: &str, package: &Package, record: &str, parsed: &llmlang_spg::FunctionSignature,
    provided: &str, target: native::Target<'_>, ir: &Value,
) -> Result<(llmlang_spg::named_function_text::NamedFunctionText, llmlang_spg::canonical_ast::AstEnvelope)> {
    use llmlang_spg::canonical_ast::{ExactLayoutQuery, LayoutQueryKind, ScalarType, project_scalar_ir_with_references};
    use llmlang_spg::named_function_text::NamedFunctionText;
    if target != native::LINUX_X86_64
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? != "() -> U64"
    {
        return Err(invalid("ordinary layout size requires a Linux x86-64 () -> U64 function"));
    }
    check_exact_function_contract(package, provided)?;
    let stale = || invalid("layout size must use the selected local declaration");
    let declaration = &package.tables["structures"].get(record).ok_or_else(stale)?["canonical_declaration"];
    let name = string(declaration, "name")?;
    if name.rsplit_once('.').map(|(module, _)| module) != Some(owner) {
        return Err(stale());
    }
    let abi = TargetAbiProfile::for_native_target(target).map_err(crate::validation)?;
    let abi_row = serde_json::to_value(&abi)?;
    let mut selections = package.tables["structure_bindings"].iter().filter(|(_, selection)| {
        selection["structure_name"] == name && selection["target_abi_profile"] == abi_row
    });
    let (key, selection) = selections.next().ok_or_else(|| invalid("missing selected local record layout size"))?;
    let version = string(selection, "version_hash")?;
    if selections.next().is_some() || !package.tables["versions"].contains_key(version)
        || *key != abi.binding_key(version, name).map_err(crate::validation)?
    {
        return Err(invalid("ambiguous or unstamped local record selection"));
    }
    let pin = string(selection, "type_hash")?;
    let selected_type = row(package, Table::StructureTypes, pin)?;
    let layout = row(package, Table::StructureLayouts, string(selected_type, "layout_hash")?)?;
    if layout["struct_impl_hash"] != record || selected_type["type_hash"] != pin
        || layout["layout_hash"] != selected_type["layout_hash"]
    {
        return Err(stale());
    }
    checked_record_layout(record, declaration, layout, pin, &abi)?;
    let reference = ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: pin.into() };
    let catalog = BTreeMap::from([(record.into(), reference.clone())]);
    let projected = project_scalar_ir_with_references(
        &[], ScalarType::U64, ir, &BTreeMap::new(), &BTreeMap::new(), &catalog,
    ).map_err(crate::validation)?;
    let (text, replay) = NamedFunctionText::from_layout_size(parsed, record, reference).map_err(crate::validation)?;
    if replay.body != projected {
        return Err(invalid("named layout size differs from the typed source projection"));
    }
    Ok((text, replay))
}

fn select_exact_structures(
    owner: &str,
    package: &mut Package, selection: &mut Selection, locals: &Locals, operations: &[Operation],
    dependencies: &[&llmlang_spg::Tables],
) -> Result<()> {
    let mut bindings = BTreeMap::new();
    let mut function_bindings = exports(package)?;
    for row in package.tables["structure_bindings"].values() {
        let name = string(row, "structure_name")?.to_owned();
        let profile: TargetAbiProfile = serde_json::from_value(row["target_abi_profile"].clone())?;
        bindings.insert((name, profile), string(row, "type_hash")?.to_owned());
    }
    for operation in operations {
        match operation {
            Operation::SetVersion { version, expected_version } => {
                super::safe_name(version)?;
                check_expected(selection.binding_version.as_ref(), expected_version.as_ref(), "binding version")?;
                selection.binding_version = Some(version.clone());
            }
            Operation::BindStructureType { name, target_abi_profile, chosen_type, expected_type } => {
                let key = (name.clone(), target_abi_profile.clone());
                check_expected(bindings.get(&key), expected_type.as_ref(), "structure type selection")?;
                let pin = locals.resolve(chosen_type, Table::StructureTypes)?;
                exact_row(package, dependencies, Table::StructureTypes, &pin)?;
                bindings.insert(key, pin);
            }
            Operation::PutExport { interface, declaration } => {
                let interface = locals.resolve(interface, Table::Interfaces)?;
                row(package, Table::Interfaces, &interface)?;
                let declaration = serde_json::to_value(declaration)?;
                llmlang_spg::CExport::from_value(&package.manifest, &declaration)
                    .map_err(crate::validation)?;
                let native_exports = package.tables.get_mut("exports").unwrap();
                native_exports.retain(|_, row| row["interface_hash"] != interface);
                native_exports.insert(
                    interface.clone(),
                    json!({"interface_hash": interface, "declaration": declaration}),
                );
            }
            Operation::Bind { interface, implementation, arch, os, expected_implementation } => {
                if (arch.as_str(), os.as_str()) != native::LINUX_X86_64 {
                    return Err(invalid("exact-layout function bindings require Linux x86-64"));
                }
                let interface = locals.resolve(interface, Table::Interfaces)?;
                let implementation = locals.resolve(implementation, Table::Functions)?;
                row(package, Table::Functions, &implementation)?;
                let name = string(row(package, Table::Interfaces, &interface)?, "name")?;
                let key = (name.into(), arch.clone(), os.clone());
                check_expected(function_bindings.get(&key).map(|(_, pin)| pin),
                               expected_implementation.as_ref(), "function binding")?;
                function_bindings.insert(key, (interface, implementation));
            }
            _ => {}
        }
    }
    let Some(version) = &selection.binding_version else {
        if !bindings.is_empty() {
            return Err(invalid("select a version before binding a type"));
        }
        return write_selection(owner, package, selection, &function_bindings, &BTreeMap::new());
    };
    let version_hash = version_identity(version)?;
    let rows = package.tables.get_mut("structure_bindings").unwrap();
    rows.clear();
    for ((name, target), selected) in bindings {
        let key = target.binding_key(&version_hash, &name).map_err(crate::validation)?;
        rows.insert(key, json!({
            "version_hash": version_hash, "structure_name": name,
            "target_abi_profile": target, "type_hash": selected,
        }));
    }
    write_selection(owner, package, selection, &function_bindings, &BTreeMap::new())
}

/// Check the exact function contract and its complete rule membership without
/// depending on the publication profile. The package must be the authorized
/// owning snapshot, not an arbitrary union of rule rows from providers.
///
/// This is the production admission gate for exact function contracts: the
/// `PutContract` authoring path runs it before merging staged metadata and
/// after staging rows, so missing or altered rules and rows owned by another
/// contract fail the change set atomically.
pub(super) fn check_exact_function_contract(package: &Package, identity: &str) -> Result<()> {
    require_hash(identity, "contract identity")?;
    let contract = package.tables["contracts"].get(identity)
        .ok_or_else(|| missing(format!("missing function contract {identity}")))?;
    if string(contract, "contract_hash")? != identity
        || contract["contract_kind"] != "function" || !contract["state_signature"].is_null()
    {
        return Err(invalid("expected exact function contract"));
    }
    let mut rules = BTreeSet::new();
    let prefix = format!("{identity}:");
    for (key, row) in &package.tables["contract_rules"] {
        if !key.starts_with(&prefix) && row["contract_hash"].as_str() != Some(identity) {
            continue;
        }
        let rule_hash = string(row, "rule_hash")?;
        if string(row, "contract_hash")? != identity || key != &format!("{identity}:{rule_hash}") {
            return Err(invalid(format!("invalid rule membership {key}")));
        }
        let mut body = row.clone();
        let fields = body.as_object_mut().ok_or_else(|| invalid("expected contract rule object"))?;
        fields.remove("contract_hash");
        fields.remove("rule_hash");
        let rule: Rule = serde_json::from_value(body)
            .map_err(|error| invalid(format!("invalid contract rule: {error}")))?;
        if rule_identity(&canonical_rule(&rule, true)?)? != rule_hash {
            return Err(invalid(format!("invalid rule identity {key}")));
        }
        rules.insert(rule_hash.to_owned());
    }
    if let Some(rows) = function_case_input::case_rules(package, identity) {
        function_case_input::check_set(package, &rows)?;
    }
    if contract_identity(&package.manifest, "function", &Value::Null, rules.iter())? != identity {
        return Err(invalid(format!("invalid contract identity {identity}")));
    }
    Ok(())
}

/// Map a server admission failure into the library error domain without
/// losing its diagnostic message.
fn admission_error(error: ServerError) -> llmlang_spg::Error {
    llmlang_spg::Error::Invalid(error.to_string())
}

/// Production admission callback for the exact direct-call catalog
/// ([`llmlang_spg::canonical_ast::build_exact_scalar_call_catalog`]).
///
/// Contract: `authorized` is the explicit authorized snapshot input
/// obligation; the returned callback receives the required contract hash and
/// returns `Ok` only when that exact snapshot owns the contract and its
/// complete rule membership re-derives the contract identity
/// ([`check_exact_function_contract`]). Errors: a contract missing from the
/// authorized snapshot, altered rules, incomplete membership and stale rule
/// rows owned by another contract all fail closed. Authorization of the
/// builder's implementation and signature row inputs remains a separate
/// builder-input obligation.
pub(super) fn exact_direct_contract_admission<'a>(
    authorized: &'a Package,
) -> impl FnMut(&str) -> llmlang_spg::Result<()> + 'a {
    move |required| check_exact_function_contract(authorized, required).map_err(admission_error)
}

/// Production admission callback for the exact retained package requirement
/// catalog ([`llmlang_spg::canonical_ast::build_exact_scalar_package_catalog`]).
///
/// Contract: `authorized` is the explicit authorized snapshot input
/// obligation; the returned callback receives one retained requirement and
/// returns `Ok` only when that exact snapshot owns the required interface row
/// and the exact signature row and commits their association. A unified row
/// commits the prototype directly and its public contract must be complete.
/// The historical identity commits only to the qualified name and public contract,
/// so the callback additionally requires an admitted implementation row in
/// the snapshot whose recomputed server identity commits to exactly this
/// signature identity with the interface's public contract as its provided
/// contract. Errors: interface or signature rows absent from the authorized
/// snapshot, signature content that no longer matches its identity, an
/// uncommitted signature/contract association and implementation rows whose
/// identity no longer validates all fail closed. Foreign implementations
/// cannot establish a retained scalar requirement association. Provider
/// refinement and resolved receipts remain separate obligations.
pub(super) fn exact_package_requirement_admission<'a>(
    authorized: &'a Package,
) -> impl FnMut(&llmlang_spg::canonical_ast::PackageCall) -> llmlang_spg::Result<()> + 'a {
    move |reference| {
        let mut expected = json!({
            "interface_hash": reference.required_interface_hash,
            "name": reference.qualified_interface,
            "public_contract_hash": reference.required_contract_hash,
        });
        if authorized.is_unified_profile() {
            expected["function_signature_hash"] = json!(reference.function_signature_hash);
            llmlang_spg::semantic_identity::UnifiedInterface::from_row(
                &reference.required_interface_hash, &expected,
            )?;
        }
        if authorized.tables["interfaces"].get(&reference.required_interface_hash) != Some(&expected) {
            return Err(llmlang_spg::Error::Invalid(format!(
                "required interface {} is not owned by the authorized snapshot",
                reference.required_interface_hash)));
        }
        let signature_row = authorized.tables["function_signatures"]
            .get(&reference.function_signature_hash)
            .ok_or_else(|| llmlang_spg::Error::Invalid(format!(
                "required signature row {} is not owned by the authorized snapshot",
                reference.function_signature_hash)))?;
        if signature_row["function_signature_hash"] != json!(reference.function_signature_hash) {
            return Err(llmlang_spg::Error::Invalid("signature row key mismatch".into()));
        }
        let text = signature_row["function_signature_content"].as_str().ok_or_else(|| {
            llmlang_spg::Error::Invalid("missing signature content".into())
        })?;
        let signature = llmlang_spg::resolve_function_signature(
            &authorized.manifest, &reference.function_signature_hash, text,
        ).map_err(|error| llmlang_spg::Error::Invalid(error.to_string()))?;
        if authorized.is_unified_profile() {
            check_exact_function_contract(authorized, &reference.required_contract_hash)
                .map_err(admission_error)?;
            return function_case_input::check_prototype(authorized, &reference.required_contract_hash, || Ok(signature))
                .map_err(admission_error);
        }
        // The historical interface identity does not commit to a signature, so require an
        // admitted implementation row whose recomputed identity commits to
        // exactly this signature with the interface's public contract.
        let mut admitted = false;
        for (key, row) in &authorized.tables["functions"] {
            if row["function_signature_hash"].as_str() != Some(reference.function_signature_hash.as_str())
                || row["provided_contract_hash"].as_str() != Some(reference.required_contract_hash.as_str())
            {
                continue;
            }
            let signature = authorized.function_signature(row)?;
            let arch = string(row, "arch").map_err(admission_error)?;
            let os = string(row, "os").map_err(admission_error)?;
            let identity = function_identity(
                &signature.typed, &row["canonical_body"], &reference.required_contract_hash,
                (arch, os),
            ).map_err(admission_error)?;
            if identity != *key {
                return Err(llmlang_spg::Error::Invalid(format!("invalid implementation identity {key}")));
            }
            admitted = true;
        }
        if !admitted {
            return Err(llmlang_spg::Error::Invalid(format!(
                "exact signature/contract association for interface {} is not admitted by the authorized snapshot",
                reference.qualified_interface)));
        }
        Ok(())
    }
}

/// Recompute the identities of contracts, rules and interfaces before
/// processing any publication stamp, including during offline conversion.
pub(super) fn check_definition_identities(package: &Package) -> Result<()> {
    let state_declarations = llmlang_spg::state_contract::supports_declarations(&package.manifest.language_version);
    let mut rules = BTreeMap::<String, BTreeSet<String>>::new();
    for (key, row) in &package.tables["contract_rules"] {
        let contract = string(row, "contract_hash")?;
        if state_declarations && package.tables["contracts"].get(contract)
            .is_some_and(|row| matches!(row["contract_kind"].as_str(), Some("structure" | "domain")))
        {
            // The graph resolves state types and checks the edition-specific identities.
            continue;
        }
        let identity = string(row, "rule_hash")?;
        let mut body = row.clone();
        let fields = body.as_object_mut().expect("rule row");
        fields.remove("contract_hash");
        fields.remove("rule_hash");
        let rule = serde_json::from_value(body)
            .map_err(|error| invalid(format!("invalid contract rule: {error}")))?;
        if rule_identity(&canonical_rule(&rule, true)?)? != identity
            || key != &format!("{contract}:{identity}")
        {
            return Err(invalid(format!("invalid rule identity {key}")));
        }
        rules
            .entry(contract.into())
            .or_default()
            .insert(identity.into());
    }
    for (key, row) in &package.tables["contracts"] {
        if state_declarations && matches!(row["contract_kind"].as_str(), Some("structure" | "domain")) {
            continue;
        }
        if let Some(rows) = function_case_input::case_rules(package, key) {
            if row["contract_kind"] != "function" {
                return Err(invalid("function_case requires a function contract"));
            }
            function_case_input::check_set(package, &rows)?;
        }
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
    if package.tables["contract_rules"].values().any(|row| row["kind"] == "function_case") {
        function_case_input::check_stored_uses(package)?;
    }
    for (key, row) in &package.tables["interfaces"] {
        if package.is_unified_profile() {
            llmlang_spg::semantic_identity::UnifiedInterface::from_row(key, row)
                .map_err(crate::validation)?;
            continue;
        }
        if string(row, "interface_hash")? != key
            || interface_identity(string(row, "name")?, string(row, "public_contract_hash")?)?
                != *key
        {
            return Err(invalid(format!("invalid interface identity {key}")));
        }
    }
    Ok(())
}

pub(crate) fn check_identities(owner: &str, package: &Package, selection: &Selection) -> Result<()> {
    for row in package.tables["functions"].values() {
        if super::startup_frame::ordinary_output::covers(row) || super::startup_frame::project_helper::covers(row) {
            super::startup_frame::check_dispatch_owner(package, owner, row)?;
        }
        if super::startup_frame::ordinary_launcher::covers(row) {
            super::startup_frame::ordinary_launcher::check_owner(package, owner, row)?;
        }
    }
    check_definition_identities(package)?;
    if exact_layout_edition(package) {
        let Some(version) = selection.binding_version.as_deref() else {
            return if package.tables["versions"].is_empty() && package.tables["structure_bindings"].is_empty() {
                Ok(())
            } else {
                Err(invalid("binding version is required"))
            };
        };
        let version_hash = version_identity(version)?;
        let binding_hash = binding_identity(package, &version_hash)?;
        let expected = json!({"version_hash": version_hash, "version": version, "binding_hash": binding_hash});
        if package.tables["versions"].len() != 1
            || package.tables["versions"].get(&version_hash) != Some(&expected)
        {
            return Err(invalid("invalid identities in versions"));
        }
        return Ok(());
    }
    if package.is_unified_profile() {
        check_retained_literals(owner, &package.tables)?;
        checked_callback::check_requirements(package)?;
        // The unified publication carries no version label and no
        // binding_hash; the stamped tables must equal the publication
        // closure of the candidate's own rows (U-VER-5, U-VER-6). The
        // stamp is the same implementation the authoring path runs, so
        // re-deriving it over the current candidate must reproduce the
        // stored VERSIONS, BINDINGS, STRUCTURE_BINDINGS and EXPORTS rows
        // byte for byte, and a candidate whose VersionHash no longer
        // matches its stamped rows fails closed.
        let bindings = package.tables["bindings"].values()
            .map(|row| Ok((
                string(row, "interface_hash")?.to_owned(),
                string(row, "arch")?.to_owned(),
                string(row, "os")?.to_owned(),
                string(row, "impl_hash")?.to_owned(),
            )))
            .collect::<Result<Vec<_>>>()?;
        let mut stamped = package.clone();
        stamp_unified_selection(owner, &mut stamped, selection.entry_point.as_deref(), bindings)?;
        for table in ["versions", "bindings", "structure_bindings", "exports"] {
            if stamped.tables[table] != package.tables[table] {
                return Err(invalid(format!("invalid identities in {table}")));
            }
        }
        return Ok(());
    }
    let exports = exports(package)?;
    let structures = structure_selections(package)?;
    let mut candidate = package.clone();
    write_selection(owner, &mut candidate, selection, &exports, &structures)?;
    for table in ["versions", "bindings", "structure_bindings", "exports"] {
        if candidate.tables[table] != package.tables[table] {
            return Err(invalid(format!("invalid identities in {table}")));
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod initializer_fixture {
    use super::*;

    pub fn declarations() -> Vec<Value> {
        vec![
            json!({"op":"put_contract","id":"empty","rules":[]}),
            json!({"op":"put_structure_layout","id":"layout","structure":{"local":"state"},
                "target_abi_profile":{"abi":"linux-x86_64-sysv","version":1},"fields":[]}),
            json!({"op":"put_structure_type","id":"type","layout":{"local":"layout"}}),
        ]
    }

    pub fn constructor(pin: &str, fields: &str, contract: &str) -> Value {
        json!({"op":"put_function","id":"init","arch":"x86_64","os":"linux",
            "signature":format!(r#"() -> {{"struct_impl_hash":"{pin}"}}"#),
            "provided_contract":contract,
            "canonical_body":format!("{{ return Record_{pin} {{ {fields} }}; }}")})
    }

    pub fn call(implementation: &str, contract: &str) -> String {
        format!(r#"call("{implementation}", "{contract}")"#)
    }

    pub fn slot(pin: &str, implementation: &str, contract: &str) -> Value {
        json!({"op":"put_static_variable","id":"slot","name":"counter","structure":pin,
            "canonical_initializer":call(implementation,contract)})
    }

    pub fn stage(owner: &str, package: &mut Package, structure: &str, fields: &str) -> String {
        let mut selection = Selection::default();
        let mut declarations = declarations();
        declarations[1]["structure"] = json!(structure);
        let ids = apply(owner,package,&mut selection,json!(declarations), |_| Ok(vec![])).unwrap().identities;
        let f = apply(owner,package,&mut selection,json!([constructor(structure, fields, &ids["empty"])]),
            |_| Ok(vec![])).unwrap();
        call(&f.identities["init"], &ids["empty"])
    }
}

#[cfg(test)]
mod scalar_premise;

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::Manifest;

    fn unified_package() -> Package {
        Package::empty(Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        })
        .as_unified_profile()
        .unwrap()
    }

    fn historical_package() -> Package {
        Package::empty(Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        })
    }

    fn apply_imports(package: &mut Package, operations: Value) -> Result<ChangeResult> {
        let mut selection = Selection::default();
        apply("test", package, &mut selection, operations, |_| Ok(Vec::new()))
    }

    #[test]
    fn function_case_authoring_checks_membership_profile_and_each_use() {
        let case = json!({"kind":"function_case","predicate":{"args":[255],"expect":{"ok":true}}});
        let contract = json!({"op":"put_contract","id":"cases","rules":[case]});
        assert!(apply_imports(&mut historical_package(), json!([contract])).is_err());
        let mut package = unified_package();
        let public = json!({"op":"put_interface","id":"api","name":"example.run",
            "public_contract":{"local":"cases"},"signature":"(x: U8) -> Bool"});
        let mut other = case.clone();
        other["predicate"]["expect"] = json!({"ok":false});
        for rules in [
            json!([case, other]),
            json!([{"kind":"function_case","predicate":{"args":[],"expect":{"error":"Missing"}}}]),
            json!([{"kind":"function_case","predicate":{"args":[255],"expect":{"ok":true,"error":"E"}}}]),
            json!([{"kind":"function_case","predicate":{"args":[255],"expect":{"ok":true}},"error_label":"E"}]),
        ] {
            let before = package.tables.clone();
            assert!(apply_imports(&mut package, json!([{"op":"put_contract","id":"cases","rules":rules}])).is_err());
            assert_eq!(package.tables, before);
        }
        let mut invalid_use = public.clone();
        invalid_use["signature"] = json!("(x: I8) -> Bool");
        let err = apply_imports(&mut package, json!([contract, invalid_use])).unwrap_err();
        assert!(err.message.contains("function_case"), "{err}");
        assert!(package.tables["contracts"].is_empty());
        apply_imports(&mut package, json!([contract, public])).unwrap();
        let row = package.tables["contract_rules"].values().next().unwrap();
        assert_eq!(row["predicate"], case["predicate"]);
        assert_eq!(row["rule_hash"], rule_identity(&case).unwrap());
    }

    #[test]
    fn function_case_required_use_checks_callee_signature_not_caller() {
        let mut package = unified_package();
        let ids = apply_imports(&mut package, json!([
            {"op":"put_contract", "id":"plain", "rules":[]},
            {"op":"put_contract", "id":"required", "rules":[
                {"kind":"function_case","predicate":{"args":[255],"expect":{"ok":true}}}
            ]}
        ])).unwrap().identities;
        for (name, ty) in [("caller", "U8"), ("callee", "I8")] {
            let signature = package.stage_function_signature(&json!({
                "parameters":[{"name":"x","type":ty}],"result":"Bool"
            })).unwrap();
            package.tables.get_mut("functions").unwrap().insert(name.into(), json!({
                "function_signature_hash":signature, "provided_contract_hash":ids["plain"]
            }));
        }
        let mut edge = json!({"kind":"call_compatibility", "caller_impl_hash":"caller",
            "callee_impl_hash":"callee", "caller_required_contract_hash":ids["required"]});
        package.tables.get_mut("verification_obligations").unwrap().insert("edge".into(), edge.clone());
        assert!(function_case_input::check_stored_uses(&package).is_err());
        edge["callee_impl_hash"] = json!("caller");
        edge["caller_impl_hash"] = json!("callee");
        package.tables.get_mut("verification_obligations").unwrap().insert("edge".into(), edge);
        function_case_input::check_stored_uses(&package).unwrap();
    }

    #[test]
    fn imported_arguments_resolve_direct_results_before_shadowing() -> Result<()> {
        let mut package = unified_package();
        let ids = apply_imports(&mut package, json!([
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_import","library":"prov","type":"native_package"},
            {"op":"put_interface","id":"api","name":"prov.id",
             "signature":"(x: I32) -> I32","public_contract":{"local":"plain"}},
            {"op":"put_function","id":"helper","signature":"() -> I32",
             "canonical_body":"{ return 7i32; }","provided_contract":{"local":"plain"}}
        ]))?.identities;
        let call = format!(r#"call("{}", "{}")"#, ids["helper"], ids["plain"]);
        let mut stage = |source: String| apply_imports(&mut package, json!([{
            "op":"put_function","id":"caller","signature":"(x: I64) -> I32",
            "canonical_body":source,"provided_contract":ids["plain"]
        }])).map(|result| result.identities["caller"].clone());
        let local = stage(format!("{{ let a = {call}; return prov::id(a); }}"))?;
        let shadow = stage(format!("{{ let x = {call}; return prov::id(x); }}"))?;
        stage(format!("{{ return prov::id({call}); }}"))?;
        assert!(stage("{ return prov::id(x); }".into()).is_err());
        assert_ne!(local, shadow);
        let functions = &package.tables["functions"];
        assert_eq!(functions[&local]["body_hash"], functions[&shadow]["body_hash"]);
        Ok(())
    }

    #[test]
    fn descriptor_selection_checks_owner_slot_profile_and_host_order() -> Result<()> {
        let linux = "linux_file_descriptor";
        let darwin = "darwin_file_descriptor";
        check_descriptor_selection(llmlang_spg::LINUX_X86_64_C_ABI, linux, darwin)?;
        check_descriptor_selection(llmlang_spg::MACOS_AARCH64_C_ABI, darwin, linux)
    }

    fn check_descriptor_selection(target: &str, profile: &str, wrong_profile: &str) -> Result<()> {
        let mut package = unified_package();
        let mut selection = Selection::default();
        let abi = json!({"abi": target, "version": 1});
        let owner = "channels";
        let name = "channels.Endpoint";
        let declared = apply(
            owner,
            &mut package,
            &mut selection,
            json!([
                {"op":"put_structure","id":"record","name":name,"parents":[],"copy_policy":"forbidden",
                 "resource":{"field":"handle","profile":profile},"cleanup":"retire",
                 "fields":[{"name":"sequence","type":"U16"},{"name":"handle","type":"I32"}]},
                {"op":"put_structure_layout","id":"host","structure":{"local":"record"},
                 "target_abi_profile":abi,"fields":[]},
                {"op":"put_structure_type","id":"descriptor","layout":{"local":"host"}},
                {"op":"put_structure_layout","id":"network","structure":{"local":"record"},
                 "target_abi_profile":abi,"fields":[{"name":"sequence","options":[{"byte_order":"net"}]}]},
                {"op":"put_structure_type","id":"encoded","layout":{"local":"network"}},
            ]),
            |_| Ok(Vec::new()),
        )?;
        let record = &declared.identities["record"];
        let operand = json!({"struct_impl_hash":record});
        if target == llmlang_spg::LINUX_X86_64_C_ABI {
            assert!(owns_descriptor(&package, owner, &operand)?);
        }
        assert!(!owns_descriptor(&package, "consumer", &operand)?);
        let bind = |package: &mut Package, selection: &mut Selection, module: &str, id: &str| {
            apply(
                module,
                package,
                selection,
                json!([{
                    "op":"bind_structure_type", "name":name, "target_abi_profile":abi,
                    "chosen_type":declared.identities[id], "expected_type":null,
                }]),
                |_| Ok(Vec::new()),
            )
        };
        let before = package.tables.clone();
        assert!(bind(&mut package, &mut selection, "consumer", "descriptor").is_err());
        assert!(bind(&mut package, &mut selection, owner, "encoded").is_err());
        assert_eq!(package.tables, before);
        for (key, value) in [("profile", wrong_profile), ("field", "sequence")] {
            let mut forged = package.clone();
            forged
                .tables
                .get_mut("structures")
                .unwrap()
                .get_mut(record)
                .unwrap()["canonical_declaration"]["resource"][key] = json!(value);
            if target == llmlang_spg::LINUX_X86_64_C_ABI {
                assert!(owns_descriptor(&forged, owner, &operand).is_err());
            }
            assert!(bind(&mut forged, &mut selection, owner, "descriptor").is_err());
        }
        bind(&mut package, &mut selection, owner, "descriptor")?;
        let binding = package.tables["structure_bindings"]
            .values()
            .next()
            .unwrap();
        assert_eq!(binding["type_hash"], declared.identities["descriptor"]);
        Ok(())
    }

    #[test]
    fn ordinary_layout_size_authoring_retains_the_selected_type() -> Result<()> {
        const OWNER: &str = "frames";
        const NAME: &str = "frames.Header";
        let abi = json!({"abi": llmlang_spg::LINUX_X86_64_C_ABI, "version": 1});
        let mut package = unified_package();
        let mut selection = Selection::default();
        let update = |package: &mut Package, selection: &mut Selection, ops| {
            apply(OWNER, package, selection, ops, |_| Ok(Vec::new()))
        };
        let fields = [("flags", "U8"), ("length", "U32")]
            .map(|(name, ty)| json!({"name": name, "type": ty}));
        let declaration = update(&mut package, &mut selection, json!([
            {"op": "put_structure", "id": "record", "name": NAME, "fields": fields,
             "parents": [], "copy_policy": "copyable"},
            {"op": "put_contract", "id": "size_contract",
             "rules": [{"kind": "ensures", "predicate": "result == 8"}]},
        ]))?;
        let record = &declaration.identities["record"];
        let contract = &declaration.identities["size_contract"];
        let layout = update(&mut package, &mut selection, json!([
            {"op": "put_structure_layout", "id": "host_layout", "structure": record,
             "target_abi_profile": abi, "fields": []},
            {"op": "put_structure_type", "id": "host_type", "layout": {"local": "host_layout"}},
            {"op": "put_structure_layout", "id": "size_layout", "structure": record,
             "target_abi_profile": abi, "fields": [{"name": "length", "options": [{"byte_order": "net"}]}]},
            {"op": "put_structure_type", "id": "size_type", "layout": {"local": "size_layout"}},
        ]))?;
        let pin = &layout.identities["size_type"];
        let signature = llmlang_spg::parse_function_signature(&package.manifest, "() -> U64").map_err(crate::validation)?;
        let source = format!("{{ return size_of::<Record_{record}>(); }}");
        let ir = super::super::scalar_source::lower_unified(&source, &package.manifest.language_version)?;
        let prepare = |package: &Package, owner: &str, record: &str, target| {
            prepare_local_layout_size(owner, package, record, &signature, contract, target, &ir)
        };
        assert!(prepare(&package, OWNER, record, native::LINUX_X86_64).is_err());
        update(&mut package, &mut selection, json!([
            {"op": "bind_structure_type", "name": NAME, "target_abi_profile": abi,
             "chosen_type": pin, "expected_type": null},
        ]))?;
        let (_, replay) = prepare(&package, OWNER, record, native::LINUX_X86_64)?;
        assert_eq!(serde_json::to_value(replay)?["body"]["statements"][0]["value"]["reference"],
            json!({"kind": "size", "type_hash": pin}));
        assert_ne!(pin, record);
        assert_ne!(pin, &layout.identities["size_layout"]);
        assert_ne!(pin, &layout.identities["host_type"]);
        // Geometry alone cannot distinguish encodings or same-width field declarations.
        let mut changed = package.clone();
        let stored = changed.tables.get_mut("structure_layouts").unwrap()
            .get_mut(&layout.identities["size_layout"]).unwrap();
        stored["layout_descriptor"]["fields"]["length"]["byte_order"] = json!("be");
        assert!(prepare(&changed, OWNER, record, native::LINUX_X86_64).is_err());
        let mut changed = package.clone();
        let stored = changed.tables.get_mut("structures").unwrap().get_mut(record).unwrap();
        stored["canonical_declaration"]["fields"][0]["type"] = json!("I8");
        assert!(prepare(&changed, OWNER, record, native::LINUX_X86_64).is_err());
        assert!(prepare(&package, "other_owner", record, native::LINUX_X86_64).is_err());
        assert!(prepare(&package, OWNER, record, ("aarch64", "macos")).is_err());
        assert!(prepare(&package, OWNER, &"f0".repeat(32), native::LINUX_X86_64).is_err());
        let authored = update(&mut package, &mut selection, json!([
            {"op": "put_function", "id": "size", "signature": "() -> U64", "canonical_body": source,
             "provided_contract": contract, "arch": "x86_64", "os": "linux"},
        ]))?;
        let row = &package.tables["functions"][&authored.identities["size"]];
        super::super::layout_size::check_reference_ir(row)?;
        assert_eq!(row["canonical_body"]["body"]["statements"][0]["value"]["reference"]["type_hash"], *pin);
        let owner = crate::Program { name: OWNER.into(), selection, manifest: package.manifest.clone(),
            tables: package.tables.clone(), unified: true };
        let state = crate::tests::private_state_directory();
        let server = crate::Server::open(state.path())?;
        let implementation = &authored.identities["size"];
        let resolve = |owner: &crate::Program, row: &Value, target| {
            crate::layout_size::CheckedSize::resolve(&server, [owner], implementation, row, target)
        };
        let checked = resolve(&owner, row, native::LINUX_X86_64)?;
        assert_eq!(checked.proof_body().0, json!([["return", ["u64", 8]]]));
        assert_eq!(checked.premise()["type_hash"], *pin);
        assert_eq!(checked.layout.field_byte_order("length"), ByteOrder::Net);
        assert!(resolve(&owner, row, ("aarch64", "macos")).is_err());
        let mut altered = owner.clone();
        altered.tables.get_mut("structure_bindings").unwrap().clear();
        assert!(resolve(&altered, row, native::LINUX_X86_64).is_err());
        let mut altered = owner.clone();
        altered.name = "other_owner".into();
        assert!(resolve(&altered, row, native::LINUX_X86_64).is_err());
        let mut altered = row.clone();
        altered["named_text"]["text"] = json!("{ return 8u64; }");
        assert!(resolve(&owner, &altered, native::LINUX_X86_64).is_err());
        Ok(())
    }

    #[test]
    fn named_primitive_authoring_preserves_the_distinct_ast_only_row() {
        let mut package = unified_package();
        let contract = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
        let source = "{ builtin__trap() }";
        let signature = llmlang_spg::parse_function_signature(&package.manifest, "() -> Never").unwrap();
        let body = llmlang_spg::primitive::wrapper_body("builtin__trap", contract).unwrap();
        let hash = package.stage_function_signature(&signature.typed).unwrap();
        let archived = llmlang_spg::semantic_identity::SemanticFunction::new(&hash, body.clone(), contract, "", "").unwrap();
        let id = archived.impl_hash.clone();
        insert_row(&mut package, "functions", &id, archived.to_row().unwrap()).unwrap();
        let existing = package.tables["functions"][&id].clone();
        let named = super::super::unified_source::named_primitive(source, contract).unwrap();
        // Only the semantic body is shared. The named v3 row keeps its own
        // key alongside the immutable AST-only v2 row.
        let named_id = stage_unified_function(
            &mut package, &signature, body.clone(), contract, ("", ""), Some(named.clone()),
        ).unwrap();
        assert_ne!(named_id, id);
        let rows = &package.tables["functions"];
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[&id], existing);
        let stored = llmlang_spg::semantic_identity::SemanticFunction::from_row(
            &named_id, &rows[&named_id],
        ).unwrap();
        assert_eq!(stored.function_signature_hash, archived.function_signature_hash);
        assert_eq!(stored.provided_contract_hash, archived.provided_contract_hash);
        assert_eq!((&stored.arch, &stored.os), (&archived.arch, &archived.os));
        assert_eq!(stored.body_hash, archived.body_hash);
        assert_eq!(stored.canonical_body, archived.canonical_body);
        assert_eq!(stored.named_text.as_ref(), Some(&named));

        let before_repeat = rows.clone();
        let repeated = stage_unified_function(
            &mut package, &signature, body, contract, ("", ""), Some(named),
        ).unwrap();
        assert_eq!(repeated, named_id);
        assert_eq!(package.tables["functions"], before_repeat);
    }

    #[test]
    fn unified_interface_requires_one_declared_prototype_and_can_pin_an_existing_signature() {
        let mut package = unified_package();
        let signature = package.stage_function_signature(&json!({"parameters":[],"result":"I32"})).unwrap();
        let historical = json!({"op":"put_interface","id":"api","name":"example.run",
            "public_contract":{"local":"plain"}});
        let stage = |package: &mut Package, operation: Value| {
            apply_imports(package, json!([{"op":"put_contract","id":"plain","rules":[]}, operation]))
        };
        assert!(stage(&mut package, historical.clone()).is_err());
        let mut declaration = historical.clone();
        declaration["function_signature_hash"] = json!(signature);
        assert!(stage(&mut historical_package(), declaration.clone()).is_err());
        let mut both = declaration.clone();
        both["signature"] = json!("() -> I32");
        assert!(stage(&mut package, both).is_err());
        let mut missing = declaration.clone();
        missing["function_signature_hash"] = json!("cc".repeat(32));
        assert!(stage(&mut package, missing).is_err());
        assert!(package.tables["interfaces"].is_empty());
        let staged = stage(&mut package, declaration).unwrap();
        let row = &package.tables["interfaces"][&staged.identities["api"]];
        assert_eq!(row["function_signature_hash"], signature);
        assert_eq!(row["public_contract_hash"], staged.identities["plain"]);

        // Author the interface before either the consumer or the unary
        // implementation exists. Both authoring routes must intern both rows.
        let plain = &staged.identities["plain"];
        let prototype = format!(r#"(arg: I32, cb: Callable<(value: I32) -> I32, "{plain}">) -> I32"#);
        let mut declarations = unified_package();
        let declare = |text: &str| json!({"op":"put_interface","id":"api","name":"example.apply",
            "public_contract":plain,"signature":text});
        assert!(stage(&mut declarations, declare(&prototype.replace(plain, &"ab".repeat(32)))).is_err());
        assert!(declarations.tables["function_signatures"].is_empty());
        let declared = stage(&mut declarations, declare(&prototype)).unwrap();
        let interface = &declarations.tables["interfaces"][&declared.identities["api"]];
        let mut definitions = unified_package();
        let defined = stage(&mut definitions, json!({"op":"put_function","id":"apply",
            "provided_contract":plain,"signature":prototype,"canonical_body":"{ cb(arg) }"})).unwrap();
        let function = &definitions.tables["functions"][&defined.identities["apply"]];
        assert_eq!(interface["function_signature_hash"], function["function_signature_hash"]);
        assert_eq!(declarations.tables["function_signatures"].len(), 2);
        assert_eq!(declarations.tables["function_signatures"], definitions.tables["function_signatures"]);

        let prototype = r#"(file: {"borrow":"exclusive","type":"StructureByName<storage.Handle>"}) -> Unit"#;
        let shared = json!({"op":"put_interface","id":"api","name":"storage.close",
            "public_contract":{"local":"plain"},"signature":prototype});
        let owner = stage(&mut package, shared).unwrap();
        let before = package.tables.clone();
        let error = apply_imports(&mut package, json!([{
            "op":"put_function","id":"close","signature":prototype,"canonical_body":"{ return; }",
            "provided_contract":owner.identities["plain"],"arch":"x86_64","os":"linux"
        }])).unwrap_err();
        assert_eq!(error.code, "ValidationFailed");
        assert!(error.message.contains("requires concrete structure pins"), "{error}");
        assert_eq!(package.tables, before);
    }

    fn static_operations(initializer: &str) -> Value {
        json!([
            {"op": "put_static_variable", "id": "slot", "name": "counter",
             "structure": {"local": "state"}, "canonical_initializer": initializer},
            {"op": "put_structure", "id": "state", "name": "statics.State",
             "parents": [], "copy_policy": "copyable",
             "fields": [{"name": "ready", "type": "Bool"},
                        {"name": "count", "type": {"struct_impl_hash": {"local": "count"}}}]},
            {"op": "put_structure", "id": "count", "name": "statics.Count",
             "parents": [], "copy_policy": "copyable", "fields": [{"name": "n", "type": "I8"}]},
        ])
    }

    #[test]
    fn static_variable_initializers_require_closed_function_calls() {
        let mut package = unified_package();
        let mut selection = Selection::default();
        let before = package.clone();
        for bad in [
            "Other { ready: true, count: Count { n: 1 } }",
            "State { ready: 1, count: Count { n: 1 } }",
            "State { ready: true }",
            "State { ready: true, count: Count { n: 128 } }",
            "State { ready: true, count: Count { n: 01 } }",
            "State { ready: true, count: Count { n: read() } }",
            "State { ready: true, count: Count { n: 0 } } extra",
        ] {
            let error = apply("statics", &mut package, &mut selection, static_operations(bad),
                |_| Ok(vec![])).unwrap_err();
            assert!(error.message.contains("static initializer"), "{bad}: {error}");
            assert_eq!(package, before);
        }
        let operations = static_operations("State { ready: true, count: Count { n: -128 } }");
        let mut historical = historical_package();
        assert!(apply("statics", &mut historical, &mut selection, operations.clone(),
            |_| Ok(vec![])).is_err());
        assert!(apply("statics", &mut package, &mut selection, operations.clone(), |_| Ok(vec![])).is_err());
        let ids = apply("statics", &mut package, &mut selection, json!([operations[2]]), |_| Ok(vec![])).unwrap().identities;
        let call = initializer_fixture::stage("statics", &mut package, &ids["count"], "n: -128i8");
        let mut slot = operations[0].clone();
        slot["structure"] = json!(ids["count"]);
        slot["canonical_initializer"] = json!(call);
        let created = apply("statics", &mut package, &mut selection, json!([slot]), |_| Ok(vec![])).unwrap();
        let slot = &created.identities["slot"];
        let expected = hash(slot, &package.tables["static_variables"][slot]).unwrap();
        let mut remove = json!([{"op": "remove_object", "table": "static_variables",
            "identity": slot, "expected_hash": "stale"}]);
        assert!(apply("statics", &mut package, &mut selection, remove.clone(),
            |_| Ok(vec![])).is_err());
        remove[0]["expected_hash"] = json!(expected);
        apply("statics", &mut package, &mut selection, remove, |_| Ok(vec![])).unwrap();
        assert!(package.tables["static_variables"].is_empty());
        let version = package.tables["versions"].values().next().unwrap();
        assert_eq!(version["selected_manifest"]["static_variables"], json!([]));
    }

    #[test]
    fn static_variable_publication_binds_the_owner_and_moves_only_selection_identities() {
        use crate::{tests::private_state_directory, Server};
        for store in [crate::StateStore::File, crate::StateStore::Sqlite] {
            let state = private_state_directory();
            let mut server = Server::open_with_store(state.path(), store).unwrap();
            let workspace = server.call("create_package", json!({
                "name": "statics", "unified": true,
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            })).unwrap();
            let mut operations = json!([{"op":"put_structure","id":"state","name":"statics.State",
                "parents":[],"copy_policy":"copyable","fields":[{"name":"n","type":"I8"}],
                "contract_hash":{"local":"positive"}}]);
            operations.as_array_mut().unwrap().extend(initializer_fixture::declarations());
            operations.as_array_mut().unwrap().push(json!({
                "op":"put_state_contract","id":"positive","kind":"structure",
                "state_signature":{"roles":[{"name":"self","shape":{"fields":[{"path":["n"],"type":"I8"}]}}]},
                "rules":[{"kind":"invariant","check_boundary":"operation_exit",
                    "predicate":{"op":"binary","operator":"ge",
                    "left":{"op":"field","role":"self","state":"current","path":["n"]},
                    "right":{"op":"int","value":0}}}]
            }));
            operations.as_array_mut().unwrap().extend([
                json!({"op": "put_contract", "id": "plain", "rules": [{"kind":"ensures","predicate":"result == 9"}]}),
                json!({"op": "put_function", "id": "value", "signature": "() -> I32",
                    "canonical_body": "{ return 9i32; }", "provided_contract": {"local": "plain"}}),
                json!({"op": "put_interface", "id": "entry", "name": "statics.value",
                    "signature": "() -> I32", "public_contract": {"local": "plain"}}),
                // The value function is portable. Its package starts a Linux-only initializer.
                json!({"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                    "arch": "x86_64", "os": "linux", "expected_implementation": null}),
            ]);
            let authored = server.call("apply_change_set", json!({
                "workspace_id": workspace["workspace_id"], "expected_revision": 0,
                "idempotency_key": "create", "operations": operations,
            })).unwrap();
            let pin = authored["identities"]["state"].as_str().unwrap();
            let contract = authored["identities"]["empty"].as_str().unwrap();
            let stage = |server: &mut Server, workspace: &Value, key: &str, op: Value| {
                server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
                    "expected_revision":workspace["revision"],"idempotency_key":key,"operations":[op]})).unwrap()
            };
            let init = stage(&mut server,&authored,"init",initializer_fixture::constructor(pin,"n: 0i8",contract));
            let function = init["identities"]["init"].as_str().unwrap();
            let declared = stage(&mut server,&init,"slot",initializer_fixture::slot(pin,function,contract));
            let scope = json!({"workspace_id": workspace["workspace_id"], "expected_revision": declared["revision"]});
            let verified = server.call("verify_workspace", scope.clone()).unwrap();
            assert_eq!(verified["report"]["ok"], true, "{verified}");
            let startup = &verified["dependency_upgrade"]["lifecycle_contexts"];
            assert_eq!(startup.as_object().unwrap().len(), 1);
            let first_startup = startup["x86_64-linux"].as_str().unwrap();
            let report = &verified["report"]["report"];
            let checks = report["state_construction_checks"].as_array().unwrap();
            assert_eq!(checks.len(), 1);
            assert_eq!(checks[0]["state"], json!({"n":0}));
            assert_eq!(checks[0]["implementation_hash"], function);
            assert_eq!(checks[0]["contract_hash"], authored["identities"]["positive"]);
            assert_eq!(checks[0]["status"], "VERIFIED");
            let first = server.call("commit_workspace", scope).unwrap();
            let id = &*crate::unified_key("statics");
            let program = server.state.snapshots[id].clone();
            let slot = declared["identities"]["slot"].as_str().unwrap();
            let row = &program.tables["static_variables"][slot];
            assert!(row.get("version_hash").is_none());
            let version = &program.tables["versions"][first["version_hash"].as_str().unwrap()];
            assert_eq!(version["selected_manifest"]["static_variables"], json!([llmlang_spg::semantic_identity::static_revision(slot).unwrap().1]));
            assert_eq!(version["selected_manifest"]["structures"].as_array().unwrap().len(), 1);

            let other = private_state_directory();
            let mut fresh = Server::open_with_store(other.path(), store).unwrap();
            let imported = fresh.call("import_package", json!({"path": first["package_path"]})).unwrap();
            assert_eq!(imported["version_hash"], first["version_hash"]);
            fresh.call("inspect_spg", json!({"package_name": "statics", "mode": "inline",
                "table": "static_variables", "key": slot})).unwrap();
            let mut renamed = program.clone();
            renamed.name = "renamed".into();
            let renamed_id = crate::catalog_key(&renamed).unwrap();
            let error = fresh.import_snapshot(renamed, renamed_id).unwrap_err();
            assert!(error.message.contains("owning package renamed"), "{error}");

            let next = server.call("open_workspace", json!({"package_name": "statics"})).unwrap();
            let stale = server.call("apply_change_set", json!({
                "workspace_id": next["workspace_id"], "expected_revision": 0,
                "idempotency_key": "stale", "operations": [
                    {"op":"put_static_variable","id":"stale","name":"counter", "structure":authored["identities"]["state"],
                     "canonical_initializer":"State { ready: true, count: Count { n: 1 } }",
                     "previous":slot,"expected_hash":"00".repeat(32)}
                ]
            })).unwrap_err();
            assert!(stale.message.contains("object hash"), "{stale}");
            let second_init = stage(&mut server,&next,"next",initializer_fixture::constructor(pin,"n: 1i8",contract));
            let second_function = second_init["identities"]["init"].as_str().unwrap();
            let edited = server.call("apply_change_set", json!({
                "workspace_id": next["workspace_id"], "expected_revision": second_init["revision"],
                "idempotency_key": "replace", "operations": [
                    {"op": "put_static_variable", "id": "replacement", "name": "counter",
                     "structure": authored["identities"]["state"],
                     "canonical_initializer": initializer_fixture::call(second_function,contract),
                     "previous": slot, "expected_hash": hash(slot, row).unwrap()},
                ],
            })).unwrap();
            let scope = json!({"workspace_id": next["workspace_id"], "expected_revision": edited["revision"]});
            let verified = server.call("verify_workspace", scope.clone()).unwrap();
            assert_eq!(verified["report"]["ok"], true, "{verified}");
            let startup = &verified["dependency_upgrade"]["lifecycle_contexts"];
            assert_ne!(first_startup, startup["x86_64-linux"].as_str().unwrap());
            let report = &verified["report"]["report"];
            let checks = report["state_construction_checks"].as_array().unwrap();
            let check = checks.iter().find(|r| r["implementation_hash"] == second_function).unwrap();
            assert_eq!(check["state"], json!({"n":1}));
            assert_eq!(check["contract_hash"], authored["identities"]["positive"]);
            assert_eq!(check["status"], "VERIFIED");
            assert!(verified["cache_stats"]["verdicts"]["hits"].as_u64().unwrap() > 0, "{verified}");
            let second = server.call("commit_workspace", scope).unwrap();
            let updated = &server.state.snapshots[id];
            assert_eq!(first["package_name"], second["package_name"]);
            assert_ne!(first["version_hash"], second["version_hash"]);
            assert_ne!(edited["identities"]["replacement"], slot);
            assert_eq!(updated.tables["static_variables"].len(), 1);
            assert_eq!(updated.tables["functions"][function], program.tables["functions"][function]);
            let new_key = edited["identities"]["replacement"].as_str().unwrap();
            for (catalog, snapshot, key, value) in [(&fresh, &program, slot, 0), (&server, updated, new_key, 1)] {
                let revision = llmlang_spg::semantic_identity::static_revision(key).unwrap().1;
                assert_eq!(revision.content_hash, hash(key, &snapshot.tables["static_variables"][key]).unwrap());
                let plan = crate::publication::target_members(catalog, snapshot, crate::native::LINUX_X86_64, false).unwrap().static_plan().unwrap();
                let symbol = format!("llmlang_slot_{}", revision.content_hash);
                let source = plan.definitions(true).unwrap() + &plan.startup("fn main(){ hook(); }", "main").unwrap()
                    + &format!("fn hook(){{unsafe {{let s=(&*core::ptr::addr_of!({symbol})).assume_init_ref(); assert_eq!(s.0,{value});}}}}");
                let path = state.path().join("static.rs");
                let exe = state.path().join("static_probe");
                std::fs::write(&path,source).unwrap();
                assert!(std::process::Command::new("rustc").args(["--edition=2021","-O"]).arg(path).arg("-o").arg(&exe).status().unwrap().success());
                assert!(std::process::Command::new(exe).status().unwrap().success());
            }
            // A portable fallback would require this initializer on every target.
            let reopened = server.call("open_workspace", json!({"package_name": "statics"})).unwrap();
            let broad = stage(&mut server, &reopened, "portable", json!({
                "op": "bind", "interface": authored["identities"]["entry"],
                "implementation": authored["identities"]["value"], "expected_implementation": null
            }));
            let error = server.call("verify_workspace", json!({
                "workspace_id": broad["workspace_id"], "expected_revision": broad["revision"]
            })).unwrap_err();
            assert_eq!(error.code, "ValidationFailed");
            assert!(error.message.contains(second_function) && error.message.contains("incompatible target"), "{error}");
            drop(server);
            drop(fresh);
            for (dir, key) in [(state.path(),new_key),(other.path(),slot)] {
                let reopened = Server::open_with_store(dir,store).unwrap();
                assert!(reopened.state.snapshots[id].tables["static_variables"].contains_key(key));
            }
        }
    }

    fn import_op(library: &str, kind: &str, version: Option<&str>) -> Value {
        let mut operation = json!({"op": "put_import", "library": library, "type": kind});
        if let Some(version) = version {
            operation["version"] = json!(version);
        }
        operation
    }

    #[test]
    fn ordinary_dependent_calls_check_exact_prototypes_and_each_branch_before_refusing_publication() {
        let mut package = unified_package();
        let mut selection = Selection::default();
        let retained = apply("test", &mut package, &mut selection, json!([
            import_op("org.io", "native_package", Some(&"ab".repeat(32))),
            {"op":"put_contract","id":"public","rules":[]},
            {"op":"put_interface","id":"first","name":"org.io.first",
             "signature":"(count: USize, dst: WriteBuffer<count>, fd: U32) -> I64",
             "public_contract":{"local":"public"}},
            {"op":"put_interface","id":"second","name":"org.io.second",
             "signature":"(fd: U32, dst: WriteBuffer<limit>, limit: USize) -> I64",
             "public_contract":{"local":"public"}},
            {"op":"put_interface","id":"signed_count","name":"org.io.signed_count",
             "signature":"(count: I32, dst: WriteBuffer<count>, fd: U32) -> I64",
             "public_contract":{"local":"public"}},
            {"op":"put_interface","id":"unsigned_count","name":"org.io.unsigned_count",
             "signature":"(count: U64, dst: WriteBuffer<count>, fd: U32) -> I64",
             "public_contract":{"local":"public"}},
            {"op":"put_interface","id":"shared","name":"org.io.shared",
             "signature":"(count: USize, src: ReadBuffer<count>, fd: U32) -> I64",
             "public_contract":{"local":"public"}}
        ]), |_| Ok(Vec::new())).unwrap();
        let expect_refusal = |mut candidate: Package, source: &str, diagnostic: &str| {
            let before = candidate.clone();
            let error = apply("test", &mut candidate, &mut selection.clone(), json!([
                {"op":"put_function","id":"forward",
                 "signature":"(data: WriteBuffer<size>, fd: U32, size: USize, other: USize, choose: Bool) -> I64",
                 "canonical_body":source,"arch":"x86_64","os":"linux",
                 "provided_contract":retained.identities["public"]}
            ]), |_| Ok(Vec::new())).unwrap_err();
            assert!(error.message.contains(diagnostic), "{}", error.message);
            assert_eq!(candidate, before);
            error.verification
        };
        let report = expect_refusal(
            package.clone(),
            "{ if choose { org::io::first(size, data, fd) } else { org::io::second(fd, data, size) } }",
            "checked extent, outcome and frame evidence",
        ).unwrap();
        let report = &report["dependent_buffer_forwarding"];
        assert_eq!(report["status"], "UNPROVED");
        assert_eq!(report["caller_package"], "test");
        assert_eq!(report["arch"], "x86_64");
        assert_eq!(report["os"], "linux");
        assert_eq!(report["provided_contract_hash"], retained.identities["public"]);
        let transfer = &report["transfer"];
        assert_eq!(transfer["kind"], "if");
        assert_eq!(transfer["condition"], json!({"parameter":4}));
        let comparison = &report["canonical_candidate"];
        let (sites, signature) = super::super::dependent_buffer_source::comparison_inputs(&package.manifest, report).unwrap();
        assert_eq!(serde_json::to_value(sites).unwrap(), comparison["call_sites"]);
        let entry = llmlang_spg::canonical_ast::dependent_call::extent::entry_loans(&signature).unwrap();
        assert_eq!(serde_json::to_value(entry).unwrap(), comparison["entry_loans"]);
        let mut wrong_sites = report.clone();
        wrong_sites["canonical_candidate"]["call_sites"].as_array_mut().unwrap().swap(0, 1);
        let error = super::super::dependent_buffer_source::comparison_inputs(&package.manifest, &wrong_sites)
            .unwrap_err();
        assert!(error.message.contains("call sites differ from its canonical body"));
        let mut wrong_extent = report.clone();
        wrong_extent["canonical_candidate"]["call_sites"][0]["extent_obligations"][0]["range_proof"] = json!(true);
        assert!(super::super::dependent_buffer_source::comparison_inputs(&package.manifest, &wrong_extent).is_err());
        let mut wrong_signature = report.clone();
        wrong_signature["function_signature_hash"] = json!("00".repeat(32));
        assert!(super::super::dependent_buffer_source::comparison_inputs(&package.manifest, &wrong_signature).is_err());
        let ast = &comparison["ast"];
        let encoded = llmlang_spg::canonical_ast::encode_body(ast).unwrap();
        assert_eq!(llmlang_spg::canonical_ast::decode_body(&encoded).unwrap(), *ast);
        assert_eq!(llmlang_spg::semantic_identity::body_hash(ast).unwrap(), comparison["body_hash"]);
        assert_eq!(ast["body"]["parameters"], json!(["WriteBuffer<2>", "u32", "usize", "usize", "bool"]));
        let branch = &ast["body"]["statements"][0];
        assert_eq!(branch["condition"], json!({"kind":"binding","id":4}));
        let caller_signature = llmlang_spg::parse_authored_function_signature(
            &package.manifest, "(data: WriteBuffer<size>, fd: U32, size: USize, other: USize, choose: Bool) -> I64",
            |_| unreachable!(),
        ).unwrap();
        let named: llmlang_spg::named_function_text::NamedFunctionText =
            serde_json::from_value(comparison["named"].clone()).unwrap();
        assert_eq!(named.text, "{\n    if choose {\n        org::io::first(size, data, fd)\n    } else {\n        org::io::second(fd, data, size)\n    }\n}");
        let restore = |named: &llmlang_spg::named_function_text::NamedFunctionText| {
            named.dependent_comparison_body(&caller_signature, |reference| {
                exact_package_requirement_admission(&package)(reference)?;
                let row = &package.tables["function_signatures"][&reference.function_signature_hash];
                llmlang_spg::resolve_function_signature(&package.manifest, &reference.function_signature_hash,
                    row["function_signature_content"].as_str().unwrap())
            })
        };
        let restored = serde_json::to_value(restore(&named).unwrap()).unwrap();
        assert_eq!(restored, *ast);
        assert_eq!(llmlang_spg::semantic_identity::body_hash(&restored).unwrap(), comparison["body_hash"]);
        let mut bad_signature = caller_signature.clone();
        bad_signature.typed["parameters"][0]["name"] = json!("None");
        let error = super::super::dependent_buffer_source::project_forwarding(
            &mut package.clone(), &bad_signature, "{ org::io::first(size, None, fd) }",
            "test", &retained.identities["public"], native::LINUX_X86_64,
        ).err().unwrap();
        assert!(error.message.contains("plain dependent caller parameter names"));
        let mut altered_text = named.clone();
        altered_text.text = named.text.replace("first(size, data, fd)", "first(other, data, fd)");
        assert!(restore(&altered_text).is_err());
        altered_text.text = named.text.replace("    if", "  if");
        assert!(restore(&altered_text).is_err());
        let mut altered_metadata = named.clone();
        altered_metadata.package_references.swap(0, 1);
        assert!(restore(&altered_metadata).is_err());
        altered_metadata.package_references.pop();
        assert!(restore(&altered_metadata).is_err());
        let mut altered_metadata = named;
        altered_metadata.package_references[0].function_signature_hash = "12".repeat(32);
        assert!(restore(&altered_metadata).is_err());
        let derive_calls = |ast: &Value| {
            let envelope: llmlang_spg::canonical_ast::AstEnvelope = serde_json::from_value(ast.clone()).unwrap();
            llmlang_spg::canonical_ast::dependent_call::call_sites(&envelope.body, &caller_signature, |reference| {
                exact_package_requirement_admission(&package)(reference)?;
                let row = &package.tables["function_signatures"][&reference.function_signature_hash];
                llmlang_spg::resolve_function_signature(&package.manifest, &reference.function_signature_hash,
                    row["function_signature_content"].as_str().unwrap())
            })
        };
        let sites = derive_calls(ast).unwrap();
        assert_eq!(comparison["call_sites"], json!(sites));
        let mut flipped_guard = ast.clone();
        flipped_guard["body"]["statements"][0]["condition"] = json!({"kind":"bool","value":false});
        let flipped_sites = serde_json::to_value(derive_calls(&flipped_guard).unwrap()).unwrap();
        assert_eq!(flipped_sites[0]["path_conditions"], json!([{"condition":{"literal":false},"expected":true}]));
        assert_eq!(flipped_sites[1]["path_conditions"], json!([{"condition":{"literal":false},"expected":false}]));
        assert_ne!(flipped_sites, comparison["call_sites"]);
        let mut substituted = ast.clone();
        let first = &mut substituted["body"]["statements"][0]["then_branch"][0]["value"];
        first["signature"]["dependent_parameters"] = json!(["u32", "WriteBuffer<2>", "usize"]);
        first["arguments"].as_array_mut().unwrap().swap(0, 2);
        assert!(llmlang_spg::semantic_identity::body_hash(&substituted).is_ok());
        let mismatch = derive_calls(&substituted).unwrap_err();
        assert!(mismatch.to_string().contains("differs from its resolved prototype"), "{mismatch}");
        for (branch, interface, arguments, callee_extent, expected) in [
            ("then_transfer", "first", [2, 0, 1], 0, true),
            ("else_transfer", "second", [1, 0, 2], 2, false),
        ] {
            let call = &transfer[branch];
            let interface_hash = &retained.identities[interface];
            assert_eq!(call["kind"], "call");
            assert_eq!(call["pinned_version_hash"], "ab".repeat(32));
            assert_eq!(call["requirement"], json!({
                "package_slot": "org.io",
                "qualified_interface": format!("org.io.{interface}"),
                "required_interface_hash": interface_hash,
                "required_contract_hash": retained.identities["public"],
                "function_signature_hash": package.tables["interfaces"][interface_hash]["function_signature_hash"],
            }));
            assert_eq!(call["argument_parameters"], json!(arguments));
            assert_eq!(call["path_conditions"], json!([{"condition": {"parameter": 4}, "expected": expected}]));
            assert_eq!(call["extent_obligations"], json!([{
                "callee_parameter":1, "callee_extent_parameter":callee_extent,
                "buffer_parameter":0, "extent_parameter":2, "requires":"exclusive_writable_range",
            }]));
        }
        let nested_source = "{ if choose { if choose { org::io::first(size, data, fd) } else { org::io::second(fd, data, size) } } else { org::io::first(size, data, fd) } }";
        let nested = expect_refusal(package.clone(), nested_source, "checked extent, outcome and frame evidence").unwrap();
        let tree = &nested["dependent_buffer_forwarding"]["transfer"];
        let leaves = [&tree["then_transfer"]["then_transfer"], &tree["then_transfer"]["else_transfer"], &tree["else_transfer"]];
        let canonical_sites = nested["dependent_buffer_forwarding"]["canonical_candidate"]["call_sites"].as_array().unwrap();
        let path_checks = nested["dependent_buffer_forwarding"]["canonical_candidate"]["path_checks"].as_array().unwrap();
        let candidate = &nested["dependent_buffer_forwarding"]["canonical_candidate"];
        assert_eq!(candidate["entry_loans"], json!([{
            "buffer_parameter":0, "extent_parameter":2, "requires":"exclusive_writable_range",
        }]));
        let extent_checks = candidate["extent_checks"].as_array().unwrap();
        assert_eq!(canonical_sites.len(), 3);
        assert_eq!(path_checks.len(), 3);
        assert_eq!(extent_checks.len(), 3);
        let extent_ids: BTreeSet<_> = extent_checks.iter().map(|checks| {
            assert_eq!(checks.as_array().unwrap().len(), 1);
            assert_eq!(checks[0]["entry_loan_index"], 0);
            checks[0]["query_hash"].as_str().unwrap()
        }).collect();
        assert_eq!(extent_ids.len(), 3);
        assert_eq!(candidate["entry_separation"], "disjoint_if_writable");
        let separation_checks = candidate["separation_checks"].as_array().unwrap();
        assert_eq!(separation_checks.len(), 3);
        let separation_ids: BTreeSet<_> = separation_checks.iter()
            .map(|evidence| evidence["query_hash"].as_str().unwrap()).collect();
        assert_eq!(separation_ids.len(), 3);
        assert!(separation_ids.is_disjoint(&extent_ids));
        assert_eq!(path_checks[0]["witness"], json!({
            "kind":"satisfying_assignment", "assignments":[{"parameter":4,"value":true}],
        }));
        assert_eq!(path_checks[1]["witness"], json!({
            "kind":"contradictory_parameter", "first_guard":0, "second_guard":1,
        }));
        assert_eq!(path_checks[2]["witness"], json!({
            "kind":"satisfying_assignment", "assignments":[{"parameter":4,"value":false}],
        }));
        let query_ids: BTreeSet<_> = path_checks.iter().map(|evidence| evidence["query_hash"].as_str().unwrap()).collect();
        assert_eq!(query_ids.len(), 3);
        for (site, (leaf, expected)) in canonical_sites.iter().zip(leaves.iter().zip([&[true, true][..], &[true, false], &[false]])) {
            let path: Vec<_> = expected.iter().map(|truth| json!({"condition":{"parameter":4},"expected":truth})).collect();
            assert_eq!(site["path_conditions"], json!(path));
            assert_eq!(site["requirement"], leaf["requirement"]);
            assert_eq!(site["extent_obligations"], leaf["extent_obligations"]);
            assert_eq!(site["argument_parameters"], leaf["argument_parameters"]);
        }
        let ids: BTreeSet<_> = leaves.iter().map(|call| call["call_site_hash"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), 3);
        assert_eq!(leaves[0]["requirement"], leaves[2]["requirement"]);
        assert_eq!(leaves[0]["argument_parameters"], leaves[2]["argument_parameters"]);
        for choose in [false, true] {
            let reachable: Vec<_> = canonical_sites.iter().enumerate().filter_map(|(index, call)| {
                let path = call["path_conditions"].as_array().unwrap();
                path.iter().all(|guard| {
                    assert_eq!(guard["condition"], json!({"parameter": 4}));
                    guard["expected"] == choose
                }).then_some(index)
            }).collect();
            assert_eq!(reachable, [if choose { 0 } else { 2 }]);
        }
        let repeated = expect_refusal(package.clone(), nested_source, "checked extent, outcome and frame evidence").unwrap();
        assert_eq!(nested, repeated);
        let changed = expect_refusal(package.clone(), &format!("{nested_source}\n"), "checked extent, outcome and frame evidence").unwrap();
        assert_ne!(nested["dependent_buffer_forwarding"]["source_hash"], changed["dependent_buffer_forwarding"]["source_hash"]);
        assert_eq!(nested["dependent_buffer_forwarding"]["canonical_candidate"]["body_hash"],
            changed["dependent_buffer_forwarding"]["canonical_candidate"]["body_hash"]);
        assert_ne!(leaves[2]["call_site_hash"], changed["dependent_buffer_forwarding"]["transfer"]["else_transfer"]["call_site_hash"]);
        let shared_signature = parse_authored_function_signature_with_constants(
            &package.manifest, "(size: USize, data: ReadBuffer<size>, fd: U32) -> I64",
            |_| unreachable!(), |_| unreachable!(),
        ).unwrap();
        let project_shared = |signature: &llmlang_spg::FunctionSignature, owner: &str, contract: &str, scope: native::Target<'_>| {
            let mut candidate = package.clone();
            let projection = super::super::dependent_buffer_source::project_forwarding(
                &mut candidate, signature, "{ org::io::shared(size, data, fd) }",
                owner, contract, scope,
            ).unwrap();
            serde_json::to_value(projection).unwrap()
        };
        let contract = &retained.identities["public"];
        let shared = project_shared(&shared_signature, "test", contract, native::LINUX_X86_64);
        assert_eq!(shared["transfer"]["path_conditions"], json!([]));
        assert_eq!(shared["transfer"]["extent_obligations"], json!([{
            "callee_parameter":1, "callee_extent_parameter":0,
            "buffer_parameter":1, "extent_parameter":0, "requires":"initialized_readable_range",
        }]));
        assert_eq!(shared["canonical_candidate"]["entry_loans"], json!([{
            "buffer_parameter":1, "extent_parameter":0, "requires":"initialized_readable_range",
        }]));
        let extended_signature = parse_authored_function_signature_with_constants(
            &package.manifest, "(size: USize, data: ReadBuffer<size>, fd: U32, extra: Bool) -> I64",
            |_| unreachable!(), |_| unreachable!(),
        ).unwrap();
        for changed in [
            project_shared(&shared_signature, "other", contract, native::LINUX_X86_64),
            project_shared(&shared_signature, "test", &"cd".repeat(32), native::LINUX_X86_64),
            project_shared(&shared_signature, "test", contract, ("aarch64", "linux")),
            project_shared(&extended_signature, "test", contract, native::LINUX_X86_64),
        ] {
            assert_ne!(shared["transfer"]["call_site_hash"], changed["transfer"]["call_site_hash"]);
        }
        for (source, diagnostic) in [
            ("{ if true { org::io::first(size, data, fd) } else { org::io::second(fd, data, other) } }",
             "access or length operand differs"),
            ("{ org::io::signed_count(size, data, fd) }", "range and buffer bounds proofs"),
            ("{ if true { org::io::first(size, data, fd) } else { org::io::unsigned_count(size, data, fd) } }",
             "range and buffer bounds proofs"),
            ("{ org::io::first(other, data, fd) }", "access or length operand differs"),
            ("{ org::io::shared(size, data, fd) }", "access or length operand differs"),
            ("{ org::io::first(size, data, other) }", "matching direct argument types"),
            ("{ org::io::first(size + other, data, fd) }", "direct forwarding evidence"),
            ("{ let size = other; org::io::first(size, data, fd) }", "one tail expression per block"),
            ("{ org::io::unknown(size, data, fd) }", "missing qualified package interface for org::io::unknown"),
        ] {
            assert!(expect_refusal(package.clone(), source, diagnostic).is_none());
        }
        let mut unpinned = package.clone();
        unpinned.tables.get_mut("imports").unwrap().get_mut("org.io:native_package").unwrap()
            .as_object_mut().unwrap().remove("version");
        assert!(expect_refusal(unpinned, "{ org::io::first(size, data, fd) }", "exact org.io version pin").is_none());

        let prototype = package.tables["interfaces"][&retained.identities["first"]]
            ["function_signature_hash"].as_str().unwrap().to_owned();
        package.tables.get_mut("function_signatures").unwrap().get_mut(&prototype).unwrap()
            ["function_signature_content"] = json!("() -> Bool");
        assert!(expect_refusal(package, "{ org::io::first(size, data, fd) }", "function signature hash mismatch").is_none());
    }

    #[test]
    fn unsafe_foreign_close_contract_checks_the_result_type() {
        // Re-author the declaration from packages/darwin_io without
        // importing a stored implementation or any verification history.
        let mut package = unified_package();
        apply_imports(&mut package, json!([{
            "op": "put_import", "library": "System", "type": "shared_library_only"
        }])).unwrap();
        let signature = "unsafe (fd: I32) -> I32";
        let mut rules = vec![json!({"kind": "foreign_effect", "predicate": "close_descriptor"})];
        let declare = |rules: &[Value]| json!([
            {"op": "put_contract", "id": "effects", "rules": rules},
            {"op": "put_function", "id": "closer", "signature": signature,
             "canonical_body": {"foreign": {"library": "System", "type": "shared_library_only",
                 "symbol": "close", "callingConvention": "C"}},
             "arch": "aarch64", "os": "macos", "provided_contract": {"local": "effects"}}
        ]);
        let original = apply_imports(&mut package, declare(&rules)).unwrap();
        let contract = &original.identities["effects"];
        assert_eq!(contract, "a1f5ae672fc23062b8f4fa05074d8b2d983160fca0c8214647e5e33433ef1842");
        rules.push(json!({"kind": "ensures", "predicate": "result == 0 or result != 0"}));
        let staged = apply_imports(&mut package, declare(&rules)).unwrap();
        assert_ne!(&staged.identities["effects"], contract);
        let row = &package.tables["functions"][&staged.identities["closer"]];
        let parsed = package.function_signature(row).unwrap();
        assert_eq!(parsed.typed["safety"], "unsafe");
        assert!(parsed.into_unified_scalar().is_err());
        assert_eq!(row["provided_contract_hash"], staged.identities["effects"]);
        assert!(package.tables["verification_runs"].is_empty());
        assert!(package.tables["verification_obligations"].is_empty());
        let before = package.clone();
        let declaration = json!({"kind": "error_declaration", "error_label": "Failure"});
        let guard = json!({"kind": "error_guard", "error_label": "Failure", "predicate": "fd == True"});
        for (extra, expected) in [
            (vec![json!({"kind": "ensures", "predicate": "result == True"})], "contract operand"),
            (vec![json!({"kind": "requires", "predicate": "fd == False"})], "contract operand"),
            (vec![declaration, guard.clone()], "contract operand"),
            (vec![guard], "undeclared error"),
            (vec![json!({"kind": "requires", "predicate": "result == 0"})], "unbound contract operand"),
        ] {
            let mut changed = rules[..1].to_vec();
            changed.extend(extra);
            let mut selection = Selection::default();
            let error = apply("test", &mut package, &mut selection, declare(&changed), |_| Ok(Vec::new()))
                .unwrap_err();
            assert!(error.message.contains(expected), "{error}");
            assert_eq!(package, before);
            assert_eq!(selection, Selection::default());
        }
    }

    #[test]
    fn unified_foreign_scalar_contract_uses_each_declared_signature() {
        let (mut package, interface, implementation) = crate::tests::calculator_add();
        let api = &package.tables["interfaces"][&interface];
        // The foreign scalar premise requires ordinary clauses only.
        let contract = package.tables["functions"][&implementation]["provided_contract_hash"].clone();
        let signature = package.tables["function_signatures"][api["function_signature_hash"].as_str().unwrap()]
            ["function_signature_content"].as_str().unwrap().to_owned();
        let declare = |signature: &str| json!([{
            "op": "put_function", "id": "foreign_add", "signature": signature,
            "canonical_body": {"foreign": {"library": "arithmetic", "type": "shared_library_only",
                "symbol": "sum", "callingConvention": "C"}},
            "provided_contract": contract, "arch": "x86_64", "os": "linux"
        }]);
        apply_imports(&mut package, json!([{
            "op": "put_import", "library": "arithmetic", "type": "shared_library_only"
        }])).unwrap();
        let staged = apply_imports(&mut package, declare(&signature)).unwrap();
        let pin = &staged.identities["foreign_add"];
        assert_eq!(package.tables["functions"][pin]["provided_contract_hash"], contract);
        let before = package.tables.clone();
        for changed in [signature.replace("-> I64", "-> Bool"), signature.replace("left:", "other:")] {
            let error = apply_imports(&mut package, declare(&changed)).unwrap_err();
            assert!(error.message.contains("invalid scalar contract expression"), "{error}");
            assert_eq!(package.tables, before);
        }
        // The error guard and precondition are evaluated on entry.
        let mut rules: Vec<_> = package.tables["contract_rules"].values()
            .filter(|rule| rule["contract_hash"] == contract)
            .map(|rule| {
                let mut rule = rule.clone();
                let fields = rule.as_object_mut().unwrap();
                fields.remove("contract_hash");
                fields.remove("rule_hash");
                rule
            }).collect();
        rules.push(json!({"kind": "requires", "predicate": "left >= 0"}));
        let guarded = |rules: &[Value]| {
            let mut function = declare(&signature)[0].clone();
            function["provided_contract"] = json!({"local": "guarded"});
            json!([{"op": "put_contract", "id": "guarded", "rules": rules}, function])
        };
        let narrowed = apply_imports(&mut package, guarded(&rules)).unwrap();
        assert_ne!(narrowed.identities["guarded"], contract);
        // A logical requirement for the caller probe, without a binding or provider.
        let mut probe = package.clone();
        let requirement = apply_imports(&mut probe, json!([{
            "op": "put_interface", "id": "sum", "name": "0003-calculator.external_add",
            "signature": signature, "public_contract": narrowed.identities["guarded"]
        }])).unwrap();
        scalar_premise::check_forwarding(
            &probe, &requirement.identities["sum"], &narrowed.identities["foreign_add"],
            &narrowed.identities["guarded"], pin,
        );
        let before = package.tables.clone();
        for kind in ["requires", "error_guard"] {
            let mut changed = rules.clone();
            changed.iter_mut().find(|rule| rule["kind"] == kind).unwrap()["predicate"] = json!("result == 0");
            let error = apply_imports(&mut package, guarded(&changed)).unwrap_err();
            assert!(error.message.contains("unbound contract operand"), "{error}");
            assert_eq!(package.tables, before);
        }
    }

    /// All five ADR-073 import types author through one change set and land
    /// as the canonical flat rows keyed by `(library, type)` (plan item 101).
    #[test]
    fn unified_import_rows_author_all_five_types() {
        let mut package = unified_package();
        let operations = json!([
            import_op("unified_provider", "native_package", Some(&"ab".repeat(32))),
            import_op("System", "shared_library_only", None),
            import_op("System", "shared_library_first", Some("1.0")),
            import_op("support", "static_library_only", None),
            import_op("support", "static_library_first", None),
        ]);
        apply_imports(&mut package, operations).unwrap();
        let imports = llmlang_spg::unified_imports::from_rows(&package.tables["imports"], false)
            .map_err(crate::validation)
            .unwrap();
        assert_eq!(imports.len(), 5);
        let key = |library: &str, kind: &str| format!("{library}:{kind}");
        assert_eq!(
            package.tables["imports"][&key("unified_provider", "native_package")],
            json!({"library": "unified_provider", "type": "native_package", "version": "ab".repeat(32)}),
        );
        assert_eq!(
            package.tables["imports"][&key("System", "shared_library_only")],
            json!({"library": "System", "type": "shared_library_only"}),
            "the optional version is omitted from the wire spelling",
        );
        assert_eq!(
            package.tables["imports"][&key("System", "shared_library_first")]["version"],
            json!("1.0"),
        );
        assert!(imports.iter().any(|row| row.library == "support"
            && row.kind == llmlang_spg::unified_imports::ImportType::StaticLibraryOnly));
    }

    /// Re-putting an import row replaces it in place: the exact selected
    /// version changes without touching the `(library, type)` key, and an
    /// equal re-put is a no-op.
    #[test]
    fn unified_import_version_changes_in_place() {
        let mut package = unified_package();
        let slot = import_op("unified_provider", "native_package", Some(&"ab".repeat(32)));
        apply_imports(&mut package, json!([slot.clone()])).unwrap();
        let stamped = package.clone();
        apply_imports(&mut package, json!([slot.clone()])).unwrap();
        assert_eq!(package, stamped, "an equal re-put is a no-op");

        // Retained candidates still pass through normal validation. A
        // changed pin discards the prior history before restamping.
        for table in ["verification_obligations", "verification_runs"] {
            package.tables.get_mut(table).unwrap().insert("prior".into(), json!({}));
        }
        let malformed = package.clone();
        let error = apply_imports(&mut package, json!([slot])).unwrap_err();
        assert_eq!(error.code, "ValidationFailed");
        assert!(error.message.contains("obligation_hash"));
        assert_eq!(package, malformed);

        let repin = import_op("unified_provider", "native_package", Some(&"cd".repeat(32)));
        apply_imports(&mut package, json!([repin])).unwrap();
        assert!(package.tables["verification_obligations"].is_empty());
        assert!(package.tables["verification_runs"].is_empty());
        let key = "unified_provider:native_package";
        assert_eq!(package.tables["imports"].len(), 1);
        assert_eq!(
            package.tables["imports"][key]["version"],
            json!("cd".repeat(32)),
        );
    }

    /// Removal takes the exact `(library, type)` key; a missing row fails.
    #[test]
    fn unified_import_removal_requires_the_exact_row() {
        let mut package = unified_package();
        apply_imports(
            &mut package,
            json!([import_op("System", "shared_library_only", None)]),
        )
        .unwrap();
        apply_imports(
            &mut package,
            json!([{"op": "remove_import", "library": "System",
                "type": "shared_library_only"}]),
        )
        .unwrap();
        assert!(package.tables["imports"].is_empty());

        let before = package.clone();
        let error = apply_imports(
            &mut package,
            json!([{"op": "remove_import", "library": "System",
                "type": "shared_library_first"}]),
        )
        .unwrap_err();
        assert_eq!(error.code, "MissingReference", "{error}");
        assert_eq!(package, before, "a failed removal does not mutate");
    }

    /// The unified import operations keep the historical path unchanged: a
    /// historical candidate rejects them, and the historical provider-shaped
    /// put_import stages V17 rows exactly as before.
    #[test]
    fn unified_import_operations_reject_historical_candidates() {
        let mut package = historical_package();
        let before = package.clone();
        let error = apply_imports(
            &mut package,
            json!([import_op("unified_provider", "native_package", None)]),
        )
        .unwrap_err();
        assert!(
            error.message.contains("require a unified-profile candidate"),
            "{error}"
        );
        let error = apply_imports(
            &mut package,
            json!([{"op": "remove_import", "library": "System",
                "type": "shared_library_only"}]),
        )
        .unwrap_err();
        assert!(
            error.message.contains("require a unified-profile candidate"),
            "{error}"
        );
        assert_eq!(package, before, "the historical candidate never mutates");

        // The historical provider shape still stages a V17 import row.
        apply_imports(&mut package, json!([{
            "op": "put_import", "id": "c",
            "provider": {"abi": llmlang_spg::LINUX_X86_64_C_ABI,
                "library": "support", "linkage": "static_archive"},
        }]))
        .unwrap();
        assert!(package.tables["imports"]
            .keys()
            .next()
            .unwrap()
            .len() == 64, "the V17 row is keyed by its content hash");
    }

    /// The provider shape never stages a V17 row into a unified candidate:
    /// the two put_import shapes cannot mix (plan item 101).
    #[test]
    fn provider_shaped_put_import_rejects_a_unified_candidate() {
        let mut package = unified_package();
        let before = package.clone();
        let error = apply_imports(&mut package, json!([{
            "op": "put_import", "id": "c",
            "provider": {"abi": llmlang_spg::LINUX_X86_64_C_ABI,
                "library": "support", "linkage": "static_archive"},
        }]))
        .unwrap_err();
        assert!(
            error
                .message
                .contains("authors imports with the put_import (library, type) form"),
            "{error}"
        );
        assert_eq!(package, before);
    }

    /// Closed validation: unknown type spellings, empty or whitespace
    /// libraries, package-name violations for `native_package` slots and
    /// malformed versions fail before anything is staged.
    #[test]
    fn unified_import_validation_is_strict() {
        let hash = "ab".repeat(32);
        let rejects = [
            import_op("unified_provider", "dynamic_library", None),
            import_op("", "native_package", Some(hash.as_str())),
            import_op("   ", "shared_library_only", None),
            import_op("My Library", "shared_library_only", None),
            // U-IMP-1: the native_package library is the exact package name.
            import_op("exact.package:slot", "native_package", Some(hash.as_str())),
            // U-IMP-3: a native_package version is a Hash when present.
            import_op("unified_provider", "native_package", Some("1.0")),
            import_op("unified_provider", "native_package", Some("")),
            // U-IMP-4: a native-library version is nonempty when present.
            import_op("System", "shared_library_only", Some("")),
        ];
        for operation in rejects {
            let mut package = unified_package();
            let error = apply_imports(&mut package, json!([operation])).unwrap_err();
            assert_eq!(error.code, "InvalidArguments", "{error}");
            assert!(package.tables["imports"].is_empty(), "{error}");
        }

        // A valid native-library name keeps colon spellings the composite
        // key convention permits.
        let mut package = unified_package();
        apply_imports(
            &mut package,
            json!([import_op("exact.package:slot", "shared_library_only", None)]),
        )
        .unwrap();
        assert!(package.tables["imports"].contains_key("exact.package:slot:shared_library_only"));
    }

    /// A change set with a valid and a failing import operation rejects
    /// atomically: the candidate never mutates (plan item 101).
    #[test]
    fn unified_import_change_sets_stay_atomic() {
        let mut package = unified_package();
        apply_imports(
            &mut package,
            json!([import_op("System", "shared_library_only", None)]),
        )
        .unwrap();
        let before = package.clone();
        let error = apply_imports(
            &mut package,
            json!([
                import_op("support", "static_library_only", None),
                import_op("unified_provider", "native_package", Some("not-a-hash")),
            ]),
        )
        .unwrap_err();
        assert_eq!(error.code, "InvalidArguments", "{error}");
        assert_eq!(package, before, "the rejected change set does not mutate");
    }

    #[test]
    fn exact_function_contract_checks_complete_rule_membership() {
        let mut package = Package::empty(Manifest {
            language_version: llmlang_spg::LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let mut selection = Selection::default();
        let result = apply("test", &mut package, &mut selection, json!([{
            "op":"put_contract","id":"c","rules":[
                {"kind":"requires","predicate":"a >= 0"},
                {"kind":"ensures","predicate":"result >= 0"}
            ]
        }]), |_| Ok(Vec::new())).unwrap();
        let identity = &result.identities["c"];
        check_exact_function_contract(&package, identity).unwrap();
        let key = package.tables["contract_rules"].keys().next().unwrap().clone();
        let mut missing_rule = package.clone();
        missing_rule.tables.get_mut("contract_rules").unwrap().remove(&key);
        assert!(check_exact_function_contract(&missing_rule, identity).is_err());
        let mut changed = package.clone();
        changed.tables.get_mut("contract_rules").unwrap().get_mut(&key).unwrap()["predicate"] = json!(false);
        assert!(check_exact_function_contract(&changed, identity).is_err());
        let mut wrong_owner = package.clone();
        wrong_owner.tables.get_mut("contract_rules").unwrap().get_mut(&key).unwrap()["contract_hash"] = json!("ab".repeat(32));
        assert!(check_exact_function_contract(&wrong_owner, identity).is_err());
        let mut metadata = package.clone();
        metadata.tables.get_mut("contracts").unwrap().get_mut(identity).unwrap()["user_request_texts"] = json!(["updated request"]);
        check_exact_function_contract(&metadata, identity).unwrap();
        assert!(check_exact_function_contract(&package, &"ab".repeat(32)).is_err());
    }

    #[test]
    fn put_contract_admission_rejects_inexact_staged_membership() {
        let manifest = || Manifest {
            language_version: llmlang_spg::LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        };
        let operations = json!([{
            "op":"put_contract","id":"c","rules":[
                {"kind":"requires","predicate":"a >= 0"},
                {"kind":"ensures","predicate":"result >= 0"}
            ]
        }]);
        let mut package = Package::empty(manifest());
        let mut selection = Selection::default();
        // The production admission path accepts a clean contract and an
        // idempotent re-put over the same staged rows unchanged.
        let result = apply("test", &mut package, &mut selection, operations.clone(), |_| Ok(Vec::new())).unwrap();
        let identity = result.identities["c"].clone();
        let staged = package.clone();
        apply("test", &mut package, &mut selection, operations.clone(), |_| Ok(Vec::new())).unwrap();
        assert_eq!(package, staged);

        let re_put = |package: &mut Package| {
            let mut selection = Selection::default();
            apply("test", package, &mut selection, operations.clone(), |_| Ok(Vec::new()))
        };

        // A missing staged rule fails the re-put instead of being repaired.
        let mut missing = staged.clone();
        let key = missing.tables["contract_rules"].keys().next().unwrap().clone();
        missing.tables.get_mut("contract_rules").unwrap().remove(&key);
        let corrupted = missing.clone();
        assert!(re_put(&mut missing).is_err());
        assert_eq!(missing, corrupted);

        // An altered staged rule fails the re-put before any merge.
        let mut changed = staged.clone();
        let key = changed.tables["contract_rules"].keys().next().unwrap().clone();
        changed.tables.get_mut("contract_rules").unwrap().get_mut(&key).unwrap()["predicate"] = json!(false);
        let corrupted = changed.clone();
        assert!(re_put(&mut changed).is_err());
        assert_eq!(changed, corrupted);

        // A stale row under the contract's key prefix but owned by another
        // contract fails the admission before merging metadata.
        let forged = json!({"contract_hash": "ab".repeat(32), "rule_hash": "cd".repeat(32)});
        let mut wrong_owner = staged.clone();
        wrong_owner.tables.get_mut("contract_rules").unwrap()
            .insert(format!("{identity}:forged"), forged.clone());
        let corrupted = wrong_owner.clone();
        assert!(re_put(&mut wrong_owner).is_err());
        assert_eq!(wrong_owner, corrupted);

        // The post-staging admission also fails a first-time contract when a
        // stale orphan row already occupies the contract's key prefix, and the
        // failed change set leaves the staged package untouched.
        let mut orphan = Package::empty(manifest());
        orphan.tables.get_mut("contract_rules").unwrap()
            .insert(format!("{identity}:forged"), forged);
        let mut orphan_selection = Selection::default();
        assert!(apply("test", &mut orphan, &mut orphan_selection, operations, |_| Ok(Vec::new())).is_err());
        assert!(orphan.tables["contracts"].is_empty());
        assert_eq!(orphan.tables["contract_rules"].len(), 1);
    }

    #[test]
    fn exact_direct_catalog_admission_requires_authorized_contract() {
        let manifest = || Manifest {
            language_version: llmlang_spg::LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        };
        let mut package = Package::empty(manifest());
        let mut selection = Selection::default();
        let result = apply("test", &mut package, &mut selection, json!([{
            "op":"put_contract","id":"c","rules":[
                {"kind":"requires","predicate":"a >= 0"},
                {"kind":"ensures","predicate":"result >= 0"}
            ]
        }]), |_| Ok(Vec::new())).unwrap();
        let contract = result.identities["c"].clone();
        let signature = package.stage_function_signature(&json!({
            "parameters":[{"name":"a","type":"I64"}],"result":"I64"
        })).unwrap();
        let body = llmlang_spg::canonical_ast::project_scalar_ir(
            &[("a".into(), llmlang_spg::canonical_ast::ScalarType::I64)],
            llmlang_spg::canonical_ast::ScalarType::I64,
            &json!([["return", ["var", "a"]]]),
        ).unwrap();
        let ast = serde_json::to_value(
            llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body },
        ).unwrap();
        let function = llmlang_spg::semantic_identity::SemanticFunction::new(
            &signature, ast, &contract, "x86_64", "linux",
        ).unwrap();
        let pins = vec![(function.impl_hash.clone(), contract.clone())];
        let rows = BTreeMap::from([(function.impl_hash.clone(), function.to_row().unwrap())]);
        let signatures = package.tables["function_signatures"].clone();

        let build = |authorized: &Package| llmlang_spg::canonical_ast::build_exact_scalar_call_catalog(
            &authorized.manifest, &rows, &signatures, &pins, ("x86_64", "linux"),
            exact_direct_contract_admission(authorized),
        );
        let catalog = build(&package).unwrap();
        assert_eq!(catalog[&pins[0]], llmlang_spg::canonical_ast::ScalarCallSignature {
            parameters: vec![llmlang_spg::canonical_ast::ScalarType::I64],
            result: llmlang_spg::canonical_ast::ScalarType::I64,
        });

        // A required contract outside the authorized snapshot fails closed.
        let stranger = Package::empty(manifest());
        assert!(build(&stranger).is_err());

        // Incomplete staged rule membership in the authorized snapshot fails.
        let mut incomplete = package.clone();
        let key = incomplete.tables["contract_rules"].keys().next().unwrap().clone();
        incomplete.tables.get_mut("contract_rules").unwrap().remove(&key);
        assert!(build(&incomplete).is_err());

        // A stale rule owned by another contract under this prefix fails.
        let mut foreign_owner = package.clone();
        foreign_owner.tables.get_mut("contract_rules").unwrap().insert(
            format!("{contract}:forged"),
            json!({"contract_hash": "ab".repeat(32), "rule_hash": "cd".repeat(32)}),
        );
        assert!(build(&foreign_owner).is_err());

        // A nonidentical required contract needs verified compatibility.
        let other_pins = vec![(function.impl_hash.clone(), "ab".repeat(32))];
        assert!(llmlang_spg::canonical_ast::build_exact_scalar_call_catalog(
            &package.manifest, &rows, &signatures, &other_pins, ("x86_64", "linux"),
            exact_direct_contract_admission(&package),
        ).is_err());
    }

    #[test]
    fn exact_package_catalog_admission_requires_authorized_signature_association() {
        let manifest = || Manifest {
            language_version: llmlang_spg::LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        };
        let mut package = Package::empty(manifest());
        let mut selection = Selection::default();
        let result = apply("test", &mut package, &mut selection, json!([
            {"op":"put_contract","id":"public","rules":[
                {"kind":"ensures","predicate":"result >= 0"}
            ]},
            {"op":"put_interface","id":"api","name":"org.pkg.io.read",
             "public_contract":{"local":"public"}},
            {"op":"put_function","id":"read","signature":"(a: I64) -> I64",
             "canonical_body":[["return",["var","a"]]],
             "provided_contract":{"local":"public"}}
        ]), |_| Ok(Vec::new())).unwrap();
        let reference = llmlang_spg::canonical_ast::PackageCall {
            package_slot: "org.pkg".into(),
            qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: result.identities["api"].clone(),
            required_contract_hash: result.identities["public"].clone(),
            function_signature_hash: package.tables["functions"][&result.identities["read"]]
                ["function_signature_hash"].as_str().unwrap().to_owned(),
        };
        let imports = vec![llmlang_spg::unified_imports::Import {
            library: "org.pkg".into(),
            kind: llmlang_spg::unified_imports::ImportType::NativePackage,
            version: Some("01".repeat(32)),
        }];
        let requirements = [reference.clone()];
        let interfaces = package.tables["interfaces"].clone();
        let signatures = package.tables["function_signatures"].clone();

        let build = |authorized: &Package| llmlang_spg::canonical_ast::build_exact_scalar_package_catalog(
            &authorized.manifest, &imports, &interfaces, &signatures, &requirements,
            exact_package_requirement_admission(authorized),
        ).map(|catalog| catalog[&reference].clone());
        assert_eq!(build(&package).unwrap(), llmlang_spg::canonical_ast::ScalarCallSignature {
            parameters: vec![llmlang_spg::canonical_ast::ScalarType::I64],
            result: llmlang_spg::canonical_ast::ScalarType::I64,
        });

        // The required interface row must be owned by the authorized snapshot.
        let stranger = Package::empty(manifest());
        assert!(build(&stranger).is_err());

        // The exact signature row must also be owned by that snapshot.
        let mut no_signature = package.clone();
        let signature_key = reference.function_signature_hash.clone();
        no_signature.tables.get_mut("function_signatures").unwrap().remove(&signature_key);
        assert!(build(&no_signature).is_err());

        // Signature content that no longer matches its identity fails.
        let mut forged_signature = package.clone();
        forged_signature.tables.get_mut("function_signatures").unwrap()
            .get_mut(&signature_key).unwrap()["function_signature_content"] = json!("() -> Bool");
        assert!(build(&forged_signature).is_err());

        // Without an admitted implementation row the association is not committed.
        let mut no_association = package.clone();
        no_association.tables.get_mut("functions").unwrap().clear();
        assert!(build(&no_association).is_err());

        // A matching row whose identity no longer validates fails closed.
        let mut forged_association = package.clone();
        forged_association.tables.get_mut("functions").unwrap()
            .get_mut(&result.identities["read"]).unwrap()["canonical_body"] = json!("let forged = 1;");
        assert!(build(&forged_association).is_err());
    }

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
            "test", &mut package,
            &mut selection,
            json!([
                function("caller", call("callee")),
                function("callee", call("caller")),
                contract
            ]),
            |_| Ok(Vec::new()),
        )
        .unwrap_err();
        assert_eq!(error.code, "Conflict");
        assert_eq!(package, previous);

        let result = apply(
            "test", &mut package,
            &mut selection,
            json!([
                function("caller", call("callee")),
                function("callee", json!(["i64", 42])),
                contract
            ]),
            |_| Ok(Vec::new()),
        )
        .unwrap();
        let caller = &package.tables["functions"][&result.identities["caller"]];
        assert_eq!(
            scalar_source::body(&package, caller).unwrap()[0][1]["callee_impl_hash"],
            result.identities["callee"],
        );
        check_identities("test", &package, &selection).unwrap();
    }

    /// Author a minimal unified-profile package through the production
    /// apply path: one contract with exact request texts, one function
    /// providing it, one interface bound to the function and one declared
    /// import slot whose selected version stays outside the VersionHash.
    /// The apply stamp publishes the first selection; returns the package,
    /// the implementation, interface and contract identities.
    fn unified_stamp_fixture() -> (Package, String, String, String) {
        let mut package = Package::empty(Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        })
        .as_unified_profile()
        .unwrap();
        package
            .tables
            .get_mut("imports")
            .unwrap()
            .insert("libm:shared_library_only".into(), json!({
                "library": "libm", "type": "shared_library_only", "version": "1.2",
            }));
        let mut selection = Selection::default();
        let result = apply(
            "stamp", &mut package,
            &mut selection,
            json!([
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": [],
                 "user_request_texts": ["keep the callee total"]},
                {"op": "put_function", "id": "answer", "signature": "() -> I64",
                 "canonical_body": "{ return 42i64; }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I64", "id": "entry", "name": "stamp.I",
                 "public_contract": {"local": "plain"}},
                {"op": "put_export", "interface": {"local": "entry"},
                 "declaration": {"abi": llmlang_spg::LINUX_X86_64_C_ABI,
                     "symbol": "llmlang_c_answer"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "answer"}, "expected_implementation": null},
            ]),
            |_| Ok(Vec::new()),
        )
        .unwrap();
        (
            package,
            result.identities["answer"].clone(),
            result.identities["entry"].clone(),
            result.identities["plain"].clone(),
        )
    }

    /// Re-run the unified stamp over the current stamped selection rows.
    fn restamp(owner: &str, package: &mut Package) -> Result<()> {
        let bindings: Vec<_> = package.tables["bindings"]
            .values()
            .map(|row| {
                (
                    row["interface_hash"].as_str().unwrap().to_owned(),
                    row["arch"].as_str().unwrap().to_owned(),
                    row["os"].as_str().unwrap().to_owned(),
                    row["impl_hash"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        stamp_unified_selection(owner, package, None, bindings)
    }

    /// Every publication-version field is absent from the hashed manifest
    /// (plan items 059/061): the hashed projection carries no `version`,
    /// `version_hash` or `versionHash` member anywhere. The only `version`
    /// keys are the schema-mandated ABI profile revisions inside
    /// `target_abi_profile` (section 020), which are not publication
    /// versions, so the VersionHash cannot depend on the foreign keys it
    /// later stamps: there is no self-reference.
    fn assert_no_version_members(value: &Value, what: &str) {
        match value {
            Value::Object(fields) => {
                for (key, child) in fields {
                    if key == "target_abi_profile" {
                        // The schema-mandated ABI profile revision is not a
                        // publication version; its shape is validated by the
                        // strict manifest schema itself.
                        continue;
                    }
                    assert!(
                        key != "version" && key != "version_hash" && key != "versionHash",
                        "{what} carries the publication-version member {key}",
                    );
                    assert_no_version_members(child, what);
                }
            }
            Value::Array(rows) => {
                for row in rows {
                    assert_no_version_members(row, what);
                }
            }
            _ => {}
        }
    }

    /// The unified stamp computes the VersionHash from the unversioned
    /// projection before any foreign key exists, then stamps every selected
    /// tuple: the BINDINGS, STRUCTURE_BINDINGS and EXPORTS rows carry the
    /// computed hash, the hashed manifest carries no version fields, the
    /// hash recomputes from the stored projection bytes (no iterative
    /// hashing), and re-stamping the unchanged candidate is idempotent
    /// (plan items 059/061, U-VER-2, U-VER-5).
    #[test]
    fn unified_stamp_populates_foreign_keys_without_self_reference() {
        use llmlang_spg::selected_manifest::SelectedManifest;
        use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};

        let (mut package, answer, entry, _) = unified_stamp_fixture();
        let first = package.tables["versions"].keys().next().unwrap().clone();

        // Stage an exact structure binding outside the versioned surface:
        // the staged tuple carries no version field, and the next stamp
        // selects it and stamps it with the computed hash.
        let declaration: llmlang_spg::structure::Declaration =
            serde_json::from_value(json!({
                "name": "stamp.Address", "parents": [], "copy_policy": "copyable",
                "fields": [{"name": "port", "type": "U16"}],
            }))
            .unwrap();
        let row = exact_declaration_row(&declaration, |_| unreachable!("scalar record")).unwrap();
        let structure = row["struct_impl_hash"].as_str().unwrap().to_owned();
        let target = TargetAbiProfile { abi: llmlang_spg::LINUX_X86_64_C_ABI.into(), version: 1 };
        let layout = ExactLayout::derive_record(
            &structure,
            &declaration,
            target.clone(),
            serde_json::from_value(json!({"port": {"byte_order": "net"}})).unwrap(),
            |_| None,
        )
        .unwrap();
        let layout_hash = layout.layout_hash().to_owned();
        let type_hash = layout.type_hash().unwrap().to_owned();
        for (table, key, value) in [
            ("structures", structure.clone(), row),
            ("structure_layouts", layout_hash.clone(), json!(layout)),
            ("structure_types", type_hash.clone(),
                json!({"type_hash": type_hash, "layout_hash": layout_hash})),
            ("structure_bindings", declaration.name.clone(), json!({
                "structure_name": declaration.name, "target_abi_profile": target,
                "type_hash": type_hash,
            })),
        ] {
            package.tables.get_mut(table).unwrap().insert(key, value);
        }

        let error = restamp("other", &mut package.clone()).unwrap_err();
        assert!(error.message.contains("staged structure selection requires a local record"));
        restamp("stamp", &mut package).unwrap();
        let version_hash = package.tables["versions"].keys().next().unwrap().clone();
        assert_eq!(
            package.tables["versions"].len(), 1,
            "U-VER-1: exactly one self-verifying version row",
        );
        assert_ne!(version_hash, first, "the structure binding moved the selection");
        let version_row = &package.tables["versions"][&version_hash];
        assert_eq!(version_row["version_hash"], json!(version_hash));
        let manifest: SelectedManifest =
            serde_json::from_value(version_row["selected_manifest"].clone()).unwrap();

        // The stamped foreign keys carry the computed VersionHash (plan
        // item 061); the rows were written after the hash existed.
        let binding = package.tables["bindings"].values().next().unwrap();
        assert_eq!(binding["version_hash"], json!(version_hash), "BINDINGS row is stamped");
        assert_eq!(binding["impl_hash"], json!(answer));
        let export = package.tables["exports"].values().next().unwrap();
        assert_eq!(export["version_hash"], json!(version_hash), "EXPORTS row is stamped");
        let structure_binding = package.tables["structure_bindings"].values().next().unwrap();
        assert_eq!(
            structure_binding["version_hash"], json!(version_hash),
            "STRUCTURE_BINDINGS row is stamped",
        );
        assert_eq!(
            package.tables["structure_bindings"].keys().next().unwrap(),
            &target.binding_key(&version_hash, &declaration.name).unwrap(),
            "the stamped structure binding keys by the target ABI profile",
        );

        // No self-reference: the hashed manifest carries no version member
        // anywhere, and the hash recomputes from the stored projection
        // alone (no iterative hashing, plan item 021).
        assert_no_version_members(&version_row["selected_manifest"], "selected manifest");
        assert_eq!(
            manifest.version_hash().unwrap(),
            version_hash,
            "the recomputed VersionHash equals the row key",
        );
        assert_eq!(
            manifest.projection().unwrap(),
            version_row["selected_manifest"],
            "the stored document is the canonical projection",
        );
        assert_eq!(manifest.implementations, vec![answer.clone()]);
        assert_eq!(manifest.interfaces, vec![entry.clone()]);
        assert_eq!(
            manifest.structure_bindings.len(), 1,
            "the stamped structure binding is a manifest member",
        );
        assert!(manifest.constants.is_empty(), "a bound function publication selects no constants");
        assert_eq!(
            manifest.contract_requests.len(), 1,
            "the reached contract carries its request texts",
        );

        // Re-stamping the unchanged candidate is idempotent; re-stamping a
        // candidate whose semantic row changed recomputes the hash.
        let stamped = package.clone();
        restamp("stamp", &mut package).unwrap();
        assert_eq!(package, stamped, "the stamp is idempotent over unchanged rows");
    }

    /// Changing a contract's exact requirement texts moves the VersionHash
    /// but leaves the behavioral ContractHash untouched, and review
    /// records and verification runs never enter the hash (plan item 060,
    /// ADR-075 exclusion of the nonsemantic history).
    #[test]
    fn unified_stamp_moves_the_version_hash_only_for_request_texts() {
        let (mut package, answer, _entry, plain) = unified_stamp_fixture();
        let initial = package.tables["versions"].keys().next().unwrap().clone();

        // A new requirement text is a semantic publication change.
        let contract = package
            .tables
            .get_mut("contracts")
            .unwrap()
            .get_mut(&plain)
            .unwrap();
        contract["user_request_texts"] = json!(["keep the callee total", "inputs are finite"]);
        restamp("stamp", &mut package).unwrap();
        let requested = package.tables["versions"].keys().next().unwrap().clone();
        assert_ne!(requested, initial, "the request text set moves the VersionHash");
        assert_eq!(
            contract_identity(
                &package.manifest,
                package.tables["contracts"][&plain]["contract_kind"].as_str().unwrap(),
                &package.tables["contracts"][&plain]["state_signature"],
                std::iter::empty(),
            )
            .unwrap(),
            plain,
            "the behavioral ContractHash is unchanged by the request texts",
        );

        // Review records and verification runs are nonsemantic history.
        let contract = package
            .tables
            .get_mut("contracts")
            .unwrap()
            .get_mut(&plain)
            .unwrap();
        contract["review_records"] = json!([{"reviewer": "reviewer-1", "decision": "accept"}]);
        package
            .tables
            .get_mut("verification_obligations")
            .unwrap()
            .insert("ab".repeat(32), json!({
                "obligation_hash": "ab".repeat(32), "kind": "body_conformance",
                "caller_impl_hash": answer, "verification_context_hash": "ee".repeat(32),
            }));
        package
            .tables
            .get_mut("verification_runs")
            .unwrap()
            .insert("run-1".into(), json!({
                "run_id": "run-1", "obligation_hash": "ab".repeat(32), "status": "passed",
                "toolchain_digest": "aa".repeat(32), "checked_at": "2026-12-14T00:00:00Z",
            }));
        restamp("stamp", &mut package).unwrap();
        assert_eq!(
            package.tables["versions"].keys().next().unwrap(),
            &requested,
            "review records and verification runs do not enter the VersionHash",
        );
    }
}

#[cfg(test)]
#[path = "named_print_tests.rs"]
mod named_print_tests;
