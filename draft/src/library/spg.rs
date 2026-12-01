//! Deterministic repository persistence for LLMLang Semantic Program Graph tables.

mod graph;
pub use graph::*;
mod layout;
mod language_version;
mod record;
use language_version::check_manifest;
pub use layout::{
    derive_c_layout, scalar_field_layout, DerivedLayout, FieldPlacement,
};
pub use language_version::{
    float_kind, language_component_registry_digest, F32_LANGUAGE_VERSION, F64_LANGUAGE_VERSION,
    F80_LANGUAGE_VERSION, INITIAL_SMALL_FLOAT_LANGUAGE_VERSION, LANGUAGE_VERSION,
    SIMD_LANGUAGE_VERSION, SMALL_FLOAT_LANGUAGE_VERSION, STRUCTURE_LANGUAGE_VERSION,
    SUPPORTED_LANGUAGE_VERSIONS, UNSIGNED_LANGUAGE_VERSION,
};
mod simd_type;
pub use simd_type::{is_simd_constructor, simd_type, SimdType};
mod signature;
pub use signature::{
    decode_v9_signature, function_signature_text, parse_function_signature,
    resolve_function_signature, scalar_integer_kind, FunctionSignature,
};
mod protocol;
pub use protocol::{
    callable_compatible, decode_slot_signature, protocol_identity,
    protocol_implementation_identity, self_descriptor, self_mode_of, substitute_self,
    validate_qualified_protocol_name, ProtocolSlot, SelfMode,
};
mod structure;
pub use structure::{
    canonicalize_declaration, canonicalize_type_descriptor, member_kind, selection_digest,
    structure_declaration_hash, structure_identity_hash, structure_layout_hash, structure_reference,
    structure_reference_hash, structure_type_hash, supports_structures, validate_identifier,
    validate_qualified_name, validate_representation_requirements, validate_scalar_field_type,
    validate_structure_hash, CopyPolicy, FieldAccess, StructureCatalog, StructureDeclaration,
    StructureField, StructureIdentities, StructureParent, StructureResolver, StructureSummary,
    STRUCT_AGGREGATE_KIND,
};

pub use record::content_hash;
use record::{digest, TableRecord as Record};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use tempfile::{tempdir_in, NamedTempFile, TempDir};

pub const TABLES: [&str; 15] = [
    "bindings",
    "contract_rules",
    "contracts",
    "function_signatures",
    "functions",
    "interfaces",
    "protocol_implementations",
    "protocols",
    "structure_bindings",
    "structure_layouts",
    "structure_types",
    "structures",
    "verification_obligations",
    "verification_runs",
    "versions",
];

/// The table set of the published scalar-plus-structures profile. The
/// supported reader still loads packages that declare it (ADR-054: keep old
/// readers on the formats they support, and keep the supported reader able
/// to read earlier formats).
pub const TABLES_V10: [&str; 13] = [
    "bindings",
    "contract_rules",
    "contracts",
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

const PROFILE_V10: &str = "llmlang.spg.tables.v10";
/// The current repository profile. It extends the published profile with the
/// ADR-054 dynamic-protocol tables (`protocols`, `protocol_implementations`);
/// a reader that only knows the earlier profile reports its format boundary
/// for manifests that declare this one.
const PROFILE: &str = "llmlang.spg.tables.v11";

/// The table set one repository profile declares, or `None` for a profile
/// this reader does not support (the reader's format boundary).
pub fn profile_tables(profile: &str) -> Option<&'static [&'static str]> {
    match profile {
        PROFILE_V10 => Some(&TABLES_V10),
        PROFILE => Some(&TABLES),
        _ => None,
    }
}

/// The repository profile a package's table set is published under. Saving
/// keeps an unaffected earlier edition at its own profile and writes the
/// current profile only once the protocol tables carry rows.
fn profile_of(tables: &Tables) -> Result<&'static str> {
    const SETS: [(&str, &[&str]); 2] = [(PROFILE_V10, &TABLES_V10), (PROFILE, &TABLES)];
    for (profile, set) in SETS {
        if tables.keys().map(String::as_str).eq(set.iter().copied()) {
            return Ok(profile);
        }
    }
    Err(invalid(
        "package must contain exactly one supported repository profile table set",
    ))
}
const MANIFEST: &str = "manifest.json";
const MAGIC: &[u8; 8] = b"LLSPG\x0a\r\n";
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

/// Read a function or binding's target columns.
pub fn target_scope(row: &Value) -> Result<(&str, &str)> {
    let arch = row["arch"]
        .as_str()
        .ok_or_else(|| invalid("missing or invalid arch"))?;
    let os = row["os"]
        .as_str()
        .ok_or_else(|| invalid("missing or invalid os"))?;
    if !valid_binding_target(arch, os) {
        return Err(invalid("unregistered architecture or OS target"));
    }
    Ok((arch, os))
}
const MAX_METADATA: usize = 16 << 20;

pub type Rows = BTreeMap<String, Value>;
pub type Tables = BTreeMap<String, Rows>;
pub type Index = BTreeMap<String, u64>;
pub type Result<T> = std::result::Result<T, Error>;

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
    /// Dependency name to exact package identity as interpreted by the caller.
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub manifest: Manifest,
    pub tables: Tables,
}

impl Package {
    pub fn empty(manifest: Manifest) -> Self {
        Self {
            manifest,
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

fn read_profile(path: &Path, supported_versions: &[&str]) -> Result<(Manifest, &'static [&'static str])> {
    let manifest: PackageManifest = serde_json::from_slice(&read_metadata(&path.join(MANIFEST))?)?;
    let Some(tables) = profile_tables(&manifest.profile) else {
        return Err(invalid("unsupported repository profile"));
    };
    let result = Manifest {
        language_version: manifest.language_version,
        language_component_registry_digest: manifest.language_component_registry_digest,
        dependencies: manifest.dependencies,
    };
    check_manifest(&result, supported_versions)?;
    Ok((result, tables))
}

/// Write a complete package and publish it at a new directory.
pub fn save(path: &Path, package: &Package, options: SaveOptions) -> Result<()> {
    check_manifest(&package.manifest, &[&package.manifest.language_version])?;
    // The profile follows the package's exact table set: an unaffected
    // earlier edition keeps its published profile, a package with the
    // current set is written under the current profile.
    let profile = profile_of(&package.tables)?;
    check_local_signatures(package)?;
    let staging = stage(path)?;
    let manifest = PackageManifest {
        profile: profile.into(),
        language_version: package.manifest.language_version.clone(),
        language_component_registry_digest: package
            .manifest
            .language_component_registry_digest
            .clone(),
        dependencies: package.manifest.dependencies.clone(),
    };
    write_json(File::create(staging.path().join(MANIFEST))?, &manifest)?;
    for (table, rows) in &package.tables {
        let mut dump = BufWriter::new(File::create(dump_path(staging.path(), table))?);
        dump.write_all(MAGIC)?;
        let mut index = Index::new();
        let mut offset = MAGIC.len() as u64;
        let mut text = TextDump::open(staging.path(), table, options.write_text_dump)?;
        for (key, row) in rows {
            let record = Record::new(table, key, row)?;
            check_signature_record(&package.manifest, table, key, row)?;
            let raw = record.encode_to_vec();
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
            text.record(&record)?;
        }
        dump.flush()?;
        text.finish()?;
        write_index(staging.path(), table, &index)?;
    }
    publish(staging, path)
}

/// Read all records and verify that every index describes its companion dump.
pub fn load(path: &Path, supported_versions: &[&str], options: LoadOptions<'_>) -> Result<Package> {
    let (manifest, tables_of_profile) = read_profile(path, supported_versions)?;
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
    for table in tables_of_profile {
        let expected = read_index(path, table)?;
        let mut rows = Rows::new();
        let mut output = TextDump::open(
            text.as_ref().map_or(path, |(stage, _)| stage.path()),
            table,
            text.is_some(),
        )?;
        let observed = scan(path, &manifest, table, |frame| {
            output.record(&frame.record)?;
            rows.insert(frame.key, frame.row);
            Ok(())
        })?;
        if expected != observed {
            return Err(invalid(format!("{table}: index does not describe dump")));
        }
        output.finish()?;
        tables.insert((*table).to_owned(), rows);
    }
    let package = Package { manifest, tables };
    check_local_signatures(&package)?;
    if let Some((staging, destination)) = text {
        publish(staging, destination)?;
    }
    Ok(package)
}

fn check_signature_record(manifest: &Manifest, table: &str, key: &str, row: &Value) -> Result<()> {
    if table == "function_signatures" {
        let text = row["function_signature_content"]
            .as_str()
            .ok_or_else(|| invalid("missing function signature content"))?;
        resolve_function_signature(manifest, key, text)?;
    }
    Ok(())
}

fn check_local_signatures(package: &Package) -> Result<()> {
    for function in package.tables["functions"].values() {
        if package.manifest.dependencies.is_empty()
            || function["function_signature_hash"]
                .as_str()
                .is_some_and(|hash| package.tables["function_signatures"].contains_key(hash))
        {
            package.function_signature(function)?;
        }
    }
    Ok(())
}

/// Rebuild a table index from a fully verified dump and replace it atomically.
pub fn rebuild_index(path: &Path, supported_versions: &[&str], table: &str) -> Result<Index> {
    let (manifest, tables) = read_profile(path, supported_versions)?;
    check_table(table, tables)?;
    let index = scan(path, &manifest, table, |_| Ok(()))?;
    write_index(path, table, &index)?;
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
    let (manifest, tables_of_profile) = read_profile(path, supported_versions)?;
    check_table(table, tables_of_profile)?;
    check_hash(hash)?;
    let index = read_index(path, table)?;
    let Some(&offset) = index.get(hash) else {
        return Ok(None);
    };
    if let Some((key, row)) = cache.and_then(|cache| cache.get(hash)) {
        check_signature_record(&manifest, table, key, row)?;
        let size = Record::new(table, key, row)?.encode_to_vec().len();
        if size > MAX_RECORD || hex::encode(digest(key, row)?) != hash {
            return Err(invalid(
                "cached record content hash mismatch or invalid size",
            ));
        }
        return Ok(Some((key.clone(), row.clone())));
    }
    let (mut dump, size) = open_dump(path, table)?;
    dump.seek(SeekFrom::Start(offset))?;
    let frame = read_frame(&mut dump, &manifest, offset, size, table)?;
    if hex::encode(frame.hash) != hash {
        return Err(invalid("indexed offset points to a different record"));
    }
    Ok(Some((frame.key, frame.row)))
}

struct Frame {
    record: Record,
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
    offset: u64,
    size: u64,
    table: &str,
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
    let raw_bytes = lz4::block::decompress(&block, Some(raw as i32))?;
    if raw_bytes.len() != raw {
        return Err(invalid("decompressed record size mismatch"));
    }
    let (record, key, row) = Record::parse(table, &raw_bytes)?;
    check_signature_record(manifest, table, &key, &row)?;
    if digest(&key, &row)? != hash {
        return Err(invalid("record content hash mismatch"));
    }
    Ok(Frame {
        record,
        key,
        row,
        hash,
        next: offset + HEADER + compressed as u64,
    })
}

fn scan(
    path: &Path,
    manifest: &Manifest,
    table: &str,
    mut record: impl FnMut(Frame) -> Result<()>,
) -> Result<Index> {
    let (mut dump, size) = open_dump(path, table)?;
    let mut offset = MAGIC.len() as u64;
    let mut index = Index::new();
    let mut previous = String::new();
    while offset < size {
        let frame = read_frame(&mut dump, manifest, offset, size, table)?;
        if frame.key <= previous {
            return Err(invalid("duplicate or unordered record key"));
        }
        previous.clone_from(&frame.key);
        insert_hash(&mut index, &frame.hash, offset)?;
        offset = frame.next;
        record(frame)?;
    }
    Ok(index)
}

fn insert_hash(index: &mut Index, hash: &[u8; 32], offset: u64) -> Result<()> {
    if index.insert(hex::encode(hash), offset).is_some() {
        return Err(invalid("duplicate record content hash"));
    }
    Ok(())
}

fn check_table(table: &str, tables: &[&str]) -> Result<()> {
    if !tables.contains(&table) {
        return Err(invalid(format!("unknown SPG table {table}")));
    }
    Ok(())
}

pub(crate) fn check_hash(hash: &str) -> Result<()> {
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(invalid("invalid content hash"));
    }
    Ok(())
}

fn read_metadata(path: &Path) -> Result<Vec<u8>> {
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

fn index_path(path: &Path, table: &str) -> std::path::PathBuf {
    path.join(format!("{table}.index.json"))
}

fn json_bytes(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    if bytes.len() > MAX_METADATA {
        return Err(invalid("metadata exceeds byte limit"));
    }
    Ok(bytes)
}

fn write_json(mut output: impl Write, value: &impl Serialize) -> Result<()> {
    output.write_all(&json_bytes(value)?)?;
    Ok(())
}

fn read_index(path: &Path, table: &str) -> Result<Index> {
    let data = read_metadata(&index_path(path, table))?;
    let index: Index = serde_json::from_slice(&data)?;
    if json_bytes(&index)? != data {
        return Err(invalid(format!("{table}: noncanonical index")));
    }
    for (hash, &offset) in &index {
        check_hash(hash)?;
        if offset < MAGIC.len() as u64 {
            return Err(invalid(format!("{table}: invalid frame offset")));
        }
    }
    Ok(index)
}

fn write_index(path: &Path, table: &str, index: &Index) -> Result<()> {
    let mut file = NamedTempFile::new_in(path)?;
    write_json(&mut file, index)?;
    file.persist(index_path(path, table))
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

    fn record(&mut self, record: &Record) -> Result<()> {
        if let Some(output) = &mut self.0 {
            if !self.1 {
                output.write_all(b",")?;
            }
            output.write_all(b"\n")?;
            serde_json::to_writer(output, &record.proto_json())?;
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
