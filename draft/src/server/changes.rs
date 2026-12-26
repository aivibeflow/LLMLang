//! Typed workspace changes and their canonical identities.
#[path = "foreign_loan.rs"]
pub(super) mod foreign_loan;
#[path = "fixed_output_diagnostic.rs"]
mod fixed_output_diagnostic;
mod checked_callback;
mod darwin_file;
pub(super) mod application_abi;

use crate::{native, native_record, scalar_source, ServerError};
use llmlang_spg::{
    authored_constant_names, authored_structure_names, content_hash,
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
    /// identities. Only the diagnostic pass needs this transient list.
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

pub(super) struct AuthoringCatalog {
    structures: StructureCatalog,
    constants: ConstantCatalog,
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
        if !matches!(rule.kind, RuleKind::Ensures) || value != super::syscall_contracts::READ_PREFIX {
            return Err(invalid("expected read_writes_prefix(dst) in an ensures rule"));
        }
    }
    let supported = predicate.is_some_and(|value| value.is_string() || value.is_boolean());
    match (rule.kind, label, predicate, supported) {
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

fn authoring_catalog(
    package: &Package, operations: &[Operation], dependencies: &[&llmlang_spg::Tables],
) -> Result<AuthoringCatalog> {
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
                let name = string(row, "name")?;
                let references = constants.entry(name.into()).or_default();
                let reference = Reference::Hash(hash.clone());
                if !references.contains(&reference) {
                    references.push(reference);
                }
            }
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
    Ok(AuthoringCatalog { structures: catalog, constants, exact_layouts: exact_layout_edition(package) })
}

impl AuthoringCatalog {
    pub(super) fn for_discovery(package: &Package, dependencies: &[&llmlang_spg::Tables]) -> Result<Self> {
        authoring_catalog(package, &[], dependencies)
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
    bind: &mut dyn FnMut(&'a Reference) -> Result<Option<String>>,
) -> Result<Option<String>> {
    use syn::visit_mut::{self, VisitMut};

    struct Constants<'a, 'b> {
        catalog: &'a ConstantCatalog,
        bind: &'b mut dyn FnMut(&'a Reference) -> Result<Option<String>>,
        error: Option<ServerError>,
        changed: bool,
    }

    impl Constants<'_, '_> {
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
        fn visit_path_mut(&mut self, path: &mut syn::Path) {
            if path.leading_colon.is_none()
                && path.segments.first().is_some_and(|part| part.ident == "constant")
                && path.segments.len() >= 3
                && path.segments.iter().all(|part| part.arguments.is_empty())
            {
                if let Err(error) = self.resolve(path) {
                    self.error.get_or_insert(error);
                }
            } else {
                visit_mut::visit_path_mut(self, path);
            }
        }
    }

    if !has_authored_constant(source)? {
        return Ok(None);
    }
    let mut body: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
    let mut visit = Constants { catalog, bind, error: None, changed: false };
    visit.visit_block_mut(&mut body);
    if let Some(error) = visit.error {
        return Err(error);
    }
    Ok(visit.changed.then(|| quote!(#body).to_string()))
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
/// A constants-only publication selects its whole constant set (plan item
/// 057); with selected definitions in place constants enter through the
/// closure.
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
    use llmlang_spg::graph_membership::{
        selected_manifest_from_graph, ExportRoot, FunctionBindingRoot, PublicationSelection,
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
    if package.tables["functions"].is_empty() {
        selection.constants = package.tables["constants"].keys().cloned().collect();
    }
    // Every declared slot belongs to the package lifecycle (U-SV-3),
    // including slots that no function currently reads.
    selection.static_variables = package.tables["static_variables"].keys().cloned().collect();
    let mut view = package.clone();
    view.tables.get_mut("versions").expect("version table").clear();
    view.tables.get_mut("bindings").expect("binding table").clear();
    view.tables.get_mut("exports").expect("export table").clear();
    view.tables
        .get_mut("structure_bindings")
        .expect("structure binding table")
        .clear();
    super::publication::prune_external_verification(&mut view);
    let graph = llmlang_spg::Graph::from_named_package(&view, Some(owner))
        .map_err(crate::validation)?;
    let manifest = selected_manifest_from_graph(&graph, &selection).map_err(crate::validation)?;
    let version_hash = manifest.version_hash().map_err(crate::validation)?;
    let projection = manifest.projection().map_err(crate::validation)?;
    package.tables.get_mut("versions").expect("version table").clear();
    package.tables.get_mut("bindings").expect("binding table").clear();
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
    insert_row(
        package,
        "versions",
        &version_hash,
        json!({"version_hash": version_hash, "selected_manifest": projection}),
    )?;
    for binding in &manifest.bindings {
        insert_row(
            package,
            "bindings",
            &format!(
                "{version_hash}:{}:{}:{}",
                binding.interface_hash, binding.arch, binding.os,
            ),
            json!({"version_hash": version_hash, "interface_hash": binding.interface_hash,
                "arch": binding.arch, "os": binding.os, "impl_hash": binding.impl_hash}),
        )?;
    }
    Ok(())
}

pub(super) fn rebuild_selection(owner: &str, package: &mut Package, selection: &Selection) -> Result<()> {
    let exports = exports(package)?;
    let structures = structure_selections(package)?;
    write_selection(owner, package, selection, &exports, &structures)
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

fn local_references<'a>(operation: &'a Operation, catalog: &'a AuthoringCatalog) -> Result<Vec<(&'a str, Table)>> {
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
                visit_authored_constants(source, &catalog.constants, &mut |reference| {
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
    package: &Package,
    signature: &str,
    scope: native::Target<'_>,
    locals: &Locals,
    catalog: &AuthoringCatalog,
) -> Result<llmlang_spg::FunctionSignature> {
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
        parsed.dependent_byte_buffers().map_err(|error| invalid(error.to_string()))?;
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

/// Read the proposed exact native package pin from the candidate's imports.
pub(super) fn pinned_native_import(package: &Package, slot: &str) -> Result<llmlang_spg::unified_imports::Import> {
    use llmlang_spg::unified_imports::{from_rows, ImportType};

    from_rows(&package.tables["imports"], false).map_err(crate::validation)?
        .into_iter().find(|import| {
            import.kind == ImportType::NativePackage && import.library == slot && import.version.is_some()
        }).ok_or_else(|| invalid(format!("operation requires an exact {slot} version pin")))
}

fn project_unified_scoped_syscall(
    package: &Package,
    parsed: &llmlang_spg::FunctionSignature,
    tail: &llmlang_spg::canonical_ast::syscall_adapter::SyscallTail,
    target: native::Target<'_>,
) -> Result<(llmlang_spg::canonical_ast::AstEnvelope, llmlang_spg::named_function_text::NamedFunctionText)> {
    if target != ("x86_64", "linux") {
        return Err(invalid("dependent read/write requires Linux x86-64 scope"));
    }
    if matches!(tail.number, 0 | 1) || !parsed.dependent_byte_buffers().map_err(crate::validation)?.is_empty() {
        tail.check_byte_transfer_signature(&parsed.typed).map_err(crate::validation)?;
    }
    let reference = pinned_package_requirement(package, "builtin", "builtin.syscall")?;
    llmlang_spg::resolve_function_signature(
        &package.manifest, &reference.function_signature_hash, llmlang_spg::primitive::SYSCALL_I64_SIGNATURE,
    ).map_err(|_| invalid("dependent read/write requires the exact registered builtin.syscall signature"))?;
    let body = super::dependent_syscall::Call::project(tail, parsed, reference.clone())?.ordinary_body(parsed)?;
    let (named, reconstructed) = llmlang_spg::named_function_text::NamedFunctionText::from_ordinary_scoped_syscall(
        tail, parsed, reference,
    ).map_err(crate::validation)?;
    if reconstructed != body {
        return Err(crate::validation("named syscall differs from its ordinary ABI projection"));
    }
    Ok((body, named))
}

/// Candidate selection only. Comments and literal contents cannot select a
/// special renderer. Each candidate still checks the original source, typed
/// signature, references and applicable contract before staging a row.
fn dispatch_identifiers(source: &str) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    let mut pending = vec![source.parse::<TokenStream>().map_err(crate::validation)?];
    while let Some(tokens) = pending.pop() {
        let mut tokens = tokens.into_iter().peekable();
        while let Some(token) = tokens.next() {
            match token {
                TokenTree::Group(group) => pending.push(group.stream()),
                TokenTree::Ident(name) => {
                    // These spellings can also be ordinary local names. Only
                    // consider the call or qualified package form for dispatch.
                    let name = name.to_string();
                    let relevant = match name.as_str() {
                        "total_scalar" | "try_arithmetic" | "write_all" => matches!(
                            tokens.peek(), Some(TokenTree::Group(args))
                                if args.delimiter() == proc_macro2::Delimiter::Parenthesis
                        ),
                        "balance_ops" | "calculator_ops" => matches!(
                            tokens.peek(), Some(TokenTree::Punct(colon))
                                if colon.as_char() == ':' && colon.spacing() == proc_macro2::Spacing::Joint
                        ),
                        _ => true,
                    };
                    if relevant {
                        names.insert(name);
                    }
                }
                TokenTree::Literal(_) | TokenTree::Punct(_) => {}
            }
        }
    }
    Ok(names)
}

/// Project an authored unified function and stage it with its semantic
/// identity. Supported named bodies also retain their formatted source.
pub(super) fn put_unified_function(
    owner: &str,
    package: &mut Package,
    parsed: &llmlang_spg::FunctionSignature,
    source: &Value,
    c_import: bool,
    provided: &str,
    (arch, os): (&str, &str),
) -> Result<String> {
    if c_import {
        return Err(invalid("a unified-profile function cannot declare a C import"));
    }
    let Some(source) = source.as_str() else {
        return Err(invalid("a unified-profile function requires a braced source body"));
    };
    let names = dispatch_identifiers(source)?;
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
    if names.contains("as_c_str") && names.contains("slice") && names.contains("match") {
        if names.contains("len") {
            let (named, ast) = llmlang_spg::named_function_text::bounded_c_str::author(parsed, source, provided)
                .map_err(crate::validation)?;
            check_exact_function_contract(package, provided)?;
            super::unified_source::check_c_str_intrinsic(package)?;
            return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(named));
        }
        let (named, ast) = llmlang_spg::named_function_text::NamedFunctionText::from_c_str_match(parsed,source)
            .map_err(crate::validation)?;
        super::unified_source::check_c_str_intrinsic(package)?;
        return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), Some(named));
    }
    if owner == "stdlib" && (arch, os) == native::LINUX_X86_64
        && ["open", "while", "read"].iter().all(|name| names.contains(*name))
        && super::memory_read::lexical::prototype(&parsed.typed)
    {
        return super::memory_read::lexical::refusal(package, parsed, source, provided);
    }
    if owner != "stdlib" && (arch,os) == native::LINUX_X86_64
        && provided == llmlang_spg::canonical_ast::memory_read::PLAIN
    {
        use llmlang_spg::named_function_text::scoped_read;
        if super::memory_read::lexical::prototype(&parsed.typed)
            && ["open","while","read"].iter().all(|name| names.contains(*name))
        {
            let refs = ["stdlib.io.open","stdlib.io.read"].map(|name| pinned_package_requirement(package,"stdlib",name))
                .into_iter().collect::<Result<Vec<_>>>()?;
            let (named, body) = scoped_read::helper(source, refs).map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if names.contains("lexical_read") && llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? == "() -> ExitStatus" {
            let pins: Vec<_> = package.tables["functions"].iter().filter(|(_,row)|
                row["canonical_body"]["body"]["kind"] == scoped_read::HELPER).collect();
            if let [(pin,_)] = pins.as_slice() {
                let (named, body) = scoped_read::entry(source, owner, pin).map_err(crate::validation)?;
                return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
            }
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
    if owner == "stdlib" && (arch, os) == ("aarch64", "macos") {
        darwin_file::check(package, parsed, source, provided)?;
    }
    if let Some(body) = checked_callback::project(package, &parsed.typed, source)? {
        let named = llmlang_spg::named_function_text::NamedFunctionText::from_checked_forward(source, parsed, &body)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if llmlang_spg::function_signature_text(&parsed.typed)
        .is_ok_and(|text| text == llmlang_spg::canonical_ast::frame_validator::SIGNATURE)
    {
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
    if owner == super::bootstrap_stdio_forward::OWNER {
        if let Some(operation) = super::bootstrap_stdio_forward::operation(source) {
            let (text, body) = if operation.acquisition_descriptor().is_some() {
                super::bootstrap_stdio_forward::acquisition_source(package, parsed, source, provided, (arch, os), operation)?
            } else {
                super::bootstrap_stdio_forward::borrowed_source(package, parsed, source, provided, (arch, os), operation)?
            };
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
        }
    }
    if (arch, os) == native::LINUX_X86_64 && provided == llmlang_spg::canonical_ast::BOOTSTRAP_LENGTH_CONTRACT
        && names.contains("stdlib") && names.contains("io")
    {
        let sig = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        if let Some(names) = llmlang_spg::canonical_ast::file_buffer::interfaces(&sig) {
            let [first, second] = names.map(|name| pinned_package_requirement(package, "stdlib", name));
            let refs = vec![first?, second?];
            let imports = llmlang_spg::unified_imports::from_rows(&package.tables["imports"], false).map_err(crate::validation)?;
            if llmlang_spg::unified_imports::selected_package_version(&imports, "stdlib").map_err(crate::validation)?
                != llmlang_spg::canonical_ast::ordinary_run_frame::OPEN_STDLIB
            {
                return Err(invalid("scoped File buffer requires the selected Linux open publication"));
            }
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_buffer(source, &sig, refs)
                .map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
    }
    if names.contains("EINTR") && names.contains("write")
        && syn::parse_str::<syn::Block>(source).is_ok_and(|block| matches!(block.stmts.get(3),
            Some(syn::Stmt::Expr(syn::Expr::While(_), None))))
        && llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? == "() -> ExitStatus"
    {
        let write = pinned_package_requirement(package, "syscalls", "syscalls.write")?;
        let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_write_loop(source, parsed, write)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if let Some(helper) = ["calculator_ops", "balance_ops"].into_iter().find(|h| names.contains(*h) && names.contains("write_all")) {
        let template = llmlang_spg::canonical_ast::stdio_entry::Numeric::template(helper).map_err(crate::validation)?;
        if template["contract"] != provided || (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("numeric entry requires its exact Linux process cases"));
        }
        let calls = template["calls"].as_array().ok_or_else(|| invalid("missing numeric roles"))?.iter()
            .map(|name| {
                let name = name.as_str().ok_or_else(|| invalid("invalid numeric role"))?;
                pinned_package_requirement(package, name.split('.').next().unwrap_or_default(), name)
            }).collect::<Result<Vec<_>>>()?;
        let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_numeric(source, helper, calls)
            .map_err(crate::validation)?;
        if named.scalar_signature.as_deref() != Some(&llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?) { return Err(invalid("wrong numeric entry signature")); }
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if names.contains("join") && names.contains("write_all")
        && llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? == "(args: LaunchArgs) -> ExitStatus"
    {
        let stdout = pinned_package_requirement(package, "stdlib", "stdlib.io.stdout")?;
        let write = pinned_package_requirement(package, "stdlib", "stdlib.io.write_all")?;
        let join = pinned_package_requirement(package, "stdlib", "stdlib.join")?;
        let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_echo(source, [stdout, write, join])
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if (arch, os) == native::LINUX_X86_64
        && (names.contains("pipe2") || names.contains("execve") || names.contains("getsockname"))
        && llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|s| s == "() -> ExitStatus")
    {
        super::application_frames::preflight(package, source)?;
    }
    if (arch, os) == native::LINUX_X86_64 && names.contains("echo")
        && llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|s| s == "() -> ExitStatus")
    {
        super::bounded_transfer::echo(package, source)?;
    }
    if names.contains("stdout") && names.contains("write_all")
        && llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? == "() -> ExitStatus"
    {
        let stdout = pinned_package_requirement(package, "stdlib", "stdlib.io.stdout")?;
        let write = pinned_package_requirement(package, "stdlib", "stdlib.io.write_all")?;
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
        if owner == llmlang_spg::canonical_ast::ordinary_run_frame::OWNER {
            super::launch_arguments::check_contract(package, provided)?;
            let body = syn::parse_str::<syn::Block>(source).map_err(crate::validation)?;
            if llmlang_spg::canonical_ast::bootstrap_launcher::check_ordinary_launch_source(&body).is_ok() {
                let (named, canonical) = super::startup_frame::ordinary_launcher::author(
                    package, parsed, &body, provided,
                )?;
                // syn drops comments. Do not let an explicitly supplied receipt
                // silently disagree with the selected local frame.
                use llmlang_spg::canonical_ast::ordinary_run_frame::Catalog;
                if Catalog::source_receipt(source).map_err(crate::validation)?
                    .is_some_and(|value| value != Catalog::Descriptor || !Catalog::descriptor_source(&named.text))
                {
                    return Err(invalid("incorrect ordinary launcher input receipt"));
                }
                return stage_unified_function(package, parsed, canonical, provided, (arch, os), Some(named));
            }
        }
        super::startup_frame::launcher_receive::preflight(owner, package, &parsed.typed, source, provided)?;
        let source = super::launch_arguments::resolve_source(package, source)?;
        super::launch_arguments::check_path_prefix(package, parameter, &source)?;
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
    if owner == llmlang_spg::canonical_ast::ordinary_run_frame::OWNER
        && super::startup_frame::project_helper::admits_shape(&parsed.typed)
    {
        let (named, body) = super::startup_frame::project_helper::author(
            package, parsed, source, provided, (arch, os),
        )?;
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
        if owner == "syscalls" && (arch, os) == native::LINUX_X86_64 && tail.main == "builtin::syscall"
            && matches!(tail.number, 7 | 293)
        {
            application_abi::preflight(package, parsed, source, provided, tail.number)?;
        }
        if tail.main == "builtin::syscall" && (dependent || matches!(tail.number, 2 | 3 | 4 | 5 | 8 | 32 | 72 | 74 | 77 | 91 | 257 | 292)) {
            if matches!(tail.number, 32 | 74 | 77 | 91 | 292) && owner != "syscalls" {
                return Err(invalid("scalar syscall requires the syscalls owner"));
            }
            let (ast, named) = project_unified_scoped_syscall(package, parsed, &tail, (arch, os))?;
            return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), Some(named));
        }
    }
    if !dependent && owner == "syscalls" {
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
        let (named, body) = super::foreign_tail::author(package, parsed, source, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if llmlang_spg::named_function_text::parametric_move::parameter(&parsed.typed).is_some() {
        let text = llmlang_spg::named_function_text::parametric_move::project(&parsed.typed, source).map_err(crate::validation)?;
        super::parent_record::check_move_contract(package, provided, (arch, os))?;
        return stage_unified_function(package, parsed, llmlang_spg::named_function_text::parametric_move::body(), provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::vector_clone_parameter(&parsed.typed).is_some() {
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("generic vector clone requires Linux x86-64 scope for its exact trap"));
        }
        let named: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let trap = pinned_package_requirement(package, "builtin", "builtin.trap")?;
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
    if owner == "stdlib" && names.contains("release")
        && llmlang_spg::named_function_text::file_close_signature(parsed)
    {
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("explicit File close requires Linux x86-64 scope"));
        }
        let reference = pinned_package_requirement(package, "syscalls", "syscalls.close")?;
        let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_close(
            source, parsed, reference,
        ).map_err(crate::validation)?;
        let empty = contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty())?;
        if provided != empty {
            return Err(invalid("owned File close requires the reviewed rule-free contract"));
        }
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if (arch, os) == native::LINUX_X86_64 && names.contains("release")
        && super::native_resource::stdio_shape::has_file_cleanup_receiver(package, &parsed.typed)?
    {
        super::native_resource::stdio_shape::check_cleanup(source)?;
        let reference = pinned_package_requirement(package, "syscalls", "syscalls.close")?;
        let import = pinned_native_import(package, "syscalls")?;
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
        let mut candidate = llmlang_spg::semantic_identity::SemanticFunction::new(
            &signature, ast, provided, arch, os,
        ).map_err(crate::validation)?;
        candidate.named_text = named;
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
    if owner == "stdlib" && parsed.typed.get("type_parameters").is_some() {
        let prototype = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        if let Some(profile) = llmlang_spg::canonical_ast::borrowed_iterators::Profile::recognize(&prototype) {
            if (arch, os) != ("", "") { return Err(invalid("expected portable sequence provider")); }
            super::unified_source::sequence_contract(package, profile, provided)?;
            let text = profile.named(source).map_err(crate::validation)?;
            return stage_unified_function(package, parsed, profile.body(), provided, (arch, os), Some(text));
        }
    }
    if owner == "libc" {
        foreign_loan::check(package, parsed, source, provided, (arch, os))?;
    }
    if owner == "libc" && names.contains("libc_task_errno_slot") {
        let prototype = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        let op = super::errno_adapter::Op::recognize(&prototype, source)
            .ok_or_else(|| invalid(format!("invalid errno prototype {prototype}")))?;
        super::errno_adapter::contract(package, op, provided, (arch, os))?;
        let calls = op.roles().into_iter().map(|role| {
            pinned_package_requirement(package, role.split('.').next().unwrap_or_default(), role)
        }).collect::<Result<Vec<_>>>()?;
        let (named, body) = op.project(source, calls).map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
    }
    if matches!(owner, "libc" | "stdlib") {
        let prototype = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
        if let Some(op) = super::byte_output::Operation::recognize(&prototype) {
            if !op.name().starts_with(&format!("{owner}.")) {
                return Err(invalid("wrong bounded output owner"));
            }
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
        || llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|sig| sig == llmlang_spg::canonical_ast::byte_join::SIGNATURE)
    {
        if owner != "stdlib" {
            return Err(invalid("byte construction requires its stdlib owner"));
        }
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
    if let Some(mode) = llmlang_spg::named_function_text::vector_call::recognize(&parsed.typed) {
        let (text, body) = llmlang_spg::named_function_text::vector_call::project(mode, source).map_err(crate::validation)?;
        super::vector_call::validate(package, &body, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if let Some(mode) = llmlang_spg::named_function_text::observation_call::recognize(&parsed.typed) {
        let (text, body) = llmlang_spg::named_function_text::observation_call::project(mode, source).map_err(crate::validation)?;
        super::observation_call::validate(package, &body, provided, (arch, os))?;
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
    if llmlang_spg::named_function_text::iterator_chain::element(&parsed.typed).is_some()
        && source.contains("call") && source.contains("Shared") {
        let (text, body) = llmlang_spg::named_function_text::iterator_chain::project(&parsed.typed, source).map_err(crate::validation)?;
        super::iterator_chain::validate(package, &body, provided, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::sum_call::candidate(&parsed.typed, source) {
        let (text, body) = super::sum_call::author(package, owner, parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if llmlang_spg::named_function_text::nominal::covers(&parsed.typed) {
        let (text, body, _) = super::structural_result::nominal::project(package, Some(owner), parsed, provided, source, (arch, os))?;
        return stage_unified_function(package, parsed, body.ast().map_err(crate::validation)?, provided, (arch, os), Some(text));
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
        if parsed.typed == stream::signature(false) || (names.contains("while") && stream::loop_signature(&parsed.typed)) {
            if owner != "stdlib" || (arch,os) != native::LINUX_X86_64 {
                return Err(crate::validation("exact read requires the scoped stdlib owner"));
            }
            let (named, body) = super::memory_read::project(package, parsed, source, provided)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if owner == "stdlib" && names.contains("while")
            && llmlang_spg::canonical_ast::file_write_all::prototype(&parsed.typed).is_some()
        {
            if (arch, os) != native::LINUX_X86_64 {
                return Err(invalid("named File write_all requires Linux x86-64 scope"));
            }
            let writer = super::write_all::writer(package)?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_write_all(source, parsed, writer)
                .map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if owner == "stdlib" && names.contains("syscalls")
            && llmlang_spg::canonical_ast::file_transfer::Mode::from_signature(&parsed.typed)
                == Some(llmlang_spg::canonical_ast::file_transfer::Mode::Write)
        {
            if (arch, os) != native::LINUX_X86_64 {
                return Err(invalid("named Linux File write requires Linux x86-64 scope"));
            }
            let reference = pinned_package_requirement(package, "syscalls", "syscalls.write")?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_transfer(source, parsed, reference)
                .map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if owner == "stdlib" && llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?
            == llmlang_spg::canonical_ast::file_open_active::signature()
        {
            let calls = ["syscalls.openat", "syscalls.stat", "syscalls.fstat"].into_iter()
                .map(|name| pinned_package_requirement(package, "syscalls", name)).collect::<Result<Vec<_>>>()?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_open(
                source, parsed, calls,
            ).map_err(crate::validation)?;
            return stage_unified_function(package, parsed, body, provided, (arch, os), Some(named));
        }
        if owner == "stdlib" && super::file_seek_diagnostic::covers(&parsed.typed, source) {
            let prepared = super::file_seek_native::authoring::prepare(
                owner, package, parsed, source, provided, (arch, os),
            )?;
            return stage_unified_function(package, parsed, prepared.candidate.canonical_body,
                provided, (arch, os), prepared.candidate.named_text);
        }
        super::structural_result::check_payloads(package, &parsed.typed)?;
        if (arch, os) == native::LINUX_X86_64 && names.contains("acquire")
            && super::native_resource::movable_stdio_result(package, &parsed.typed)?
        {
            let projection = super::native_resource::stdio_shape::check_acquisition(package, &parsed.typed, source)?;
            let reference = pinned_package_requirement(package, "syscalls", "syscalls.fcntl")?;
            let import = pinned_native_import(package, "syscalls")?;
            let (named, body) = llmlang_spg::named_function_text::NamedFunctionText::from_file_acquisition(source, parsed, reference.clone())
                .map_err(crate::validation)?;
            let signature = package.stage_function_signature(&parsed.typed).map_err(crate::validation)?;
            let mut candidate = llmlang_spg::semantic_identity::SemanticFunction::new(&signature, body, provided, arch, os)
                .map_err(crate::validation)?;
            candidate.named_text = Some(named);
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
                && rule["predicate"] == "read_writes_prefix(dst)"
        });
        if claims_read_prefix {
            if (arch, os) != native::LINUX_X86_64 {
                return Err(invalid("named Linux read Result requires Linux x86-64 scope"));
            }
            match super::read_prefix::check_linux_source(package, &parsed.typed, source) {
                Some(super::read_prefix::Proof::Proved) => {}
                Some(super::read_prefix::Proof::WritesSuffix { .. }) => {
                    return Err(invalid("read Result writes outside the successfully transferred prefix"));
                }
                None => return Err(invalid("read Result does not preserve the exact resource and outcome branches")),
            }
            let reference = pinned_package_requirement(package, "syscalls", "syscalls.read")?;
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
    let prefix_rewrite = super::unified_source::prefix_rewrite_signature(&parsed.typed)
        && package.tables["imports"].values().any(|row| row["library"] == "stdlib");
    if !prefix_rewrite && (arch, os) == native::LINUX_X86_64
        && llmlang_spg::canonical_ast::byte_program::refusal::admitted(provided)
        && llmlang_spg::function_signature_text(&parsed.typed).is_ok_and(|s|
            llmlang_spg::canonical_ast::byte_program::records::prototype(&s).is_ok())
    {
        use llmlang_spg::named_function_text::NamedFunctionText;
        let syntax: syn::Block = syn::parse_str(source).map_err(crate::validation)?;
        let tokens = syntax.to_token_stream();
        if NamedFunctionText::from_source_tokens(tokens).is_err() {
            let refs = llmlang_spg::canonical_ast::byte_program::records::vector_operations(&syntax)
                .into_iter().map(|name| pinned_package_requirement(package, "stdlib", name))
                .collect::<Result<Vec<_>>>()?;
            if let Ok((text, body)) = NamedFunctionText::from_byte_record(package, parsed, source, refs) {
                super::unified_source::byte_program_calls(package, &body)?;
                return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
            }
        }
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
        super::token_guard::resolve(package, provided, &reference)?;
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
            super::frame_layout::calls(package, provided, &calls)?;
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
            Some(llmlang_spg::canonical_ast::GuardedByteRange::BoundedInline(bytes)) =>
                Some(llmlang_spg::named_function_text::NamedFunctionText::from_inline_guarded_range(parsed, bytes)
                    .map_err(crate::validation)?),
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
        && package.tables["imports"].values().any(|row| row["library"] == "stdlib")
    {
        use llmlang_spg::named_function_text::NamedFunctionText;
        if let Ok(named) = syn::parse_str::<syn::Block>(source) {
            let tokens = named.to_token_stream();
            if let Some(named) = NamedFunctionText::from_source_tokens(tokens.clone())
                .ok()
                .filter(NamedFunctionText::has_bootstrap_emitter_shape)
            {
                if (arch, os) != native::LINUX_X86_64 {
                    return Err(invalid("the exact bootstrap byte emitter requires Linux x86-64 scope"));
                }
                let clone = pinned_package_requirement(package, "stdlib", "stdlib.to_vec")?;
                let (text, envelope) = if named.literal_choice().map_err(crate::validation)?.is_some() {
                    NamedFunctionText::from_literal_choice(tokens, parsed, clone)
                } else if named.framing_json_call().map_err(crate::validation)?.is_some() {
                    let append = pinned_package_requirement(package, "stdlib", "stdlib.extend_from_slice")?;
                    let push = pinned_package_requirement(package, "stdlib", "stdlib.push_value")?;
                    named.from_framing_json(parsed, [clone, append, push])
                } else if llmlang_spg::function_signature_text(&parsed.typed)
                    .is_ok_and(|text| text == llmlang_spg::canonical_ast::guard_projector::DISPATCH_SIGNATURE
                        || text == llmlang_spg::canonical_ast::command_dispatch::SIGNATURE)
                {
                    NamedFunctionText::from_bootstrap_dispatch(tokens, parsed, clone)
                } else {
                    let operation = if llmlang_spg::function_signature_text(&parsed.typed)
                        .is_ok_and(|text| text == llmlang_spg::canonical_ast::framing_decimal::SIGNATURE)
                    { "stdlib.push_value" } else { "stdlib.extend_from_slice" };
                    let second = pinned_package_requirement(package, "stdlib", operation)?;
                    NamedFunctionText::from_bootstrap_emitter(tokens, parsed, clone, second)
                }.map_err(crate::validation)?;
                super::bootstrap_byte_emitter::check(package, parsed, provided, &text)?;
                return stage_unified_function(package, parsed, serde_json::to_value(envelope)?,
                    provided, (arch, os), Some(text));
            }
        }
    }
    if llmlang_spg::named_function_text::NamedFunctionText::vector_concat_signature(parsed)
        && package.tables["imports"].values().any(|row| row["library"] == "stdlib")
    {
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("vector concatenation requires Linux x86-64 scope"));
        }
        let clone = pinned_package_requirement(package, "stdlib", "stdlib.to_vec")?;
        let append = pinned_package_requirement(package, "stdlib", "stdlib.extend_from_slice")?;
        use llmlang_spg::named_function_text::NamedFunctionText;
        let (text, envelope) = match NamedFunctionText::from_vector_concat(
            source, parsed, clone.clone(), append.clone(),
        ) {
            Ok(pair) => pair,
            Err(error) => {
                let push = pinned_package_requirement(package, "stdlib", "stdlib.push_value")
                    .map_err(|_| crate::validation(error))?;
                let (text, body) = NamedFunctionText::from_byte_program_refs(
                    parsed, source, vec![clone, append, push],
                ).map_err(crate::validation)?;
                check_exact_function_contract(package, provided)?;
                if !llmlang_spg::canonical_ast::byte_program::refusal::admitted(provided) {
                    return Err(invalid("unsupported byte builder contract"));
                }
                super::unified_source::byte_program_calls(package, &body)?;
                return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
            }
        };
        super::bootstrap_byte_emitter::check(package, parsed, provided, &text)?;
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
        let constant = super::bounded_byte_append::byte(&body)?;
        let ast = llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body };
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_checked_bounded_append(
            source, parsed, &ast, constant,
        ).map_err(crate::validation)?;
        return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), text);
    }
    if matches!(owner, "libc" | "stdlib") && (arch, os) == ("", "") && names.contains("total_scalar") {
        check_exact_function_contract(package, provided)?;
        let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let projection = super::scalar_source::project_canonical_source(parsed.clone(), source, edition)?;
        let ir = super::scalar_source::lower(source, edition)?;
        let (text, ast) = llmlang_spg::named_function_text::NamedFunctionText::from_portable_total(
            owner, parsed, provided, &ir,
        ).map_err(crate::validation)?;
        if serde_json::to_value(projection)? != ast["body"] {
            return Err(invalid("portable total helper changed its checked scalar body"));
        }
        return stage_unified_function(package, parsed, ast, provided, (arch, os), Some(text));
    }
    if parsed.typed["result"] == "Bool" && parsed.typed.get("type_parameters").is_some()
        && llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? == llmlang_spg::named_function_text::sequence_empty::PROTOTYPE
    {
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_empty_sequence(source, provided)
            .map_err(crate::validation)?;
        let syntax = syn::parse_str(source).map_err(crate::validation)?;
        let body = super::callable_source::project_named_byte_body(package, parsed.clone(), &syntax)?;
        let ast = llmlang_spg::named_function_text::sequence_empty::envelope();
        if body != ast.body || (arch, os) != ("", "") {
            return Err(invalid("expected a portable, shared length observation"));
        }
        return stage_unified_function(package, parsed, serde_json::to_value(ast)?, provided, (arch, os), Some(text));
    }
    if names.contains("try_arithmetic") && owner == "stdlib"
        && llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? == "<T>(value: FixedInteger<T>, other: T) -> Option<T>"
    {
        if (arch, os) != ("", "") {
            return Err(invalid("checked fixed integer arithmetic requires portable scope"));
        }
        check_exact_function_contract(package, provided)?;
        let (text, body) = llmlang_spg::named_function_text::NamedFunctionText::from_checked_integer(source, provided)
            .map_err(crate::validation)?;
        return stage_unified_function(package, parsed, body, provided, (arch, os), Some(text));
    }
    if names.contains("total_scalar") || names.contains("try_arithmetic") {
        return Err(invalid(
            "total and overflow-option unified bodies are outside this increment",
        ));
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
        if (arch, os) != native::LINUX_X86_64 {
            return Err(invalid("the exact bootstrap prefix rewrite requires Linux x86-64 scope"));
        }
        let imports = ["stdlib.to_vec", "stdlib.extend_from_slice"].into_iter().map(|name| {
            Ok((name.into(), pinned_package_requirement(package, "stdlib", name)?))
        }).collect::<Result<BTreeMap<_, _>>>()?;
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
    if llmlang_spg::named_function_text::instruction::recognizes(source) || llmlang_spg::named_function_text::simd::recognizes(&llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?, source) {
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
    let tags: Vec<(String, String)> = parameters.iter().map(|(name, kind)| {
        (name.clone(), serde_json::to_value(kind).unwrap().as_str().expect("scalar tag").to_owned())
    }).collect();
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
    // The exact direct-call catalog of the candidate's own admitted rows:
    // every pinned callee must resolve to an authorized implementation with
    // its complete required contract, and its scalar signature types every
    // argument at authoring.
    let catalog = llmlang_spg::canonical_ast::build_exact_scalar_call_catalog(
        &package.manifest,
        &package.tables["functions"],
        &package.tables["function_signatures"],
        &pins,
        (arch, os),
        exact_direct_contract_admission(package),
    ).map_err(|error| invalid(error.to_string()))?;
    let empty_requirements = llmlang_spg::canonical_ast::ScalarPackageCallCatalog::new();
    let requirements = match &requirement {
        Some(context) => context.packages(),
        None => &empty_requirements,
    };
    let body = llmlang_spg::canonical_ast::project_scalar_ir_with_references(
        &parameters, body_result, &ir, &catalog, requirements, &BTreeMap::new(),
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
        super::unified_source::counted::expand(&projected, &names, envelope.body.callable_kind)?;
    }
    if parsed.callable_kind() == llmlang_spg::CallableKind::Suspending && !envelope.scalar_package_tail() {
        return Err(invalid("stackful suspension requires an admitted fiber boundary"));
    }
    let ast = serde_json::to_value(envelope)?;
    let named_text = if parsed.typed["result"] == "I32" && pins.is_empty() && requirement.is_none() {
        syn::parse_str::<syn::Block>(source).ok().map(|named| {
            llmlang_spg::named_function_text::NamedFunctionText::from_frame_scalar(named.to_token_stream(), parsed)
        }).transpose().map_err(crate::validation)?.flatten()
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
        super::scalar_source::check_word_initializers(source, &ast)?;
    }
    stage_unified_function(package, parsed, ast, provided, (arch, os), named_text)
}

fn stage_unified_function(
    package: &mut Package, parsed: &llmlang_spg::FunctionSignature,
    ast: Value, provided: &str, (arch, os): native::Target<'_>,
    named_text: Option<llmlang_spg::named_function_text::NamedFunctionText>,
) -> Result<String> {
    // A recognized behavioral hash permits a projection, never a missing
    // or inconsistent rule preimage in the workspace.
    if provided != llmlang_spg::canonical_ast::BOOTSTRAP_LENGTH_CONTRACT
        && llmlang_spg::canonical_ast::byte_program::refusal::direct(provided)
    {
        check_exact_function_contract(package, provided)?;
    }
    let signature_hash = package
        .stage_function_signature(&parsed.typed)
        .map_err(|error| invalid(error.to_string()))?;
    let mut function = llmlang_spg::semantic_identity::SemanticFunction::new(
        &signature_hash, ast, provided, arch, os,
    ).map_err(|error| invalid(error.to_string()))?;
    function.named_text = named_text;
    let identity = function.impl_hash.clone();
    let row = function.to_row().map_err(crate::validation)?;
    // Only a proposal inside this workspace may reuse its already
    // staged spelling. Keep the actual stored row for inspection, proof
    // and discovery. Import and catalog indexing still require exact bytes.
    if let Some(existing) = package.tables["functions"].get(&identity) {
        if existing != &row
            && !super::unified_source::same_with_existing_ast(existing, &row)
            && !function.reuses_named_row(existing).unwrap_or(false)
        {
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

/// Author one unified-profile foreign declaration FUNCTIONS row (plan item
/// 102). The declaration carries exactly the ADR-073 fields (U-FN-10): a
/// native-library import policy — never a package slot — the exact symbol
/// and the C calling convention, and it resolves its exact `(library, type)`
/// row in the candidate's own IMPORTS table, so a declaration without its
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

fn put(
    owner: &str,
    package: &mut Package,
    baseline: &Package,
    operation: &Operation,
    locals: &Locals,
    catalog: &AuthoringCatalog,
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
            ..
        } => {
            check_edit(baseline, Table::Functions, previous, expected_hash)?;
            if !llmlang_spg::valid_binding_target(arch, os) {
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
            let parsed = if signature.contains("Callable") && signature.matches("->").count() > 1 {
                llmlang_spg::checked_callback::elaborate(package, signature).map_err(crate::validation)?
            } else {
                authored_signature(package, signature, scope, locals, catalog)?
            };
            if package.is_unified_profile() {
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
                let canonical_body = if let Some(source) = canonical_body.as_str().filter(|source| {
                    source.contains("constant") && (llmlang_spg::named_function_text::nominal::covers(&parsed.typed)
                        || parsed.typed["result"]["struct_impl_hash"].is_string()
                        || parsed.typed["result"]["result"][0]["struct_impl_hash"].is_string()
                        || llmlang_spg::named_function_text::record_mutation::candidate(&parsed.typed,source))
                }) {
                    resolved = visit_authored_constants(source, &catalog.constants, &mut |reference| {
                        locals.resolve(reference, Table::Constants).map(Some)
                    })?.map(Value::String);
                    resolved.as_ref().unwrap_or(canonical_body)
                } else { canonical_body };
                return put_unified_function(
                    owner, package, &parsed, &canonical_body, c_import.is_some(), &provided,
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
                if super::builtin::find_builtin(source, |name| name == super::builtin::RETIRED_LEN)?.is_some() {
                    return Err(crate::validation("builtin__len has been retired. Use slice::len"));
                }
                if let Some(name) = super::builtin::find_builtin(source, super::builtin::retired_io)? {
                    return Err(crate::validation(format!("{name} has been retired. Use stdlib.io")));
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
                    return Err(crate::validation(format!("{name} has been retired. Use libm::{interface}")));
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
                if let Some(canonical) = visit_authored_constants(source, &catalog.constants, &mut |reference| {
                    locals.resolve(reference, Table::Constants).map(Some)
                })? {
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
        Operation::PutConstant { name, kind, value, .. } => package.stage_constant(
            name, &llmlang_spg::constant::Declaration::Literal { kind: kind.clone(), value: value.clone() },
        ).map_err(crate::validation),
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

fn create_objects(
    owner: &str,
    package: &mut Package,
    baseline: &Package,
    operations: &[Operation],
    dependencies: &[&llmlang_spg::Tables],
) -> Result<Locals> {
    // Resolve all creations before applying selection operations. A request may
    // place a binding or a function before the objects it refers to.
    let mut pending = BTreeMap::new();
    let catalog = authoring_catalog(baseline, operations, dependencies)?;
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
            pending.insert(id, (operation, local_references(operation, &catalog)?));
        }
    }
    let mut remaining = BTreeMap::new();
    let mut dependents = BTreeMap::<&str, Vec<&str>>::new();
    let mut ready = BTreeSet::new();
    for (&id, (_, refs)) in &pending {
        remaining.insert(id, refs.len());
        if refs.is_empty() {
            ready.insert(id);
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
    while let Some(id) = ready.pop_first() {
        let (operation, _) = pending.remove(id).expect("pending local ID");
        let identity = put(owner, package, baseline, operation, &locals, &catalog, dependencies)?;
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
    apply_with_provider_check(owner, package, selection, operations, dependencies, |_, _| {
        Err(invalid("no builtin provider resolver"))
    })
}

pub(super) fn apply_with_provider_check<'a>(
    owner: &str,
    package: &mut Package,
    selection: &mut Selection,
    operations: Value,
    dependencies: impl FnOnce(&llmlang_spg::Manifest) -> Result<Vec<&'a llmlang_spg::Tables>>,
    mut check_builtin: impl FnMut(
        &llmlang_spg::unified_imports::Import,
        &llmlang_spg::canonical_ast::PackageCall,
    ) -> Result<super::obligations::ResolvedCall>,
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
            if !matches!((owner, name.as_str()), ("stdlib", "stdlib.File") | ("linux_net", "linux_net.SockaddrIn")))
        {
            return Err(invalid("unified exact structure selection requires local stdlib.File or linux_net.SockaddrIn"));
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
        let locals = create_objects(owner, &mut candidate, baseline, &operations, &linked)?;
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
    let locals = create_objects(owner, &mut candidate, baseline, &operations, &dependencies)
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
                stage_unified_structure_type(owner, &mut candidate, &name, &target_abi_profile, &pin, expected_type.as_deref())?;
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
        let function = &candidate.tables["functions"][implementation];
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
        current.as_ref().and_then(|(_, ty)| ty.as_str()))
}

/// Stage an admitted local layout selection for the ordinary unified publication stamp.
fn stage_unified_structure_type(
    owner: &str, package: &mut Package, name: &str, profile: &TargetAbiProfile, pin: &str,
    expected: Option<&str>,
) -> Result<()> {
    let selected = row(package, Table::StructureTypes, pin)?;
    let layout = row(package, Table::StructureLayouts, string(selected, "layout_hash")?)?;
    let record = string(layout, "struct_impl_hash")?;
    let declaration = &row(package, Table::Structures, record)?["canonical_declaration"];
    let target = serde_json::to_value(profile)?;
    let linux_sysv = profile.abi == llmlang_spg::LINUX_X86_64_C_ABI && profile.version == 1
        && layout["target_abi_profile"] == target && declaration["name"] == name;
    let selection = match (owner, name) {
        ("stdlib", "stdlib.File") => {
            if !linux_sysv || declaration["cleanup"] != "dispose"
                || declaration["resource"]["profile"] != "linux_file_descriptor" {
                return Err(invalid("File structure selection requires its exact Linux descriptor layout"));
            }
            "File type selection"
        }
        ("linux_net", "linux_net.SockaddrIn") => {
            checked_sockaddr_layout(record, declaration, layout, pin, profile)?;
            "SockaddrIn type selection"
        }
        // Only local, data-only Apple arm64 representation metadata.
        // This does not authorize a mutation, cleanup or foreign call.
        _ if profile.abi == llmlang_spg::MACOS_AARCH64_C_ABI && profile.version == 1
            && layout["target_abi_profile"] == target && declaration["name"] == name
            && name.rsplit_once('.').map(|(module, _)| module) == Some(owner)
            && declaration["cleanup"].is_null() && declaration["resource"].is_null()
            && declaration["variants"].is_null() => "local record type selection",
        _ if linux_sysv && name.rsplit_once('.').map(|(module, _)| module) == Some(owner)
            && declaration["resource"].is_null()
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

/// Resolve the local SockaddrIn selection through the declaration, ABI layout and exact type.
pub(super) fn checked_sockaddr_layout(
    record: &str, declaration: &Value, layout: &Value, pin: &str, profile: &TargetAbiProfile,
) -> Result<ExactLayout> {
    use llmlang_spg::structure::{CopyPolicy, Declaration, MemberType};
    let reject = || invalid("SockaddrIn structure selection requires its exact local Linux SysV layout");
    let declaration: Declaration = serde_json::from_value(declaration.clone())?;
    let fields = [("family", "U16"), ("port", "U16"), ("address", "U32"),
        ("padding_first", "U32"), ("padding_second", "U32")];
    if profile.abi != llmlang_spg::LINUX_X86_64_C_ABI || profile.version != 1
        || declaration.name != "linux_net.SockaddrIn" || declaration.copy_policy != CopyPolicy::Copyable
        || !declaration.parents.is_empty() || declaration.variants.is_some()
        || declaration.contract_hash.is_some() || declaration.resource.is_some()
        || declaration.cleanup.is_some() || declaration.fields.len() != fields.len()
        || !declaration.fields.iter().zip(fields).all(|(field, (name, word))|
            field.name == name && matches!(&field.kind, MemberType::Scalar(ty) if ty == word))
    {
        return Err(reject());
    }
    let expected = ExactLayout::derive_record(record, &declaration, profile.clone(), Default::default(), |_| None)
        .map_err(crate::validation)?;
    if expected.type_hash().map_err(crate::validation)? != pin || serde_json::to_value(&expected)? != *layout {
        return Err(reject());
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

/// Use the current workspace selection to type the one allowed ordinary size query.
fn prepare_local_layout_size(
    owner: &str, package: &Package, record: &str, parsed: &llmlang_spg::FunctionSignature,
    provided: &str, target: native::Target<'_>, ir: &Value,
) -> Result<(llmlang_spg::named_function_text::NamedFunctionText, llmlang_spg::canonical_ast::AstEnvelope)> {
    use llmlang_spg::canonical_ast::{ExactLayoutQuery, LayoutQueryKind, ScalarType, project_scalar_ir_with_references};
    use llmlang_spg::named_function_text::NamedFunctionText;
    if owner != "linux_net" || target != native::LINUX_X86_64
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)? != "() -> U64"
    {
        return Err(invalid("the ordinary layout size requires the local Linux x86-64 SockaddrIn prototype"));
    }
    check_exact_function_contract(package, provided)?;
    let abi = TargetAbiProfile { abi: llmlang_spg::LINUX_X86_64_C_ABI.into(), version: 1 };
    let abi_row = serde_json::to_value(&abi)?;
    let mut selections = package.tables["structure_bindings"].values().filter(|selection| {
        selection["structure_name"] == "linux_net.SockaddrIn" && selection["target_abi_profile"] == abi_row
    });
    let selection = selections.next().ok_or_else(|| invalid("missing selected local SockaddrIn layout size"))?;
    if selections.next().is_some()
        || !selection["version_hash"].as_str().is_some_and(|version| package.tables["versions"].contains_key(version))
    {
        return Err(invalid("ambiguous or unstamped local SockaddrIn selection"));
    }
    let pin = string(selection, "type_hash")?;
    let selected_type = row(package, Table::StructureTypes, pin)?;
    let layout = row(package, Table::StructureLayouts, string(selected_type, "layout_hash")?)?;
    if layout["struct_impl_hash"] != record {
        return Err(invalid("layout size must use the selected local SockaddrIn declaration"));
    }
    let declaration = &row(package, Table::Structures, record)?["canonical_declaration"];
    checked_sockaddr_layout(record, declaration, layout, pin, &abi)?;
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
        llmlang_spg::resolve_function_signature(
            &authorized.manifest, &reference.function_signature_hash, text,
        ).map_err(|error| llmlang_spg::Error::Invalid(error.to_string()))?;
        if authorized.is_unified_profile() {
            return check_exact_function_contract(authorized, &reference.required_contract_hash)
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
    if owner != llmlang_spg::canonical_ast::ordinary_run_frame::OWNER
        && package.tables["functions"].values().any(|row|
            super::startup_frame::ordinary_output::covers(row) || super::startup_frame::project_helper::covers(row) || super::startup_frame::ordinary_launcher::covers(row))
    {
        return Err(invalid("ordinary compiler projection requires its exact publication owner"));
    }
    if owner != super::startup_frame::reserved_output::OWNER
        && package.tables["functions"].values().any(super::startup_frame::reserved_output::covers)
    {
        return Err(invalid("reserved renderer requires its exact publication owner"));
    }
    if owner != llmlang_spg::named_function_text::ordinary_validator::OWNER
        && package.tables["functions"].values().any(super::frame_validator::ordinary_covers)
    {
        return Err(invalid("ordinary validator requires its exact publication owner"));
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
    fn ordinary_layout_size_authoring_retains_the_selected_type() -> Result<()> {
        const OWNER: &str = "linux_net";
        const NAME: &str = "linux_net.SockaddrIn";
        let abi = json!({"abi": llmlang_spg::LINUX_X86_64_C_ABI, "version": 1});
        let mut package = unified_package();
        let mut selection = Selection::default();
        let update = |package: &mut Package, selection: &mut Selection, ops| {
            apply(OWNER, package, selection, ops, |_| Ok(Vec::new()))
        };
        let fields = [("family", "U16"), ("port", "U16"), ("address", "U32"),
            ("padding_first", "U32"), ("padding_second", "U32")].map(|(name, ty)| json!({"name": name, "type": ty}));
        let declaration = update(&mut package, &mut selection, json!([
            {"op": "put_structure", "id": "record", "name": NAME, "fields": fields,
             "parents": [], "copy_policy": "copyable"},
            {"op": "put_contract", "id": "size_contract",
             "rules": [{"kind": "ensures", "predicate": "result == 16"}]},
        ]))?;
        let record = &declaration.identities["record"];
        let contract = &declaration.identities["size_contract"];
        let layout = update(&mut package, &mut selection, json!([
            {"op": "put_structure_layout", "id": "size_layout", "structure": record,
             "target_abi_profile": abi, "fields": []},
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
        assert_eq!(checked.proof_body().0, json!([["return", ["u64", 16]]]));
        assert_eq!(checked.premise()["type_hash"], *pin);
        assert!(resolve(&owner, row, ("aarch64", "macos")).is_err());
        let mut altered = owner.clone();
        altered.tables.get_mut("structure_bindings").unwrap().clear();
        assert!(resolve(&altered, row, native::LINUX_X86_64).is_err());
        let mut altered = owner.clone();
        altered.name = "other_owner".into();
        assert!(resolve(&altered, row, native::LINUX_X86_64).is_err());
        let mut altered = row.clone();
        altered["named_text"]["text"] = json!("{ return 16u64; }");
        assert!(resolve(&owner, &altered, native::LINUX_X86_64).is_err());
        Ok(())
    }

    #[test]
    fn named_primitive_authoring_reuses_an_exact_ast_only_row() {
        let mut package = unified_package();
        let contract = super::super::bootstrap_path::CONTRACT;
        let source = "{ builtin__trap() }";
        let signature = llmlang_spg::parse_function_signature(&package.manifest, "() -> Never").unwrap();
        let body = llmlang_spg::primitive::wrapper_body("builtin__trap", contract).unwrap();
        let hash = package.stage_function_signature(&signature.typed).unwrap();
        let archived = llmlang_spg::semantic_identity::SemanticFunction::new(&hash, body.clone(), contract, "", "").unwrap();
        let id = archived.impl_hash.clone();
        insert_row(&mut package, "functions", &id, archived.to_row().unwrap()).unwrap();
        let existing = package.tables["functions"][&id].clone();
        let named = super::super::unified_source::named_primitive(source, contract).unwrap();
        assert_eq!(
            stage_unified_function(&mut package, &signature, body, contract, ("", ""), Some(named)).unwrap(),
            id,
        );
        assert_eq!(package.tables["functions"][&id], existing);
    }

    #[test]
    fn unified_interface_requires_one_declared_prototype_and_can_pin_an_existing_signature() {
        let mut package = unified_package();
        let signature = package.stage_function_signature(&json!({"parameters":[],"result":"I32"})).unwrap();
        let historical = json!({"op":"put_interface","id":"api","name":"example.run",
            "public_contract":{"local":"plain"}});
        let stage = |package: &mut Package, interface: Value| {
            apply_imports(package, json!([{"op":"put_contract","id":"plain","rules":[]}, interface]))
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
                json!({"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                    "expected_implementation": null}),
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
            eprintln!("static first verification {}", verified["cache_stats"]);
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
            eprintln!("static second verification {}", verified["cache_stats"]);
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
            ("{ org::io::first(other, data, fd) }", "access or length operand differs"),
            ("{ org::io::shared(size, data, fd) }", "access or length operand differs"),
            ("{ org::io::first(size, data, other) }", "matching direct argument types"),
            ("{ org::io::first(size + other, data, fd) }", "direct forwarding evidence"),
            ("{ let size = other; org::io::first(size, data, fd) }", "one tail expression per block"),
            ("{ org::io::unknown(size, data, fd) }", "missing qualified package interface"),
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
            "test", &mut package,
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
    fn restamp(package: &mut Package) {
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
        stamp_unified_selection("test", package, None, bindings).unwrap();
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

        let (mut package, answer, entry, plain) = unified_stamp_fixture();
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

        restamp(&mut package);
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
        restamp(&mut package);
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
        restamp(&mut package);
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
        contract["review_records"] = json!([{"reviewer": "reviewer-1", "verdict": "accept"}]);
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
        restamp(&mut package);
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

/// A successful duplicate put can legitimately reuse a stored presentation.
/// Remove the subject first so this also checks freshly printed local names,
/// reference sidecars and ASTs against every selected named record.
#[cfg(test)]
fn reauthor_named_rows(path: &str) -> usize {
    // Match the MCP worker stack for deeply nested numerical expressions.
    let path = path.to_owned();
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || reauthor_on_worker(&path))
        .unwrap()
        .join()
        .unwrap()
}

#[cfg(test)]
fn reauthor_on_worker(path: &str) -> usize {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut checked = 0;
    let (program, _) = crate::Server::load_snapshot(&root.join(path)).unwrap();
    let mut package = program.package();
    for (pin, row) in &program.tables["functions"] {
        let sig = package.function_signature(row).unwrap();
        let source = row["named_text"]["text"].as_str().unwrap();
        package
            .tables
            .get_mut("functions")
            .unwrap()
            .remove(pin)
            .unwrap();
        let trial = if let Some(source) = source.strip_prefix('{') {
            json!(format!("{{ /* replay */ {source}"))
        } else {
            json!(format!("/* replay */ {source}"))
        };
        if row["canonical_body"]["body"]["kind"] == "file_write_all" {
            // Explicit hash literals never supply a missing local selection.
            let mut unbound = package.clone();
            let writer = &row["canonical_body"]["body"]["writer"]["reference"]["impl_hash"];
            unbound
                .tables
                .get_mut("bindings")
                .unwrap()
                .retain(|_, binding| &binding["impl_hash"] != writer);
            let rejection = put_unified_function(
                &program.name,
                &mut unbound,
                &sig,
                &trial,
                false,
                row["provided_contract_hash"].as_str().unwrap(),
                ("x86_64", "linux"),
            )
            .unwrap_err();
            assert!(rejection.message.contains("stdlib.io.write binding"));
            assert!(!unbound.tables["functions"].contains_key(pin));
        }
        let provided = row["provided_contract_hash"].as_str().unwrap();
        let scope = (row["arch"].as_str().unwrap(), row["os"].as_str().unwrap());
        let rebuilt = if let Some(declaration) = unified_foreign_body(&trial).unwrap() {
            put_unified_foreign_declaration(&mut package, &sig, declaration, provided, scope)
        } else {
            put_unified_function(
                &program.name,
                &mut package,
                &sig,
                &trial,
                false,
                provided,
                scope,
            )
        }
        .unwrap_or_else(|e| panic!("{path} {pin}: {}", e.message));
        assert_eq!(&rebuilt, pin, "{path}");
        assert_eq!(&package.tables["functions"][pin], row, "{path} {pin}");
        checked += 1;
    }
    checked
}

#[test]
#[ignore = "full wave 6 named publication replay"]
fn active_named_reauthor() {
    let paths = [
        "packages/profiles/linux-framing/builtin",
        "packages/profiles/linux-framing/syscalls",
        "packages/profiles/linux-framing/stdlib",
        "packages/bootstrap_scalar_stdio",
        "packages/bootstrap_spg_framing",
        "packages/bootstrap_rust_compiller",
    ];
    assert_eq!(
        paths.into_iter().map(reauthor_named_rows).sum::<usize>(),
        132
    );
}

#[test]
#[ignore = "wave 7 named profile replay"]
fn profile_named_reauthor() {
    reauthor_profiles(
        include_str!("../../build/server/tests/fixtures/active_named_profiles.json"),
        309,
    );
}

#[test]
fn wave9_named_reauthor() {
    reauthor_profiles(
        include_str!("../../build/server/tests/fixtures/wave9_named_profiles.json"),
        117,
    );
}

#[cfg(test)]
fn reauthor_profiles(fixture: &str, expected: usize) {
    let index: Value = serde_json::from_str(fixture).unwrap();
    let selections = index.as_object().unwrap();
    let selected: u64 = selections.values().map(|s| s["rows"].as_u64().unwrap()).sum();
    assert_eq!(selected, expected as u64);
    let mut count = 0;
    for (path, selection) in selections {
        let checked = reauthor_named_rows(path);
        assert_eq!(
            checked as u64,
            selection["rows"].as_u64().unwrap(),
            "{path}"
        );
        count += checked;
    }
    assert_eq!(count, expected);
}
