//! Deterministic repository persistence for LLMLang Semantic Program Graph tables.

pub mod unified_imports;
pub mod native_candidates;
pub mod abi_contract;
pub mod semantic_identity;
pub mod canonical_ast;
pub mod hosted_vector;
#[path = "../receipt_fields.rs"]
mod receipt_fields;
pub mod named_function_text;
pub mod primitive;
pub mod linux_review;
pub mod linux_stat;
pub mod float_literal;
pub mod float_conversion;
pub mod selected_manifest;
pub mod graph_membership;
mod c_abi;
mod atomic_type;
pub use atomic_type::{atomic_lane, atomic_type, is_atomic_constructor, AtomicLane, AtomicType};
pub use c_abi::{is_c_import, same_imported_function, c_byte_slice, c_import_slice, c_callback_record, callback_records, c_function_type, is_c_indirect_type, c_pointer_constructor, c_pointer_signature, c_pointer_type, c_scalar_type, CExport, CImport, CImportCallAbi, CImportEffect, CImportProvider, CImportLinkage, CParameter, CTypeAlias, CSignature, NamedCParameter, Padding, RecordLayout, LINUX_X86_64_C_ABI, MACOS_AARCH64_C_ABI, FOREIGN_EFFECT_RULE, FOREIGN_ABI_RULE};
pub use c_abi::CTypeAlias as CIntegerAlias;
pub mod structure;
pub mod structure_layout;
pub mod target_word;
pub mod constant;
pub mod state_contract;
mod function_case;
pub use function_case::{validate_function_case, validate_function_cases, MAX_FUNCTION_CASE_DEPTH};
mod graph;
pub use graph::*;
mod language_version;
mod record;
mod record_checks;
pub use record_checks::with_record_checks;
mod storage;
mod dispatch_stage;
use dispatch_stage::Stage;
use canonical_ast::ordinary_run_frame::Acquisition;
pub use storage::{decode_object, encode_object};
pub use record::{SchedulingEffectEvidence, SchedulingExclusionCheck, StagedFunctionRule};
use language_version::check_manifest;
pub use language_version::{
    float_kind, language_component_registry_digest, F32_LANGUAGE_VERSION, F64_LANGUAGE_VERSION,
    F80_LANGUAGE_VERSION, INITIAL_SMALL_FLOAT_LANGUAGE_VERSION, LANGUAGE_VERSION,
    supports_simd, CALLABLE_EFFECTS_LANGUAGE_VERSION, SIMD_LANGUAGE_VERSION, SMALL_FLOAT_LANGUAGE_VERSION, SUPPORTED_LANGUAGE_VERSIONS,
    UNSIGNED_LANGUAGE_VERSION,
    EXACT_LAYOUTS_LANGUAGE_VERSION,
};
mod simd_type;
pub use simd_type::{is_simd_constructor, simd_type, SimdType};
pub mod checked_callback;
pub mod capabilities;
pub mod source_profile;
pub mod checked_record_transform;
mod signature;
pub mod signature_bindings;
pub use signature::{managed_option_type, managed_read_type, ManagedReadType};
pub use signature::{
    authored_constant_names, authored_structure_names, check_forwarded_byte_buffers, function_signature_text,
    parse_authored_function_signature, parse_authored_function_signature_with_constants, parse_function_signature,
    resolve_function_signature, scalar_integer_kind, ByteBufferAccess, CallableKind,
    DependentByteBuffer, FunctionSignature,
};

pub use record::content_hash;
mod verification_certificate;
pub use verification_certificate::VerificationCertificate;
use record::{
    decode_unified_function_row, decode_unified_import_row, decode_unified_version_row, digest,
    encode_unified_function_row, encode_unified_import_row, encode_unified_version_row,
    unified_function_proto_json, unified_version_proto_json, TableRecord as Record, WireProfile,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use tempfile::{tempdir_in, NamedTempFile, TempDir};

pub const TABLES: [&str; 15] = [
    "bindings",
    "constants",
    "contract_rules",
    "contracts",
    "exports",
    "function_signatures",
    "functions",
    "interfaces",
    "structure_bindings",
    "structure_layouts",
    "structure_types",
    "structures",
    "verification_obligations",
    "verification_runs",
    "versions",
];

const HISTORICAL_MANIFEST: &str = "manifest.json";
const UNIFIED_MANIFEST: &str = "manifest.pb";
const MAGIC: &[u8; 8] = b"LLSPG\x0b\r\n";
const HEADER: u64 = 40;
const MAX_RECORD: usize = 1 << 20;
const MAX_COMPRESSED: usize = MAX_RECORD + MAX_RECORD / 255 + 16;

/// Canonical architecture and OS pairs registered by ADR-036.
pub const BUILD_TARGETS: &[(&str, &str)] = &[
    ("x86_64", "linux"),
    ("aarch64", "linux"),
    ("i686", "linux"),
    ("x86_64", "windows"),
    ("aarch64", "windows"),
    ("aarch64", "macos"),
    ("x86_64", "macos"),
    ("aarch64", "android"),
    ("armv7", "android"),
    ("x86_64", "android"),
    ("i686", "android"),
    ("aarch64", "ios"),
    ("aarch64", "ios-simulator"),
    ("x86_64", "ios-simulator"),
];

/// Source selectors are never native build targets.
pub fn source_member(arch: &str, os: &str) -> bool {
    arch.is_empty() && matches!(os, "c-lang" | "rust-lang")
}

pub fn valid_function_target(arch: &str, os: &str) -> bool {
    valid_binding_target(arch, os) || source_member(arch, os)
}

/// An empty column matches every registered value in its dimension.
pub fn valid_binding_target(arch: &str, os: &str) -> bool {
    BUILD_TARGETS
        .iter()
        .copied()
        .any(|target| target_matches((arch, os), target))
}

/// A target must match every nonempty component of a scope.
pub fn target_matches((arch, os): (&str, &str), target: (&str, &str)) -> bool {
    (arch.is_empty() || arch == target.0) && (os.is_empty() || os == target.1)
}

/// ADR-036 precedence for eligible rows. The lookup owns eligibility checks
/// and the caller supplies its diagnostic for overlapping partial bindings.
pub(crate) fn select_target_binding<T, E>(
    (arch, os): (&str, &str),
    mut lookup: impl FnMut(&str, &str) -> std::result::Result<Option<T>, E>,
    ambiguous: impl FnOnce() -> E,
) -> std::result::Result<Option<T>, E> {
    if !arch.is_empty() && !os.is_empty() {
        if let Some(exact) = lookup(arch, os)? {
            return Ok(Some(exact));
        }
    }
    let architecture = if arch.is_empty() { None } else { lookup(arch, "")? };
    let operating_system = if os.is_empty() { None } else { lookup("", os)? };
    match (architecture, operating_system) {
        (Some(_), Some(_)) => Err(ambiguous()),
        (Some(binding), None) | (None, Some(binding)) => Ok(Some(binding)),
        (None, None) => lookup("", ""),
    }
}

/// Read a function or binding's target columns.
pub fn target_scope(row: &Value) -> Result<(&str, &str)> {
    let arch = row["arch"]
        .as_str()
        .ok_or_else(|| invalid("missing or invalid arch"))?;
    let os = row["os"]
        .as_str()
        .ok_or_else(|| invalid("missing or invalid os"))?;
    if !valid_function_target(arch, os) {
        return Err(invalid("unregistered architecture or OS target"));
    }
    Ok((arch, os))
}

/// Per-file bound for package manifests, indexes and package metadata.
pub const MAX_METADATA: usize = 16 << 20;

pub type Rows = BTreeMap<String, Value>;
pub type Tables = BTreeMap<String, Rows>;
pub type Index = BTreeMap<String, u64>;
pub type Result<T> = std::result::Result<T, Error>;

/// Render a logical row with the same Protobuf JSON mapping as a text dump.
pub fn record_proto_json(manifest: &Manifest, table: &str, key: &str, row: &Value) -> Result<Value> {
    let profile = if table == "imports" || row["canonical_body"].get("foreign").is_some() {
        WireProfile::V17
    } else {
        WireProfile::for_manifest(manifest)
    };
    Ok(Record::new_for(profile, table, key, row)?.proto_json())
}

pub fn package_record_proto_json(
    manifest: &Manifest, tables: &Tables, table: &str, key: &str, row: &Value,
) -> Result<Value> {
    let profile = package_profile(manifest, tables)?;
    Ok(Record::new_for(profile, table, key, row)?.proto_json())
}

/// Render a row from an explicitly identified unified workspace, including
/// unpublished import slots. Use the same typed projection as a text dump.
pub fn unified_record_proto_json(
    manifest: &Manifest, table: &str, key: &str, row: &Value,
) -> Result<Value> {
    // A comparison can project one row under its original edition before
    // migrating the package. Only registration, graph admission and save
    // accept a whole workspace and require the unified dependency shape.
    check_manifest(manifest, SUPPORTED_LANGUAGE_VERSIONS)?;
    check_semantic_record(WireProfile::Unified, manifest, table, key, row, false)?;
    if unified_row_table(table) {
        unified_row_text(table, row)
    } else {
        Ok(Record::new_for(WireProfile::Unified, table, key, row)?.proto_json())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("unreadable Protobuf record: {0}")]
    Protobuf(prost::DecodeError),
}

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub language_version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub language_component_registry_digest: String,
    /// Dependency package name to its exact selected binding version.
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub manifest: Manifest,
    pub tables: Tables,
    /// Explicit unified-profile registration (specification section 2.4,
    /// plan item 024). The flag is never inferred from the manifest members
    /// or the table set; only `load` of a unified manifest and the explicit
    /// `as_unified_profile` constructor set it.
    unified_profile: bool,
    // A linked view has one selection per provider. Its bindings never
    // become local roots or enter the caller's stored tables.
    linked_structure_bindings: BTreeMap<String, (String, Rows)>,
}

// A workspace manifest can change after registration. Recheck its edition
// and registry even when the package has no rows or all rows are cached.
fn check_unified_manifest(manifest: &Manifest) -> Result<()> {
    check_manifest(manifest, SUPPORTED_LANGUAGE_VERSIONS)?;
    if !manifest.dependencies.is_empty() {
        return Err(invalid("a unified profile manifest cannot declare dependencies"));
    }
    Ok(())
}

impl Package {
    pub fn with_tables(manifest: Manifest, tables: Tables) -> Self {
        Self {
            manifest,
            tables,
            unified_profile: false,
            linked_structure_bindings: BTreeMap::new(),
        }
    }

    /// Register the package explicitly as a unified-profile package
    /// (plan item 024). A unified manifest prohibits dependencies (R-1), so
    /// a nonempty dependency set is rejected here as well. The unified
    /// profile carries the closed 17-table set (T-1): the 15 repository
    /// tables plus `imports` and `static_variables`, each with a dump and
    /// an index even when unused, so registration normalizes the table map
    /// to that complete set.
    pub fn as_unified_profile(mut self) -> Result<Self> {
        check_unified_manifest(&self.manifest)?;
        for table in ["imports", "static_variables"] {
            self.tables.entry(table.to_owned()).or_default();
        }
        self.unified_profile = true;
        for table in WireProfile::Unified.tables() {
            self.tables.entry(table.into()).or_default();
        }
        Ok(self)
    }

    pub fn is_unified_profile(&self) -> bool {
        self.unified_profile
    }

    pub fn empty(manifest: Manifest) -> Self {
        Self {
            manifest,
            unified_profile: false,
            linked_structure_bindings: BTreeMap::new(),
            tables: TABLES
                .into_iter()
                .map(|table| (table.into(), Rows::new()))
                .collect(),
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SaveOptions {
    pub write_text_dump: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct LoadOptions<'a> {
    pub write_text_dump: bool,
    /// A new directory outside the input package.
    pub text_dump_dir: Option<&'a Path>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackageManifest {
    profile: String,
    language_version: String,
    language_component_registry_digest: String,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
}

/// The manifest alone selects the profile. Require the matching encoding and
/// reject ambiguous inputs before inspecting any table or derived index.
fn read_manifest(path: &Path, supported_versions: &[&str]) -> Result<(Manifest, WireProfile)> {
    let historical = path.join(HISTORICAL_MANIFEST);
    let unified = path.join(UNIFIED_MANIFEST);
    if !unified.try_exists()? || historical.try_exists()? {
        return Err(invalid("only the current unified Protobuf manifest is supported"));
    }
    let manifest = storage::decode_manifest(&read_metadata(&unified)?)?;
    check_manifest(&manifest, supported_versions)?;
    check_unified_manifest(&manifest)?;
    Ok((manifest, WireProfile::Unified))
}

/// Check the closed table set on full-package reads. A single-record
/// lookup or index rebuild only needs the manifest and its own table.
fn read_package_manifest(path: &Path, supported_versions: &[&str]) -> Result<(Manifest, WireProfile)> {
    let (result, profile) = read_manifest(path, supported_versions)?;
    // Dispatch is complete before examining filenames. A complete read
    // must not silently discard another registered profile's table or
    // companion index. Historical packages may still carry unrelated files.
    let expected: std::collections::BTreeSet<&str> = profile.tables().collect();
    for entry in fs::read_dir(path)? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        let Some(table) = name.strip_suffix(".dump")
            .or_else(|| name.strip_suffix(".index.pb"))
            .or_else(|| name.strip_suffix(".index.json"))
        else { continue };
        if profile == WireProfile::Unified {
            if !expected.contains(table) {
                return Err(invalid(format!(
                    "unified profile package carries the unexpected table {table}"
                )));
            }
            if name.ends_with(".index.json") {
                return Err(invalid(format!("unexpected JSON index for unified table {table}")));
            }
        } else if WireProfile::Unified.tables().any(|registered| registered == table)
            && (!expected.contains(table) || name.ends_with(".index.pb"))
        {
            return Err(invalid(format!("{} cannot carry {name}", profile.name())));
        }
    }
    Ok((result, profile))
}

fn package_profile(manifest: &Manifest, tables: &Tables) -> Result<WireProfile> {
    // Historical in-memory inference only (rule R-4): the presence-based
    // selection stays confined to historical packages and never names the
    // unified profile.
    if tables.contains_key("imports") {
        if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
            return Err(invalid("imports require the callable-effects edition"));
        }
        Ok(WireProfile::V17)
    } else {
        Ok(WireProfile::for_manifest(manifest))
    }
}

/// Write a complete package and publish it at a new directory.
pub fn save(path: &Path, package: &Package, options: SaveOptions) -> Result<()> {
    if !package.is_unified_profile() {
        return Err(invalid("only the current unified package format is supported"));
    }
    publish(save_inner(package, options, None, || stage(path))?, path)
}

fn save_inner(
    package: &Package, options: SaveOptions, scoped: Option<&Stage<'_>>,
    directory: impl FnOnce() -> Result<TempDir>,
) -> Result<TempDir> {
    if !package.linked_structure_bindings.is_empty() {
        return Err(invalid("cannot publish a linked view as a local package"));
    }
    if scoped.is_some() && !package.is_unified_profile() {
        return Err(invalid("private dispatcher requires unified tables"));
    }
    let unified = package.is_unified_profile();
    if unified {
        check_unified_manifest(&package.manifest)?;
    } else {
        check_manifest(&package.manifest, SUPPORTED_LANGUAGE_VERSIONS)?;
    }
    // Validation, writing and reading share the exact profile-specific table
    // list (plan item 031): the unified profile publishes the complete table
    // set, so omitting any required table fails before publication, and an
    // unused table still gets an empty dump and index.
    let profile_tables: Vec<&str> = if unified {
        // The unified profile carries the closed 17-table set (T-1); the
        // historical layout check below never names the unified tables.
        if !unified_table_layout(&package.tables) {
            return Err(invalid(
                "a unified profile package must contain exactly the unified profile tables",
            ));
        }
        WireProfile::Unified.tables().collect()
    } else {
        if !valid_table_layout(&package.tables) {
            return Err(invalid(
                "package must contain exactly the repository profile tables",
            ));
        }
        package.tables.keys().map(String::as_str).collect()
    };
    check_local_rows(package, scoped)?;
    if unified {
        check_stored_graph(package, scoped)?;
    }
    let staging = directory()?;
    let profile = if unified {
        // The unified profile is explicit; it is never inferred from the
        // table set (plan items 024 and 025).
        WireProfile::Unified
    } else {
        package_profile(&package.manifest, &package.tables)?
    };
    if unified {
        write_metadata(
            File::create(staging.path().join(UNIFIED_MANIFEST))?,
            &storage::encode_manifest(&package.manifest),
        )?;
    } else {
        let manifest = PackageManifest {
            profile: profile.name().into(),
            language_version: package.manifest.language_version.clone(),
            language_component_registry_digest: package
                .manifest
                .language_component_registry_digest
                .clone(),
            dependencies: package.manifest.dependencies.clone(),
        };
        write_metadata(
            File::create(staging.path().join(HISTORICAL_MANIFEST))?,
            &json_bytes(&manifest)?,
        )?;
    }
    for table in profile_tables {
        let rows = &package.tables[table];
        let mut dump = BufWriter::new(File::create(dump_path(staging.path(), table))?);
        dump.write_all(MAGIC)?;
        let mut index = Index::new();
        let mut offset = MAGIC.len() as u64;
        let mut text = TextDump::open(staging.path(), table, options.write_text_dump)?;
        for (key, row) in rows {
            let (raw, record) = if unified && unified_row_table(table) {
                // check_local_rows already checked these exact immutable
                // imports, functions and versions as published rows before
                // staging. Encode with the same selection used for admission.
                let scope = selected_row(scoped, table, key);
                let raw = match scope {
                    Some(selected) => selected.encode_staged(key, row)?,
                    None => encode_unified_row(table, key, row)?,
                };
                (raw, None)
            } else {
                let record = Record::new_for(profile, table, key, row)?;
                check_semantic_record(profile, &package.manifest, table, key, row, true)?;
                let raw = record.encode_to_vec();
                (raw, Some(record))
            };
            if raw.len() > MAX_RECORD {
                return Err(invalid("record exceeds byte limit"));
            }
            let compressed =
                lz4::block::compress(&raw, Some(lz4::block::CompressionMode::FAST(1)), false)?;
            let hash = digest(key, row)?;
            insert_hash(&mut index, &hash, offset)?;
            dump.write_all(&(compressed.len() as u32).to_le_bytes())?;
            dump.write_all(&(raw.len() as u32).to_le_bytes())?;
            dump.write_all(&hash)?;
            dump.write_all(&compressed)?;
            offset += HEADER + compressed.len() as u64;
            text.record(|| match record {
                Some(record) => Ok(record.proto_json()),
                None => unified_row_text(table, row),
            })?;
        }
        dump.flush()?;
        text.finish()?;
        write_index(staging.path(), profile, table, &index)?;
    }
    Ok(staging)
}

/// Read all records and verify that every index describes its companion dump.
pub fn load(path: &Path, supported_versions: &[&str], options: LoadOptions<'_>) -> Result<Package> {
    record_checks::in_scope(|| load_inner(path, supported_versions, options, None, None))
}

/// Exact wire inputs consumed by a successful unified table scan. Reuse is
/// limited to the decoded package. The enclosing server metadata and feature
/// sidecar are outside the SPG tables and must be checked separately.
#[derive(Default)]
pub struct UnifiedScan {
    tables: BTreeMap<String, (Index, Vec<u8>)>,
    remaining: usize,
}

impl UnifiedScan {
    /// Record bytes during decoding, never by reopening a file after validation.
    /// Large packages continue through the ordinary streaming loader.
    pub fn load(path: &Path, versions: &[&str]) -> Result<(Package, Option<Self>)> {
        let mut scan = Self { remaining: MAX_METADATA, ..Default::default() };
        let package = record_checks::in_scope(|| {
            load_inner(path, versions, LoadOptions::default(), Some(&mut scan), None)
        })?;
        let complete = package.is_unified_profile() && scan.tables.len() == package.tables.len();
        Ok((package, complete.then_some(scan)))
    }

    pub fn matches(&self, path: &Path, versions: &[&str], manifest: &Manifest) -> Result<bool> {
        let (current, profile) = read_package_manifest(path, versions)?;
        if profile != WireProfile::Unified || &current != manifest || self.tables.is_empty() {
            return Ok(false);
        }
        for table in profile.tables() {
            let Some((index, bytes)) = self.tables.get(table) else { return Ok(false) };
            if &read_index(path, profile, table)? != index {
                return Ok(false);
            }
            let (mut file, size) = open_dump(path, table)?;
            if size != (MAGIC.len() + bytes.len()) as u64 {
                return Ok(false);
            }
            let mut buffer = [0; 8192];
            for chunk in bytes.chunks(buffer.len()) {
                file.read_exact(&mut buffer[..chunk.len()])?;
                if &buffer[..chunk.len()] != chunk {
                    return Ok(false);
                }
            }
            if file.read(&mut buffer[..1])? != 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn load_inner(
    path: &Path,
    supported_versions: &[&str],
    options: LoadOptions<'_>,
    mut capture: Option<&mut UnifiedScan>,
    scoped: Option<&Stage<'_>>,
) -> Result<Package> {
    let (manifest, profile) = record_checks::measure("read manifest", || read_package_manifest(path, supported_versions))?;
    if scoped.is_some() && profile != WireProfile::Unified {
        return Err(invalid("expected unified dispatcher package"));
    }
    let text = if options.write_text_dump {
        let destination = options
            .text_dump_dir
            .ok_or_else(|| invalid("missing text dump directory"))?;
        let parent = fs::canonicalize(parent(destination))?;
        if parent.starts_with(fs::canonicalize(path)?) {
            return Err(invalid(
                "text dump directory must be outside the input package",
            ));
        }
        Some((stage(destination)?, destination))
    } else {
        None
    };
    let mut tables = Tables::new();
    for table in profile.tables() {
        let expected = record_checks::measure("read index", || read_index(path, profile, table))?;
        let mut rows = Rows::new();
        let mut output = TextDump::open(
            text.as_ref().map_or(path, |(stage, _)| stage.path()),
            table,
            text.is_some(),
        )?;
        let observed = record_checks::measure("scan dump", || {
            scan(path, &manifest, profile, table, Some(&mut output), capture.as_deref_mut(), scoped,
                 tables.get("function_signatures"), |frame| {
                rows.insert(frame.key, frame.row);
                Ok(())
            })
        })?;
        if expected != observed {
            return Err(invalid(format!("{table}: index does not describe dump")));
        }
        output.finish()?;
        tables.insert(table.into(), rows);
    }
    let package = Package::with_tables(manifest, tables);
    let unified = profile == WireProfile::Unified;
    let package = Package {
        unified_profile: unified,
        ..package
    };
    check_local_rows(&package, scoped)?;
    if unified {
        record_checks::measure("stored graph", || check_stored_graph(&package, scoped))?;
    } else if WireProfile::for_manifest(&package.manifest) == WireProfile::V16
        && package.manifest.dependencies.is_empty()
    {
        Graph::from_package(&package)?;
    }
    if let Some((staging, destination)) = text {
        publish(staging, destination)?;
    }
    Ok(package)
}

/// The unified tables whose rows are encoded and decoded by the dedicated
/// row codecs instead of the historical records (rules R-3 and R-5).
fn unified_row_table(table: &str) -> bool {
    matches!(table, "imports" | "functions" | "versions")
}

fn encode_unified_row(table: &str, key: &str, row: &Value) -> Result<Vec<u8>> {
    match table {
        "imports" => encode_unified_import_row(key, row),
        "functions" => encode_unified_function_row(key, row),
        "versions" => encode_unified_version_row(key, row),
        _ => Err(invalid(format!("unknown SPG table {table}"))),
    }
}

fn decode_unified_row(table: &str, raw: &[u8], signatures: Option<&Rows>) -> Result<(String, Value)> {
    match table {
        "imports" => decode_unified_import_row(raw),
        "functions" => match signatures {
            Some(rows) => record::decode_function_with_signatures(raw, None, Acquisition::Signatures(rows)),
            None => decode_unified_function_row(raw),
        },
        "versions" => decode_unified_version_row(raw),
        _ => Err(invalid(format!("unknown SPG table {table}"))),
    }
}

/// The text projection of a unified row. IMPORTS keeps its canonical logical
/// row, whose members equal the message's Protobuf JSON names; FUNCTIONS and
/// VERSIONS render their nested Protobuf fields as logical documents
/// (specification section 5.9).
fn unified_row_text(table: &str, row: &Value) -> Result<Value> {
    match table {
        "imports" => Ok(row.clone()),
        "functions" => unified_function_proto_json(row),
        "versions" => unified_version_proto_json(row),
        _ => Err(invalid(format!("unknown SPG table {table}"))),
    }
}

fn check_semantic_record(
    profile: WireProfile,
    manifest: &Manifest,
    table: &str,
    key: &str,
    row: &Value,
    published: bool,
) -> Result<()> {
    check_semantic_record_in(profile, manifest, table, key, row, published, None)
}

fn check_semantic_record_in(
    profile: WireProfile,
    manifest: &Manifest,
    table: &str,
    key: &str,
    row: &Value,
    published: bool,
    scope: Option<&crate::hosted_vector::SelectedDispatch>,
) -> Result<()> {
    function_case::check_row(table, row, profile == WireProfile::Unified)?;
    if matches!(table, "contract_rules" | "verification_obligations") && row["kind"] == "function_case" {
        function_case::check_profile(profile == WireProfile::Unified, manifest)?;
    }
    if table == "verification_obligations" && row["kind"] == "internal_lemma"
        && (profile != WireProfile::Unified || manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION)
    {
        return Err(invalid("internal lemma requires the unified callable-effects profile"));
    }
    if profile == WireProfile::Unified {
        match table {
            "imports" => {
                // The unified IMPORTS row is the canonical flat `Import`
                // keyed by `(library, type)`; unknown or excluded columns fail
                // the strict deserialization. The caller states the package
                // state. A stored unified package is published, so
                // a native_package row must carry its selected version
                // (U-IMP-3), while an in-memory workspace candidate may still
                // be unresolved until selection.
                let import = crate::unified_imports::Import::from_row(key, row)?;
                return crate::unified_imports::validate_imports(
                    std::slice::from_ref(&import), published,
                );
            }
            "interfaces" => {
                crate::semantic_identity::UnifiedInterface::from_row(key, row)?;
                return Ok(());
            }
            "function_signatures" => {
                let text = row["function_signature_content"].as_str()
                    .ok_or_else(|| invalid("missing function signature content"))?;
                return resolve_function_signature(manifest, key, text)?.check_unified_declaration();
            }
            "functions" => {
                // The unified FUNCTIONS row carries its full identity
                // preimage: the strict row parse rejects unknown or excluded
                // columns, and the re-derivation recomputes BodyHash from the
                // carried envelope and ImplHash from the identity inputs
                // (U-FN-2, U-FN-3). A substituted hash or a tampered body,
                // including a foreign declaration with an unsupported calling
                // convention, fails closed (U-FN-9, U-FN-10). Reference
                // resolution stays with graph admission (U-FN-8).
                let function = crate::semantic_identity::SemanticFunction::parse_row(key, row)?;
                if let Some(selected) = scope {
                    selected.encode_staged(key, row)?;
                } else {
                    function.validate()?;
                }
                if crate::named_function_text::scoped_read::covers(&function.canonical_body) {
                    if published || manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.provided_contract_hash != canonical_ast::memory_read::plain_contract()
                    {
                        return Err(invalid("scoped Result candidate cannot be published"));
                    }
                    let sig = function.named_text.as_ref().and_then(|n| n.scalar_signature.as_deref())
                        .ok_or_else(|| invalid("missing named scoped Result signature"))?;
                    resolve_function_signature(manifest, &function.function_signature_hash, sig)?;
                }
                // C follows the selected target. Other conventions require a
                // concrete target even for an unstamped or cached record.
                if let Some(name) = function.canonical_body["foreign"]["callingConvention"]
                    .as_str()
                    .filter(|&name| name != abi_contract::C_CALLING_CONVENTION)
                {
                    let scope = (function.arch.as_str(), function.os.as_str());
                    let target = structure_layout::TargetAbiProfile::for_native_target(scope)?;
                    abi_contract::declared_convention(&target.abi, name, &manifest.language_version)?;
                }
                crate::named_function_text::floating::check_scope(&function, &manifest.language_version)?;
                let reserved_renderer = function.named_text.as_ref().is_some_and(|text| text.is_reserved_renderer());
                if reserved_renderer {
                    crate::named_function_text::check_reserved_record(manifest, &function)?;
                }
                if function.named_text.as_ref().is_some_and(|text| text.counted_renderer_signature().is_some()) {
                    return Err(invalid("functions: counted renderer is available only for comparison"));
                }
                if let Some(signature) = function.named_text.as_ref().and_then(|text| text.scalar_signature.as_deref()) {
                    let signature = resolve_function_signature(manifest, &function.function_signature_hash, signature)?;
                    signature.check_unified_implementation()?;
                }
                canonical_ast::syscall_adapter::check_admission(&function.canonical_body)?;
                canonical_ast::file_release::check_admission(manifest, &function)?;
                canonical_ast::file_close::check_admission(manifest, &function)?;
                if named_function_text::shared_forward::covers(&function.canonical_body)
                    && (manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || !valid_binding_target(&function.arch, &function.os)
                        || function.named_text.as_ref().and_then(|t| t.package_references.first())
                            .is_none_or(|r| r.function_signature_hash != function.function_signature_hash))
                {
                    return Err(invalid("shared forwarding requires the exact declaration in a registered native scope"));
                }
                if function.canonical_body["body"]["kind"] == named_function_text::sum_call::KIND
                    && (manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || !valid_binding_target(&function.arch, &function.os)
                        || function.named_text.is_none())
                {
                    return Err(invalid("generic sum calls require named callable-effects source in a registered native scope"));
                }
                if (named_function_text::record_call::method_tail(&function.canonical_body)
                    || matches!(function.canonical_body["body"]["kind"].as_str(), Some(named_function_text::nominal::KIND | named_function_text::transaction::KIND | named_function_text::managed_read::KIND | named_function_text::managed::KIND | named_function_text::record_sum::KIND | named_function_text::record_mutation::KIND | named_function_text::parent_record::KIND | named_function_text::record_call::KIND)))
                    && (manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none())
                {
                    return Err(invalid("record mutation requires a named Linux x86-64 callable-effects function"));
                }
                let stream = function.canonical_body["body"]["kind"] == canonical_ast::dispatch::KIND;
                if stream || function.canonical_body["body"]["kind"] == canonical_ast::file_buffer::KIND {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || !(function.provided_contract_hash == canonical_ast::empty_length_contract()
                            || stream && canonical_ast::dispatch::assurance::admitted(&function.provided_contract_hash,
                                function.canonical_body["body"]["launch"] == true))
                    {
                        return Err(invalid("File buffer requires a named Linux x86-64 function with a supported contract"));
                    }
                    let named = function.named_text.as_ref().ok_or_else(|| invalid("missing File buffer text"))?;
                    if stream {
                        canonical_ast::dispatch::decode(&function.canonical_body)?;
                    } else {
                        canonical_ast::file_buffer::decode(&function.canonical_body)?;
                    }
                    let acquisition = canonical_ast::ordinary_run_frame::Acquisition::Body(&function.canonical_body);
                    if named.project_resolved(&function.provided_contract_hash, &function.body_hash, acquisition)?
                        != function.canonical_body
                    {
                        return Err(invalid("changed File buffer projection"));
                    }
                    let sig = named.scalar_signature.as_deref().ok_or_else(|| invalid("missing File buffer signature"))?;
                    resolve_function_signature(manifest, &function.function_signature_hash, sig)?;
                }
                if function.canonical_body["body"]["kind"] == canonical_ast::ordinary_run_frame::KIND {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none()
                    {
                        return Err(invalid("functions: ordinary run_frame requires a named Linux x86-64 record"));
                    }
                    resolve_function_signature(manifest, &function.function_signature_hash,
                        canonical_ast::ordinary_run_frame::SIGNATURE)?;
                }
                if function.canonical_body["body"]["kind"] == canonical_ast::ordinary_project_helper::KIND {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none()
                    {
                        return Err(invalid("functions: project_helper requires a named Linux x86-64 record"));
                    }
                    resolve_function_signature(manifest, &function.function_signature_hash,
                        canonical_ast::ordinary_project_helper::SIGNATURE)?;
                }
                if function.canonical_body["body"]["kind"] == canonical_ast::ordinary_launcher::KIND {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none()
                    {
                        return Err(invalid("functions: ordinary launcher requires a named Linux x86-64 record"));
                    }
                    resolve_function_signature(manifest, &function.function_signature_hash,
                        canonical_ast::ordinary_launcher::SIGNATURE)?;
                }
                if function.canonical_body["body"]["kind"] == canonical_ast::byte_program::KIND {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || !crate::canonical_ast::byte_program::refusal::admitted(&function.provided_contract_hash)
                        || ((function.canonical_body["body"]["program"]["vectors"].is_array() || function.canonical_body["body"]["program"]["record"].is_object()) && function.arch.is_empty())
                        || !matches!((function.arch.as_str(), function.os.as_str()), ("", "") | ("x86_64", "linux"))
                    {
                        return Err(invalid("byte program requires a supported contract and active portable or Linux x86-64 scope"));
                    }
                    let prototype = function.named_text.as_ref().filter(|text| text.is_byte_program())
                        .and_then(|text| text.scalar_signature.as_deref())
                        .ok_or_else(|| invalid("missing byte program named record"))?;
                    resolve_function_signature(manifest, &function.function_signature_hash, prototype)?;
                }
                if let Some(profile) = canonical_ast::borrowed_iterators::Profile::decode(&function.canonical_body) {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || !function.arch.is_empty() || !function.os.is_empty() || function.named_text.is_none() {
                        return Err(invalid("sequence provider requires portable named text"));
                    }
                    // The exact named prototype was resolved against its hash above.
                    // Its parameter slots must select this same closed operation.
                    let declaration = function.named_text.as_ref()
                        .and_then(|named| named.scalar_signature.as_deref())
                        .and_then(canonical_ast::borrowed_iterators::Declaration::parse)
                        .ok_or_else(|| invalid("missing sequence provider signature"))?;
                    if declaration.profile.operation != profile.operation
                        || declaration.profile.body() != function.canonical_body
                    {
                        return Err(invalid("changed sequence provider operation"));
                    }
                }
                if function.canonical_body["body"]["kind"] == canonical_ast::file_open_active::KIND {
                    use canonical_ast::file_open_active as open;
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.provided_contract_hash != open::open_contract()
                    {
                        return Err(invalid(
                            "File open requires exact named Linux scope and contract",
                        ));
                    }
                    let text = function.named_text.as_ref().and_then(|named| named.scalar_signature.as_deref())
                        .ok_or_else(|| invalid("missing File open prototype"))?;
                    let signature = resolve_function_signature(manifest, &function.function_signature_hash, text)?;
                    if !open::matches_signature(&signature.typed)?
                        || signature.typed["result"]["result"][0]["struct_impl_hash"] != open::record(&function.canonical_body)?
                    {
                        return Err(invalid("File open differs from the named prototype"));
                    }
                }
                canonical_ast::foreign_tail::check_admission(manifest, &function)?;
                canonical_ast::file_seek_active::check_admission(manifest, &function)?;
                if canonical_ast::bootstrap_stdio_forward::ordinary(&function.canonical_body).is_some() {
                    let forward = canonical_ast::bootstrap_stdio_forward::Forward::from_body(&function.canonical_body)?;
                    // The named operation fixes the exact forwarding prototype.
                    // Archive checks also bind its retained public signature.
                    let prototype = function.named_text.as_ref().and_then(|named| named.scalar_signature.as_deref())
                        .ok_or_else(|| invalid("missing concrete bootstrap stdio signature"))?;
                    let concrete = resolve_function_signature(manifest, &function.function_signature_hash, prototype)?;
                    forward.check_concrete(&concrete.typed)?;
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none()
                        || function.provided_contract_hash != canonical_ast::bootstrap_stdio_forward::stdio_contract()
                    {
                        return Err(invalid("functions: ordinary bootstrap stdio requires named Linux source and exact prototype and contract"));
                    }
                }
                if function.canonical_body["body"]["kind"] == canonical_ast::bootstrap_stdio_forward::KIND {
                    return Err(invalid("functions: active bootstrap stdio forward is available only for comparison"));
                }
                if matches!(function.canonical_body["body"]["kind"].as_str(), Some("checked_c_string" | canonical_ast::byte_join::KIND))
                    && (manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none())
                {
                    return Err(invalid("functions: checked byte construction requires exact named Linux x86-64 source"));
                }
                if function.canonical_body["body"]["kind"] == canonical_ast::hosted::KIND {
                    let text = function.named_text.as_ref().ok_or_else(|| invalid("missing hosted execution text"))?;
                    if (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || canonical_ast::hosted::replay(text)? != function.canonical_body
                    {
                        return Err(invalid("hosted execution requires named Linux x86-64 scope"));
                    }
                    resolve_function_signature(manifest, &function.function_signature_hash,
                        text.scalar_signature.as_deref().ok_or_else(||invalid("missing hosted signature"))?)?;
                    for reference in &text.package_references {
                        let name = canonical_ast::hosted::registration(&reference.qualified_interface)
                            .ok_or_else(|| invalid("missing hosted registration"))?;
                        primitive::reference(&name, &reference.required_contract_hash)?;
                        resolve_function_signature(manifest, &reference.function_signature_hash,
                            primitive::hosted_signature(&name).unwrap())?;
                    }
                }
                if function.canonical_body["body"]["kind"] == canonical_ast::errno_adapter::KIND {
                    let (op, _) = canonical_ast::errno_adapter::Op::decode(&function.canonical_body)?;
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none() {
                        return Err(invalid("errno operation requires named Linux x86-64 source"));
                    }
                    resolve_function_signature(manifest, &function.function_signature_hash, op.signature())?;
                }
                if let Some(op) = canonical_ast::byte_output::Operation::decode(&function.canonical_body) {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none() {
                        return Err(invalid("bounded output requires exact named Linux x86-64 source"));
                    }
                    resolve_function_signature(manifest, &function.function_signature_hash, op.prototype())?;
                }
                canonical_ast::file_acquisition::check_admission(manifest, &function)?;
                if matches!(function.canonical_body["body"]["kind"].as_str(), Some("stdio_entry" | "literal_write_loop")) {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || function.named_text.is_none()
                    {
                        return Err(invalid("hosted stdio entry requires exact named Linux x86-64 source"));
                    }
                    let prototype = if function.canonical_body["body"]["kind"] == "stdio_entry" {
                        canonical_ast::stdio_entry::StdioEntry::from_body(&function.canonical_body)?.prototype()
                    } else { "() -> ExitStatus" };
                    resolve_function_signature(manifest, &function.function_signature_hash, prototype)?;
                }
                if function.canonical_body["body"]["kind"] == "file_write_all"
                    && (manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux") || function.named_text.is_none())
                {
                    return Err(invalid("functions: File write_all requires exact named Linux x86-64 source"));
                }
                if canonical_ast::file_transfer::Mode::from_body(&function.canonical_body).is_some()
                    && (manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux") || function.named_text.is_none())
                {
                    return Err(invalid("functions: File transfer requires exact named Linux x86-64 source"));
                }
                canonical_ast::dependent_call::check_admission(&function)?;
                if published && canonical_ast::dependent_call::scoped_abi_reference(&function.canonical_body).is_some()
                    && (manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux"))
                {
                    return Err(invalid("scoped ABI publication requires the callable-effects profile on Linux x86-64"));
                }
                canonical_ast::fixed_integer_comparison::check_admission(manifest, &function)?;
                if canonical_ast::direct_call::comparison_remainder(&function.canonical_body) {
                    return Err(invalid("functions: U8 and USize remainders are comparison-only"));
                }
                if canonical_ast::direct_call::comparison_positive_stride(&function.canonical_body) {
                    return Err(invalid("functions: positive-stride measures are comparison-only"));
                }
                let body = &function.canonical_body["body"];
                if (body.get("callable_form").is_none() || body["callable_form"] == "ordinary")
                    && body["statements"].as_array().is_some_and(|statements| {
                        matches!(statements.as_slice(), [statement]
                            if statement["kind"] == "return" && statement["value"]["kind"] == "layout_query")
                    })
                {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                        || !function.named_text.as_ref().is_some_and(|text| {
                            matches!(text.scalar_references.as_slice(),
                                [crate::named_function_text::ScalarReference::LayoutSize { .. }])
                        })
                    {
                        return Err(invalid("functions: ordinary layout size requires exact named Linux x86-64 source"));
                    }
                    resolve_function_signature(manifest, &function.function_signature_hash, "() -> U64")?;
                }
                if canonical_ast::direct_call::comparison_checked_capacity(&function.canonical_body) {
                    return Err(invalid("functions: checked capacity pairs are comparison-only"));
                }
                if canonical_ast::direct_call::comparison_checked_stride_join(&function.canonical_body) {
                    return Err(invalid("functions: checked stride USize joins are comparison-only"));
                }
                let specialized = canonical_ast::package_call::contains_specialization(&function.canonical_body);
                let source = source_member(&function.arch, &function.os);
                let prefix_rewrite = specialized && manifest.language_version == CALLABLE_EFFECTS_LANGUAGE_VERSION
                    && (source || (function.arch.as_str(), function.os.as_str()) == ("x86_64", "linux"))
                    && serde_json::from_value::<canonical_ast::AstEnvelope>(function.canonical_body.clone())
                        .is_ok_and(|ast| canonical_ast::prefix_rewrite::requirements(&ast.body).is_some());
                // Only the sealed whole-body replay above can supply this
                // signature. Its current named form is not the legacy emitter.
                let scoped_dispatch = scope.is_some();
                if scoped_dispatch {
                    if !source || !specialized || manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || function.provided_contract_hash != canonical_ast::empty_length_contract() {
                        return Err(invalid("invalid scoped dispatcher boundary"));
                    }
                    resolve_function_signature(manifest, &function.function_signature_hash,
                        canonical_ast::row_projector::SIGNATURE)?;
                }
                let source_emitter = source && specialized
                    && manifest.language_version == CALLABLE_EFFECTS_LANGUAGE_VERSION
                    && function.provided_contract_hash == canonical_ast::empty_length_contract()
                    && function.named_text.as_ref().is_some_and(|text| matches!(text.link_join(), Ok(Some(_)))
                        || matches!(text.link_validator(), Ok(Some(_)))
                        || matches!(text.checked_source_windows(), Ok(Some(_)))
                        || matches!(text.decimal_emitter_calls(), Ok(Some(_))));
                let bootstrap_emitter = source_emitter || specialized && manifest.language_version == CALLABLE_EFFECTS_LANGUAGE_VERSION
                    && (function.arch.as_str(), function.os.as_str()) == ("x86_64", "linux")
                    && function.named_text.as_ref().is_some_and(|text| text.has_bootstrap_emitter_shape());
                if function.canonical_body["body"]["result"].as_str().is_some_and(|result| result.starts_with("Result<Record_")) {
                    let text = function.named_text.as_ref()
                        .ok_or_else(|| invalid("owned record Result requires named body text"))?;
                    if text.record_outcome_body()?.is_none() {
                        return Err(invalid("owned record Result requires its exact move body"));
                    }
                }
                let launch_arguments = function.canonical_body["body"]["parameters"] == serde_json::json!(["LaunchArgs"])
                    && function.canonical_body["body"]["kind"] != canonical_ast::ordinary_launcher::KIND;
                if launch_arguments {
                    if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                    {
                        return Err(invalid("LaunchArgs requires callable-effects Linux x86-64 scope"));
                    }
                    let text = function.named_text.as_ref()
                        .ok_or_else(|| invalid("LaunchArgs requires a named dispatch body"))?;
                    resolve_function_signature(manifest, &function.function_signature_hash,
                        &text.launch_arguments_signature()?)?;
                }
                let frame_layout = if let Some(text) = function.named_text.as_ref() {
                    if let Some((layout, calls)) = text.frame_layout_body()? {
                        if source {
                            let pins = canonical_ast::source_layout_pins(&function.os)?;
                            if calls.each_ref().map(|c| c.impl_hash.as_str()) != pins
                                || serde_json::to_value(layout)? != function.canonical_body {
                                return Err(invalid("frame layout changed its member providers or body"));
                            }
                        } else if calls[0].impl_hash != canonical_ast::portable_frame_stride() {
                            return Err(invalid("source layout requires its own member scope"));
                        }
                        if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
                            return Err(invalid("frame layout requires callable-effects types"));
                        }
                        resolve_function_signature(
                            manifest, &function.function_signature_hash, &text.frame_layout_signature()?,
                        )?;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                let ordinary_validator = function.named_text.as_ref()
                    .is_some_and(crate::named_function_text::ordinary_validator::recognizes);
                if ordinary_validator {
                    crate::named_function_text::ordinary_validator::check_manifest(manifest)?;
                    resolve_function_signature(manifest, &function.function_signature_hash,
                        function.named_text.as_ref().and_then(|text| text.scalar_signature.as_deref())
                            .ok_or_else(|| invalid("missing validator declaration"))?)?;
                }
                if !scoped_dispatch && !prefix_rewrite && !bootstrap_emitter && !launch_arguments && !frame_layout && !reserved_renderer
                    && !ordinary_validator
                    && canonical_ast::direct_call::comparison_only(&function.canonical_body)
                    && !serde_json::from_value::<canonical_ast::AstEnvelope>(function.canonical_body.clone())
                        .is_ok_and(|ast| canonical_ast::GuardedByteRange::check(&ast.body).is_some()
                            || (function.named_text.is_some()
                                && ast.body == crate::named_function_text::token_scan_body())
                            || function.named_text.as_ref().is_some_and(|text| text.has_checked_borrowed_shape()))
                {
                    return Err(invalid("functions: borrowed direct calls and byte sequence comparisons are comparison-only"));
                }
                if prefix_rewrite {
                    resolve_function_signature(
                        manifest, &function.function_signature_hash, canonical_ast::prefix_rewrite::SIGNATURE,
                    )?;
                }
                if bootstrap_emitter {
                    resolve_function_signature(
                        manifest, &function.function_signature_hash,
                        &function.named_text.as_ref().expect("named emitter").bootstrap_emitter_signature()?,
                    )?;
                }
                let byte_builder = specialized
                    && function.canonical_body["body"]["kind"] == canonical_ast::byte_program::KIND
                    && (function.arch.as_str(), function.os.as_str()) == ("x86_64", "linux")
                    && !canonical_ast::byte_program::vectors(&function.canonical_body)?.is_empty()
                    && function.named_text.as_ref().is_some_and(|text| text.is_byte_program());
                if specialized && !scoped_dispatch && !prefix_rewrite && !bootstrap_emitter && !reserved_renderer && !byte_builder && !stream
                    && !crate::named_function_text::shared_call::admissible(manifest, &function)?
                {
                    return Err(invalid("functions: specialized package calls are comparison-only"));
                }
                if matches!(function.canonical_body["body"]["kind"].as_str(), Some("generic_vector_extend" | "generic_vector_clone" | "generic_vector_push"))
                    && (manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION || function.named_text.is_none())
                {
                    return Err(invalid("generic vector operations require their named callable-effects bodies"));
                }
                if source && (function.named_text.is_none() || (!scoped_dispatch && !prefix_rewrite && !source_emitter
                    && function.canonical_body["body"]["kind"] != "generic_vector_clone"
                    && !(manifest.language_version == CALLABLE_EFFECTS_LANGUAGE_VERSION
                        && function.provided_contract_hash == canonical_ast::empty_length_contract()
                        && function.named_text.as_ref().is_some_and(|text| frame_layout || ordinary_validator || text.is_borrowed_parser() || text.is_stored_token_guard() || text.is_token_decimal()
                            || text.frame_leaf().is_some_and(|body| serde_json::to_value(body).is_ok_and(|v|
                                v == function.canonical_body["body"]))))))
                {
                    return Err(invalid("unsupported source-only function body"));
                }
                if function.canonical_body["body"]["kind"] == "generic_vector_clone"
                    && !source && (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
                {
                    return Err(invalid("generic vector clone requires Linux x86-64 scope for its exact trap"));
                }
                return primitive::check_function(manifest, &function);
            }
            "versions" => {
                // The unified VERSIONS row is self-verifying: the strict
                // two-column parse rejects the historical version and
                // binding_hash columns (U-VER-1), the recomputation hashes
                // the canonical logical projection and rejects any
                // substitution (U-VER-2), and the document must be the
                // canonical projection under the strict schema (U-VER-3).
                // The selected profile equals the package manifest's
                // language_version (U-VER-4). Once the local rows resolve,
                // graph admission validates the full publication closure
                // on both the package and graph read paths (U-VER-5..7).
                let row: record::SelectedVersionRow = serde_json::from_value(row.clone())
                    .map_err(|error| invalid(format!("versions: {error}")))?;
                if row.version_hash != key {
                    return Err(invalid("versions: row key does not match primary key columns"));
                }
                let (selected, bytes) = record::parse_unified_selected_manifest(
                    &row.selected_manifest,
                )?;
                if crate::selected_manifest::version_hash_bytes(&bytes) != row.version_hash {
                    return Err(invalid(
                        "versions: version hash does not match the carried manifest",
                    ));
                }
                if selected.profile != manifest.language_version {
                    return Err(invalid(
                        "versions: selected manifest profile does not match the package manifest",
                    ));
                }
                return Ok(());
            }
            "static_variables" => {
                // Validate the logical columns and reconstruct the physical key.
                // Named graph admission separately checks the explicit owner.
                return record::validate_unified_static_variable(key, row);
            }
            _ => {}
        }
    }
    if table == "function_signatures" {
        let text = row["function_signature_content"]
            .as_str()
            .ok_or_else(|| invalid("missing function signature content"))?;
        let signature = resolve_function_signature(manifest, key, text)?;
        crate::signature_bindings::require_concrete(&signature)?;
    } else if table == "imports" {
        c_abi::check_import_row(manifest, key, &row["provider"])?;
    } else if table == "constants" {
        if !constant::supports(&manifest.language_version) {
            return Err(invalid("constants require the SIMD or callable-effects edition"));
        }
        let name = row["name"].as_str().ok_or_else(|| invalid("missing constant name"))?;
        constant::validate_row(key, name, &row["canonical_declaration"])?;
    }
    Ok(())
}

fn check_stored_graph(package: &Package, scoped: Option<&Stage<'_>>) -> Result<()> {
    if let Some(stage) = scoped {
        stage.check(package)?;
    }
    Graph::check_stored_publication(package, scoped.map(|s| s.selected))
}

fn selected_row<'a>(scoped: Option<&Stage<'a>>, table: &str, key: &str)
    -> Option<&'a hosted_vector::SelectedDispatch>
{
    scoped.map(|s| s.selected).filter(|s| table == "functions" && key == s.function().impl_hash)
}

fn check_local_rows(package: &Package, scoped: Option<&Stage<'_>>) -> Result<()> {
    constant::validate_names(package.tables["constants"].values())?;
    if let Some(imports) = package.tables.get("imports") {
        if package.is_unified_profile() {
            // The unified IMPORTS table holds canonical flat rows keyed by
            // `(library, type)`; a stored package is published (U-IMP-3).
            crate::unified_imports::from_rows(imports, true)?;
        } else {
            for (key, row) in imports {
                c_abi::check_import_row(&package.manifest, key, &row["provider"])?;
            }
        }
    }
    if package.is_unified_profile() {
        // The unified FUNCTIONS and VERSIONS rows re-derive their identity
        // from the carried preimage; the historical import and signature
        // resolution below never sees a unified row (rules R-3 and R-5).
        let functions = &package.tables["functions"];
        for (key, row) in functions {
            check_semantic_record_in(WireProfile::Unified, &package.manifest, "functions", key, row,
                true, selected_row(scoped, "functions", key))?;
            if canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]).is_some() {
                canonical_ast::bootstrap_stdio_forward::Forward::check_ordinary_archive(package, key, row)?;
            }
            if row["canonical_body"]["body"]["kind"] == canonical_ast::errno_adapter::KIND {
                let (_, calls) = canonical_ast::errno_adapter::Op::decode(&row["canonical_body"])?;
                let edges = package.tables["verification_obligations"].values()
                    .filter(|e| e["kind"] == "call_compatibility" && e["caller_impl_hash"] == *key);
                if edges.count() != calls.len() || calls.iter().any(|call| {
                    !package.tables["imports"].values().any(|r| r["library"] == call.package_slot
                        && r["type"] == "native_package" && r["version"].is_string())
                }) { return Err(invalid("errno operation requires pinned imports and complete call obligations")); }
            }
            if row["canonical_body"]["body"]["kind"] == "literal_write_loop" {
                let op = canonical_ast::write_loop::WriteLoop::from_body(&row["canonical_body"])?;
                package.retained_function_signature(&op.write.function_signature_hash)?
                    .check_descriptor_transfer(ByteBufferAccess::Read)?;
                let mut edges = package.tables["verification_obligations"].values()
                    .filter(|e| e["kind"] == "call_compatibility" && e["caller_impl_hash"] == *key);
                if !package.tables["imports"].values().any(|r| r["library"] == op.write.package_slot && r["type"] == "native_package" && r["version"].is_string())
                    || !edges.next().is_some_and(|e| e["caller_required_contract_hash"] == op.write.required_contract_hash)
                    || edges.next().is_some() {
                    return Err(invalid("literal write requires its pinned syscall and one call obligation"));
                }
            }
            if row["canonical_body"]["body"]["kind"] == "stdio_entry" {
                canonical_ast::stdio_entry::StdioEntry::check_archive(package, key, row)?;
            }
            canonical_ast::memory_read::check_archive(package, key, row)?;
            if canonical_ast::file_write_all::FileWriteAll::covers(row) {
                let operation = canonical_ast::file_write_all::FileWriteAll::from_body(&row["canonical_body"])?;
                let writer = functions.get(&operation.writer.impl_hash)
                    .ok_or_else(|| invalid("File write_all requires its local writer"))?;
                let mut edges = package.tables["verification_obligations"].values().filter(|edge| {
                    edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == key.as_str()
                });
                if writer["provided_contract_hash"] != operation.writer.required_contract_hash
                    || canonical_ast::file_transfer::Mode::from_body(&writer["canonical_body"]) != Some(canonical_ast::file_transfer::Mode::Write)
                    || target_scope(writer)? != ("x86_64", "linux")
                    || !edges.next().is_some_and(|edge| edge["callee_impl_hash"] == operation.writer.impl_hash
                        && edge["caller_required_contract_hash"] == operation.writer.required_contract_hash)
                    || edges.next().is_some()
                {
                    return Err(invalid("File write_all requires the exact writer and one local call obligation"));
                }
            }
            if let Some(close) = canonical_ast::file_release::FileRelease::close_requirement(&row["canonical_body"])? {
                canonical_ast::file_release::check_archive(package, key, &close)?;
            }
            if let Some(close) = canonical_ast::owned_file_close_requirement(&row["canonical_body"])? {
                canonical_ast::file_close::check_archive(package, key, &close)?;
            }
            if row["canonical_body"]["body"]["kind"] == canonical_ast::file_open_active::KIND {
                canonical_ast::file_open_active::check_archive(package, key, row)?;
            }
            if row["canonical_body"]["body"]["kind"] == canonical_ast::foreign_tail::KIND {
                canonical_ast::foreign_tail::check_archive(package, key, row)?;
            }
            if row["canonical_body"]["body"]["kind"] == canonical_ast::file_seek_active::KIND {
                canonical_ast::file_seek_active::check_archive(package, key, row)?;
            }
            if row["canonical_body"]["body"]["kind"] == "file_acquisition" {
                let acquisition = canonical_ast::file_acquisition::FileAcquisition::from_body(&row["canonical_body"])?;
                canonical_ast::file_acquisition::check_archive(package, key, &acquisition)?;
            }
            if canonical_ast::file_transfer::Mode::from_body(&row["canonical_body"]).is_some() {
                let read = canonical_ast::file_transfer::FileTransfer::from_body(&row["canonical_body"])?;
                read.check_archive(package, key, row)?;
            }
            if let Some(reference) = canonical_ast::dependent_call::scoped_abi_reference(&row["canonical_body"]) {
                let has_pin = package.tables["imports"].values().any(|import| {
                    import["library"] == reference["package_slot"] && import["type"] == "native_package"
                        && import["version"].is_string()
                });
                let mut edges = package.tables["verification_obligations"].values().filter(|edge| {
                    edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == key.as_str()
                });
                if !has_pin || !edges.next().is_some_and(|edge| {
                    edge["caller_required_contract_hash"] == reference["required_contract_hash"]
                }) || edges.next().is_some() {
                    return Err(invalid("scoped ABI archive requires a pinned import and one primitive call obligation"));
                }
            }
        }
        let versions = &package.tables["versions"];
        for (key, row) in versions {
            check_semantic_record(WireProfile::Unified, &package.manifest, "versions", key, row, true)?;
        }
        // The static variable name is unique in the owning package
        // (U-SV-1, ADR-062), and each row passes the strict table rules.
        let mut static_names = std::collections::BTreeSet::new();
        for (key, row) in &package.tables["static_variables"] {
            check_semantic_record(
                WireProfile::Unified, &package.manifest, "static_variables", key, row, true,
            )?;
            let name = row["name"].as_str().expect("validated static variable name");
            if !static_names.insert(name) {
                return Err(invalid(format!("duplicate static variable name {name}")));
            }
        }
        return Ok(());
    }
    for function in package.tables["functions"].values() {
        let import = package.c_import(function)?;
        // The resolved graph checks signatures supplied by dependencies.
        if package.manifest.dependencies.is_empty()
            || function["function_signature_hash"]
                .as_str()
                .is_some_and(|hash| package.tables["function_signatures"].contains_key(hash))
        {
            let signature = package.function_signature(function)?;
            if let Some(import) = import {
                import.check_signature(&signature)?;
            }
        }
    }
    Ok(())
}

/// Check the complete prototype table before resolving a retained package call.
fn function_signatures_for(path: &Path, manifest: &Manifest, profile: WireProfile, table: &str) -> Result<Option<Rows>> {
    if profile != WireProfile::Unified || table != "functions" {
        return Ok(None);
    }
    let mut rows = Rows::new();
    let index = scan(path, manifest, profile, "function_signatures", None, None, None, None, |frame| {
        rows.insert(frame.key, frame.row);
        Ok(())
    })?;
    if index != read_index(path, profile, "function_signatures")? {
        return Err(invalid("function_signatures: index does not describe dump"));
    }
    Ok(Some(rows))
}

/// Rebuild a table index from a fully verified dump and replace it atomically.
pub fn rebuild_index(path: &Path, supported_versions: &[&str], table: &str) -> Result<Index> {
    let (manifest, profile) = read_manifest(path, supported_versions)?;
    check_table(profile, table)?;
    let mut constant_names = std::collections::BTreeSet::new();
    let signatures = function_signatures_for(path, &manifest, profile, table)?;
    let index = scan(path, &manifest, profile, table, None, None, None, signatures.as_ref(), |frame| {
        if table == "constants" {
            let name = frame.row["name"].as_str().expect("validated constant name");
            if !constant_names.insert(name.to_owned()) {
                return Err(invalid(format!("duplicate constant name {name}")));
            }
        }
        Ok(())
    })?;
    write_index(path, profile, table, &index)?;
    Ok(index)
}

/// Read a record by Content Hash without decoding preceding records.
/// The cache, when supplied, provides candidates which are verified before use.
pub fn load_record(
    path: &Path,
    supported_versions: &[&str],
    table: &str,
    hash: &str,
    cache: Option<&BTreeMap<String, (String, Value)>>,
) -> Result<Option<(String, Value)>> {
    let (manifest, profile) = read_manifest(path, supported_versions)?;
    check_table(profile, table)?;
    check_hash(hash)?;
    let index = read_index(path, profile, table)?;
    let Some(&offset) = index.get(hash) else {
        return Ok(None);
    };
    // Use the same wire projection for cached and indexed rows. Inline functions
    // need no other dump. Retained calls must resolve against this package.
    let decode = |raw: &[u8]| match table {
        "functions" => record::decode_function_with_lookup(raw, None, Acquisition::Unresolved, || {
            function_signatures_for(path, &manifest, profile, table)
        }),
        _ => decode_unified_row(table, raw, None),
    };
    if let Some((key, row)) = cache.and_then(|cache| cache.get(hash)) {
        check_semantic_record(profile, &manifest, table, key, row, true)?;
        let encoded = if profile == WireProfile::Unified && unified_row_table(table) {
            encode_unified_row(table, key, row)?
        } else {
            Record::new_for(profile, table, key, row)?.encode_to_vec()
        };
        if encoded.len() > MAX_RECORD || hex::encode(digest(key, row)?) != hash {
            return Err(invalid(
                "cached record content hash mismatch or invalid size",
            ));
        }
        // A cached logical body can supply types that the wire row must
        // resolve from the current package's retained call prototypes.
        if profile == WireProfile::Unified && table == "functions" {
            let (decoded_key, decoded_row) = decode(&encoded)?;
            if &decoded_key != key || &decoded_row != row {
                return Err(invalid("cached function differs from its retained projection"));
            }
            return Ok(Some((decoded_key, decoded_row)));
        }
        if table != "constants" {
            return Ok(Some((key.clone(), row.clone())));
        }
    }
    let (mut dump, size) = open_dump(path, table)?;
    dump.seek(SeekFrom::Start(offset))?;
    let frame = read_frame(&mut dump, &manifest, profile, offset, size, table, None, None, None, decode)?;
    if hex::encode(frame.hash) != hash {
        return Err(invalid("indexed offset points to a different record"));
    }
    Ok(Some((frame.key, frame.row)))
}

struct Frame {
    key: String,
    row: Value,
    hash: [u8; 32],
    next: u64,
}

fn open_dump(path: &Path, table: &str) -> Result<(BufReader<File>, u64)> {
    let file = File::open(dump_path(path, table))?;
    let size = file.metadata()?.len();
    let mut stream = BufReader::new(file);
    let mut magic = [0; MAGIC.len()];
    stream.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(invalid(format!("{table}: invalid dump magic")));
    }
    Ok((stream, size))
}

fn read_frame(
    stream: &mut impl Read,
    manifest: &Manifest,
    profile: WireProfile,
    offset: u64,
    size: u64,
    table: &str,
    text: Option<&mut TextDump>,
    capture: Option<&mut Vec<u8>>,
    scoped: Option<&Stage<'_>>,
    decode: impl FnOnce(&[u8]) -> Result<(String, Value)>,
) -> Result<Frame> {
    if offset < MAGIC.len() as u64 || size.saturating_sub(offset) < HEADER {
        return Err(invalid("frame header outside dump"));
    }
    let mut lengths = [0; 8];
    let mut hash = [0; 32];
    stream.read_exact(&mut lengths)?;
    stream.read_exact(&mut hash)?;
    let compressed = u32::from_le_bytes(lengths[..4].try_into().unwrap()) as usize;
    let raw = u32::from_le_bytes(lengths[4..].try_into().unwrap()) as usize;
    if !(1..=MAX_COMPRESSED).contains(&compressed)
        || !(1..=MAX_RECORD).contains(&raw)
        || compressed as u64 > size - offset - HEADER
    {
        return Err(invalid("invalid frame length"));
    }
    let mut block = vec![0; compressed];
    stream.read_exact(&mut block)?;
    if let Some(bytes) = capture {
        bytes.extend_from_slice(&lengths);
        bytes.extend_from_slice(&hash);
        bytes.extend_from_slice(&block);
    }
    let raw_bytes = lz4::block::decompress(&block, Some(raw as i32))?;
    if raw_bytes.len() != raw {
        return Err(invalid("decompressed record size mismatch"));
    }
    let (key, row) = if profile == WireProfile::Unified && unified_row_table(table) {
        // Rule R-3: the unified reader decodes its row-bridge tables with
        // the unified codecs alone, never with the historical records.
        let selected = scoped.filter(|s| table == "functions" && s.matches(&raw_bytes))
            .map(|s| s.selected);
        let (key, row) = match selected {
            Some(s) => s.reopen_staged(&raw_bytes)?,
            None => decode(&raw_bytes)?,
        };
        check_semantic_record_in(profile, manifest, table, &key, &row, true, selected)?;
        if digest(&key, &row)? != hash {
            return Err(invalid("record content hash mismatch"));
        }
        if let Some(text) = text {
            text.record(|| unified_row_text(table, &row))?;
        }
        (key, row)
    } else {
        let (record, key, row) = Record::parse_for(profile, table, &raw_bytes)?;
        check_semantic_record(profile, manifest, table, &key, &row, true)?;
        if digest(&key, &row)? != hash {
            return Err(invalid("record content hash mismatch"));
        }
        if let Some(text) = text {
            text.record(|| Ok(record.proto_json()))?;
        }
        (key, row)
    };
    Ok(Frame {
        key,
        row,
        hash,
        next: offset + HEADER + compressed as u64,
    })
}

fn scan(
    path: &Path,
    manifest: &Manifest,
    profile: WireProfile,
    table: &str,
    mut text: Option<&mut TextDump>,
    capture: Option<&mut UnifiedScan>,
    scoped: Option<&Stage<'_>>,
    signatures: Option<&Rows>,
    mut record: impl FnMut(Frame) -> Result<()>,
) -> Result<Index> {
    let (mut dump, size) = open_dump(path, table)?;
    let capture = capture.filter(|scan| profile == WireProfile::Unified && size <= scan.remaining as u64);
    let mut bytes = Vec::new();
    let mut offset = MAGIC.len() as u64;
    let mut index = Index::new();
    let mut previous = String::new();
    while offset < size {
        let frame = read_frame(
            &mut dump, manifest, profile, offset, size, table, text.as_deref_mut(),
            capture.is_some().then_some(&mut bytes), scoped,
            |raw| decode_unified_row(table, raw, signatures),
        )?;
        if frame.key <= previous {
            return Err(invalid("duplicate or unordered record key"));
        }
        previous.clone_from(&frame.key);
        insert_hash(&mut index, &frame.hash, offset)?;
        offset = frame.next;
        record(frame)?;
    }
    if let Some(scan) = capture {
        scan.remaining -= size as usize;
        scan.tables.insert(table.to_owned(), (index.clone(), bytes));
    }
    Ok(index)
}

fn insert_hash(index: &mut Index, hash: &[u8; 32], offset: u64) -> Result<()> {
    if index.insert(hex::encode(hash), offset).is_some() {
        return Err(invalid("duplicate record content hash"));
    }
    Ok(())
}

pub fn valid_table_layout(tables: &Tables) -> bool {
    tables.len() == TABLES.len() + usize::from(tables.contains_key("imports"))
        && TABLES.iter().all(|table| tables.contains_key(*table))
}

/// The closed 17-table set of the unified profile (T-1, specification
/// section 4.1): the 15 repository tables plus `imports` and
/// `static_variables`. A historical package with a static-variables table
/// is not a unified package and never passes this check.
pub fn unified_table_layout(tables: &Tables) -> bool {
    tables.len() == TABLES.len() + 2
        && TABLES.iter().all(|table| tables.contains_key(*table))
        && tables.contains_key("imports")
        && tables.contains_key("static_variables")
}

fn check_table(profile: WireProfile, table: &str) -> Result<()> {
    if !profile.tables().any(|candidate| candidate == table) {
        return Err(invalid(format!("unknown SPG table {table}")));
    }
    Ok(())
}

/// Validate the repository spelling of a SHA-256 digest.
pub fn check_hash(hash: &str) -> Result<()> {
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(invalid("invalid content hash"));
    }
    Ok(())
}

/// Read one package metadata file under the current implementation budget.
/// State journals and table payloads use separate readers.
pub fn read_metadata(path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)?
        .take((MAX_METADATA + 1) as u64)
        .read_to_end(&mut data)?;
    if data.len() > MAX_METADATA {
        return Err(invalid("metadata exceeds byte limit"));
    }
    Ok(data)
}

fn dump_path(path: &Path, table: &str) -> std::path::PathBuf {
    path.join(format!("{table}.dump"))
}

fn index_path(path: &Path, profile: WireProfile, table: &str) -> std::path::PathBuf {
    let extension = if profile == WireProfile::Unified { "pb" } else { "json" };
    path.join(format!("{table}.index.{extension}"))
}

fn json_bytes(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn write_metadata(mut output: impl Write, bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_METADATA {
        return Err(invalid("metadata exceeds byte limit"));
    }
    output.write_all(bytes)?;
    Ok(())
}

fn read_index(path: &Path, profile: WireProfile, table: &str) -> Result<Index> {
    let data = read_metadata(&index_path(path, profile, table))?;
    let index = if profile == WireProfile::Unified {
        storage::decode_index(&data)?
    } else {
        let index: Index = serde_json::from_slice(&data)?;
        if json_bytes(&index)? != data {
            return Err(invalid(format!("{table}: noncanonical index")));
        }
        index
    };
    for (hash, &offset) in &index {
        check_hash(hash)?;
        if offset < MAGIC.len() as u64 {
            return Err(invalid(format!("{table}: invalid frame offset")));
        }
    }
    Ok(index)
}

fn write_index(path: &Path, profile: WireProfile, table: &str, index: &Index) -> Result<()> {
    let bytes = if profile == WireProfile::Unified {
        storage::encode_index(index)?
    } else {
        json_bytes(index)?
    };
    let mut file = NamedTempFile::new_in(path)?;
    write_metadata(&mut file, &bytes)?;
    file.persist(index_path(path, profile, table))
        .map_err(|error| error.error)?;
    Ok(())
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn stage(path: &Path) -> Result<TempDir> {
    if path.symlink_metadata().is_ok() {
        return Err(invalid(format!(
            "destination already exists: {}",
            path.display()
        )));
    }
    Ok(tempdir_in(parent(path))?)
}

fn publish(staging: TempDir, destination: &Path) -> Result<()> {
    // Reserve the name exclusively. On Unix rename then replaces our empty directory.
    fs::create_dir(destination)?;
    if let Err(error) = fs::rename(staging.path(), destination) {
        let _ = fs::remove_dir(destination);
        return Err(error.into());
    }
    Ok(())
}

struct TextDump(Option<BufWriter<File>>, bool);

impl TextDump {
    fn open(path: &Path, table: &str, enabled: bool) -> Result<Self> {
        let mut output = None;
        if enabled {
            let mut file = BufWriter::new(File::create(path.join(format!("{table}.json")))?);
            file.write_all(b"[")?;
            output = Some(file);
        }
        Ok(Self(output, true))
    }

    /// Render a validated row only when a text dump was requested.
    fn record(&mut self, project: impl FnOnce() -> Result<Value>) -> Result<()> {
        if let Some(output) = &mut self.0 {
            let text = project()?;
            if !self.1 {
                output.write_all(b",")?;
            }
            output.write_all(b"\n")?;
            serde_json::to_writer(output, &text)?;
            self.1 = false;
        }
        Ok(())
    }

    fn finish(self) -> Result<()> {
        if let Some(mut output) = self.0 {
            if !self.1 {
                output.write_all(b"\n")?;
            }
            output.write_all(b"]\n")?;
            output.flush()?;
        }
        Ok(())
    }
}
