//! Deterministic migration of the historical package profiles to the unified
//! profile: the dependency and native-import families of plan items 109 and
//! 110, implemented over the ADR-073/074/075 migration algorithm
//! specification. The pipeline follows
//! the specification steps S1 to S16: an offline copy is locked, the scope
//! closure is ordered providers before importers, each historical snapshot is
//! converted through manifest, IMPORTS, unchanged-identity tables, stamped
//! tables and the publication stamp, and the whole run is staged, verified
//! and swapped atomically under a journal.
//!
//! Both import families are integrated: `manifest.dependencies` become exact
//! `IMPORTS.native_package` rows through the old-to-new version mapping
//! (IM-1, IM-2), V17 native providers become the linkage policies their
//! evidence states (IM-4, IM-5), and V15 inline c_import rows materialize
//! into provider rows through IM-6 before the same conversion, with the
//! proven system linkage accepted through both the V17 import identity and
//! the V15 c_import identity. Foreign declarations convert at the FG-4
//! ABI-compatibility proof of plan item 111. This requires an ABI witness
//! and checks the 051-052 Function ABI Contract model. The converted
//! row is the unified canonical foreign envelope under the re-derived
//! ADR-074 identity. Local source bodies convert through the production
//! unified authoring projection of plan item 112 (BD-1 to BD-8): the stored
//! identity re-derives under the historical formula before anything is
//! converted, the direct-call pins are replaced by the mapped ImplHash
//! values of the converted callees, and the body projects into the canonical
//! AST envelope under the re-derived ADR-074 identity. A construct the
//! projection does not admit refuses fail-closed with its specification
//! refusal code: no partial conversion, no approximate version match, no
//! opaque fallback node and no lowering bridge.
//!
//! Refusal diagnostics are the exact strings of the algorithm specification's
//! refusal table (RF-01 to RF-52); every refusal is deterministic and a
//! refusal aborts the whole run with nothing written (INV-3).

use super::*;
use llmlang_spg::unified_imports::Linkage;
use serde_json::Map;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub(super) const JOURNAL_FILE: &str = "migration-journal.pb";
const STAGING_DIR: &str = "migration-staging";
pub(super) const MAPPING_FILE: &str = "migration-mapping.pb";
/// The algorithm tag (specification section 9). A rule change that changes
/// the output of an admitted input is a new tag.
const ALGORITHM_TAG: &str = "llmlang-unified-migration/v4";
const MAPPING_KIND: &str = "llmlang-unified-migration-mapping/v2";
const EVIDENCE_KIND: &str = "llmlang-unified-migration-evidence/v1";
const JOURNAL_KIND: &str = "llmlang-unified-migration-journal/v3";
const ARTIFACTS: [&str; 3] = ["packages", "state.pb", MAPPING_FILE];
/// D-1 (owner gate, fail-closed): the editions the unified profile is
/// enabled for at this baseline. Every other edition refuses its package at
/// the preflight (PF-3, RF-13).
const UNIFIED_EDITIONS: &[&str] = &[llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION];

/// The evidence document of specification section 3.1. A recorded witness
/// and a successful ABI classification are both required for conversion.
struct Evidence {
    /// `import_hash` to proven linkage (EV-2), keyed exactly as the baseline
    /// `migrate_v17_imports` primitive expects.
    system_linkages: BTreeMap<String, Linkage>,
    /// The digest of each witness record (canonical JSON), recorded in the
    /// mapping as the source of every linkage-derived value (MP-3).
    witness_digests: BTreeMap<String, String>,
    /// ABI to proof-record digest (EV-3, EV-5, MP-3).
    abi_proofs: BTreeMap<String, String>,
    /// The digest of the whole document (EV-6).
    digest: String,
}

impl Evidence {
    /// EV-1 to EV-4 and EV-6: the document shape, the record fields, their
    /// canonical order and the document digest. EV-5 (scope matching) runs
    /// once the scope is known.
    fn validate(document: Option<&Value>) -> Result<Self> {
        let Some(document) = document else {
            return Ok(Self {
                system_linkages: BTreeMap::new(),
                witness_digests: BTreeMap::new(),
                abi_proofs: BTreeMap::new(),
                // EV-6 with no document: the digest of the empty input.
                digest: format!("{:x}", Sha256::digest([])),
            });
        };
        let fields = document.as_object().ok_or_else(|| {
            invalid("evidence record 0: the evidence document must be a JSON object")
        })?;
        if fields.len() != 3
            || fields.get("kind").and_then(Value::as_str) != Some(EVIDENCE_KIND)
            || !fields.contains_key("system_linkages")
            || !fields.contains_key("abi_proofs")
        {
            return Err(invalid(
                "evidence record 0: the evidence document carries exactly the kind, system_linkages and abi_proofs members",
            ));
        }
        let array = |member: &str| -> Result<&Vec<Value>> {
            fields[member].as_array().ok_or_else(|| {
                invalid(format!("evidence record 0: the {member} member must be an array"))
            })
        };
        let mut system_linkages = Vec::new();
        for (index, record) in array("system_linkages")?.iter().enumerate() {
            let fields = evidence_record(record, "system_linkages", index)?;
            let import_hash = string_field(fields, "import_hash", index)?.to_owned();
            if llmlang_spg::check_hash(&import_hash).is_err() {
                return Err(invalid(format!(
                    "evidence record {index}: import_hash is not a content hash"
                )));
            }
            let linkage = match string_field(fields, "linkage", index)? {
                "shared" => Linkage::Shared,
                "static" => Linkage::Static,
                other => {
                    return Err(invalid(format!(
                        "evidence record {index}: unknown system linkage {other}"
                    )))
                }
            };
            system_linkages.push((import_hash, linkage, record_digest(record)?));
        }
        // The records are sorted by their key and unique (EV-1).
        if system_linkages.windows(2).any(|pair| pair[0].0 >= pair[1].0) {
            return Err(invalid(
                "evidence record 0: system_linkages records are not sorted by import_hash",
            ));
        }
        let mut abi_proofs = Vec::new();
        for (index, record) in array("abi_proofs")?.iter().enumerate() {
            let fields = evidence_record(record, "abi_proofs", index)?;
            let abi = string_field(fields, "abi", index)?.to_owned();
            // EV-3: one of the registered historical C ABIs, convention C.
            if !matches!(
                abi.as_str(),
                llmlang_spg::LINUX_X86_64_C_ABI | llmlang_spg::MACOS_AARCH64_C_ABI
            ) {
                return Err(invalid(format!("evidence record {index}: unknown C import ABI")));
            }
            if string_field(fields, "calling_convention", index)? != "C" {
                return Err(invalid(format!(
                    "evidence record {index}: unsupported foreign calling convention"
                )));
            }
            abi_proofs.push((abi, record_digest(record)?));
        }
        if abi_proofs.windows(2).any(|pair| pair[0].0 >= pair[1].0) {
            return Err(invalid(
                "evidence record 0: abi_proofs records are not sorted by abi",
            ));
        }
        Ok(Self {
            witness_digests: system_linkages
                .iter()
                .map(|(hash, _, digest)| (hash.clone(), digest.clone()))
                .collect(),
            system_linkages: system_linkages
                .into_iter()
                .map(|(hash, linkage, _)| (hash, linkage))
                .collect(),
            abi_proofs: abi_proofs.into_iter().collect(),
            digest: record_digest(document)?,
        })
    }

    /// EV-5: every record applies to the scope — a `system_linkages` record
    /// names the identity of a historical native import of a package in
    /// scope (a legacy `imports` row or an inline `c_import` provider), an
    /// `abi_proofs` record names the ABI of a foreign provider in scope. A
    /// record that matches nothing refuses the run, so evidence never stops
    /// applying silently.
    fn check_scope(&self, scope: &BTreeMap<String, &Program>) -> Result<()> {
        let mut import_hashes = BTreeSet::new();
        let mut foreign_abis = BTreeSet::new();
        for program in scope.values() {
            if let Some(rows) = program.tables.get("imports") {
                for hash in rows.keys() {
                    import_hashes.insert(hash.clone());
                }
            }
            for row in program.tables["functions"].values() {
                if let Some(value) = row.get("c_import") {
                    let import: llmlang_spg::CImport = serde_json::from_value(value.clone())?;
                    import_hashes.insert(c_import_identity(program, &import)?);
                    foreign_abis.insert(import.abi);
                } else if let Some(hash) =
                    row["canonical_body"]["foreign"]["import_hash"].as_str()
                {
                    if let Some(abi) = program
                        .tables
                        .get("imports")
                        .and_then(|rows| rows.get(hash))
                        .and_then(|row| row["provider"]["abi"].as_str())
                    {
                        foreign_abis.insert(abi.to_owned());
                    }
                }
            }
        }
        for (index, (import_hash, _)) in self.system_linkages.iter().enumerate() {
            if !import_hashes.contains(import_hash) {
                return Err(invalid(format!(
                    "evidence record {index}: the named native import is absent from the scope"
                )));
            }
        }
        for (index, abi) in self.abi_proofs.keys().enumerate() {
            if !foreign_abis.contains(abi) {
                return Err(invalid(format!(
                    "evidence record {index}: the named foreign ABI is absent from the scope"
                )));
            }
        }
        Ok(())
    }
}

/// One evidence record: exactly the four members of its kind, nonempty
/// witness, hash-shaped source digest (EV-1, EV-4).
fn evidence_record<'a>(
    record: &'a Value,
    member: &str,
    index: usize,
) -> Result<&'a Map<String, Value>> {
    let fields = record.as_object().ok_or_else(|| {
        invalid(format!("evidence record {index}: the {member} record must be a JSON object"))
    })?;
    if fields.len() != 4 || !fields.contains_key("source_digest") || !fields.contains_key("witness")
    {
        return Err(invalid(format!("evidence record {index}: malformed {member} record")));
    }
    if fields
        .get("witness")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .is_empty()
    {
        return Err(invalid(format!("evidence record {index}: the witness must be nonempty")));
    }
    let source_digest = fields
        .get("source_digest")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if llmlang_spg::check_hash(source_digest).is_err() {
        return Err(invalid(format!(
            "evidence record {index}: source_digest is not a content hash"
        )));
    }
    Ok(fields)
}

fn string_field<'a>(
    fields: &'a Map<String, Value>,
    field: &str,
    index: usize,
) -> Result<&'a str> {
    fields
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(format!("evidence record {index}: missing {field}")))
}

/// The digest of one canonical JSON record (MP-3: the provenance of a
/// witness-derived value). serde_json maps are sorted, so the serialization
/// is canonical.
fn record_digest(value: &Value) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

/// The storage identity of an inline V15 `c_import` provider: the
/// `import_hash` the baseline materialization stages it under.
fn c_import_identity(program: &Program, import: &llmlang_spg::CImport) -> Result<String> {
    let mut scratch = Package::empty(program.manifest.clone());
    scratch.stage_c_import(&import.provider()).map_err(validation)
}

/// The stored mapping of an earlier run (specification section 9, MP-6):
/// never read as truth. A version entry is used only after it has been
/// verified against the current package, its VersionHash and all import pins.
struct StoredMapping {
    /// Old snapshot ID to the whole record, for the RF-46 reproducibility
    /// comparison of re-converted snapshots.
    records: BTreeMap<String, Value>,
    /// Verified `(package, label)` to VersionHash entries for providers that
    /// an earlier run already migrated.
    versions: BTreeMap<(String, String), String>,
}

impl Default for StoredMapping {
    fn default() -> Self {
        Self {
            records: BTreeMap::new(),
            versions: BTreeMap::new(),
        }
    }
}

impl StoredMapping {
    fn load(server: &Server) -> Result<Self> {
        let path = server.root.join(MAPPING_FILE);
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let document: Value = read_object(&path)?;
        let fields = document
            .as_object()
            .ok_or_else(|| validation("the stored migration mapping must be an object"))?;
        if fields.get("kind").and_then(Value::as_str) != Some(MAPPING_KIND)
            || fields.get("algorithm").and_then(Value::as_str) != Some(ALGORITHM_TAG)
        {
            return Err(validation(
                "the stored migration mapping was written by another algorithm tag",
            ));
        }
        let historical: BTreeMap<_, _> = server.state.snapshots.iter()
            .filter(|(_, program)| !program.unified)
            .filter_map(|(id, program)| Some((
                (program.name.as_str(), program.selection.binding_version.as_deref()?),
                id.as_str(),
            )))
            .collect();
        let mut result = Self::default();
        for record in fields
            .get("packages")
            .and_then(Value::as_array)
            .ok_or_else(|| validation("the stored migration mapping carries no packages array"))?
        {
            let old_id = record["old_snapshot_id"]
                .as_str()
                .filter(|id| llmlang_spg::check_hash(id).is_ok())
                .ok_or_else(|| validation("invalid historical input in migration mapping"))?;
            if result.records.insert(old_id.to_owned(), record.clone()).is_some() {
                return Err(validation("duplicate historical input in migration mapping"));
            }
            let package = record["package"].as_str().unwrap_or_default().to_owned();
            let label = record["old_version_label"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if historical.get(&(package.as_str(), label.as_str())).is_some_and(|id| *id != old_id) {
                return Err(validation("invalid historical input in migration mapping"));
            }
            let version_hash = record["new_version_hash"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if !package.is_empty()
                && !label.is_empty()
                && llmlang_spg::check_hash(&version_hash).is_ok()
            {
                // MP-6: verify the entry against the catalog before use.
                if let Some((_, current)) = server.active_unified(&package)? {
                    let inputs = current.publication_inputs()?;
                    if inputs["version_hash"] == version_hash
                        && inputs["imports"] == record["import_pins"]
                    {
                        result.versions.insert((package, label), version_hash);
                    }
                }
            }
        }
        Ok(result)
    }
}

/// D-5 (owner gate, fail-closed): the embedded literal registry of the
/// running toolchain — the historical identities the toolchain still matches
/// against code literals. A package whose identity appears in the registry
/// refuses (PF-5, RF-15): a converted identity matches no literal, so a
/// literal-pinned package cannot migrate until the owner decision re-pins
/// the toolchain.
fn check_literal_registry(program: &Program, old_id: &str) -> Result<()> {
    /// The registered cross-edition system packages of
    /// `supports_legacy_system_dependency`.
    const LITERAL_PACKAGES: &[(&str, &str)] = &[
        (BUILTIN, "0.3.1"),
        (BUILTIN, "0.3.4"),
        (BUILTIN, "0.3.5"),
        ("linux.syscalls", "v6.12-2"),
        ("linux.syscalls", "v6.12-5"),
        ("linux.syscalls", "v6.12-6"),
    ];
    /// The archived builtin snapshot identities of the server library.
    const LITERAL_SNAPSHOTS: &[&str] = &[ARCHIVED_BUILTIN_0_3_1, ARCHIVED_BUILTIN_0_3_4];
    /// The archived implementation digests of the offline conversion.
    const LITERAL_IMPLEMENTATIONS: &[&str] = &[ARCHIVED_CRC32C_IMPL, ARCHIVED_EXTRQ_IMPL];
    if let Some(label) = &program.selection.binding_version {
        if LITERAL_PACKAGES
            .iter()
            .any(|(name, version)| *name == program.name && version == label)
        {
            return Err(validation(format!(
                "package {} is matched by toolchain literal dependency {}@{label}",
                program.name, program.name,
            )));
        }
    }
    if LITERAL_SNAPSHOTS.contains(&old_id) {
        return Err(validation(format!(
            "package {} is matched by toolchain literal snapshot {old_id}",
            program.name,
        )));
    }
    if let Some(literal) = syscall_contracts::migration_literal(&program.tables["contract_rules"])? {
        return Err(validation(format!(
            "package {} is matched by toolchain literal {literal}", program.name,
        )));
    }
    for key in program.tables["functions"].keys() {
        let digest = key.strip_prefix("sha256:").unwrap_or(key);
        if LITERAL_IMPLEMENTATIONS.contains(&digest)
            || upgrade::ARCHIVED_SYSCALL_COPIES.iter().any(|(id, _)| id.trim_start_matches("sha256:") == digest)
        {
            return Err(validation(format!(
                "package {} is matched by toolchain literal implementation {key}",
                program.name,
            )));
        }
    }
    Ok(())
}

/// TB-2 (D-3 gate, fail-closed): only the exact structure family has a
/// unified representation. A legacy-family row in any structure table
/// refuses the package (RF-24).
fn ensure_exact_structure_family(tables: &Tables) -> Result<()> {
    for (table, marker) in [
        ("structures", "identity_hash"),
        ("structure_types", "layout_hash"),
        ("structure_layouts", "struct_impl_hash"),
        ("structure_bindings", "structure_name"),
    ] {
        if tables[table].values().any(|row| row.get(marker).is_none()) {
            return Err(validation(format!(
                "legacy structure family has no exact projection for {table}"
            )));
        }
    }
    Ok(())
}

/// TB-1 checks even unselected rows. An unreferenced signature must never
/// acquire a trusted identity merely by being copied into a new publication.
fn check_carried_rows(program: &Program) -> Result<()> {
    for (key, row) in &program.tables["function_signatures"] {
        if row["function_signature_hash"] != *key
            || !row["function_signature_content"].as_str().is_some_and(|text| {
                llmlang_spg::resolve_function_signature(&program.manifest, key, text).is_ok()
            })
        {
            return Err(validation(format!("invalid function_signatures identity {key}")));
        }
    }
    for (key, row) in &program.tables["constants"] {
        if row["constant_hash"] != *key
            || !row["name"].as_str().is_some_and(|name| {
                llmlang_spg::constant::validate_row(key, name, &row["canonical_declaration"]).is_ok()
            })
        {
            return Err(validation(format!("invalid constants identity {key}")));
        }
    }
    changes::check_definition_identities(&program.package())?;
    llmlang_spg::structure_layout::admit_exact_structure_rows(&program.tables)
        .map_err(validation)?;
    Ok(())
}

type IdentityMap = BTreeMap<String, String>;

const LEGACY_LINUX_SYSCALL: &str =
    "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";

/// Restamp the selected Linux wrapper and the carried, unbound builtin
/// signature templates. The templates have no implementation to lower.
fn stage_builtin_signatures(program: &Program, converted: &mut Package) -> Result<IdentityMap> {
    let mut signatures = IdentityMap::new();
    if program.name != BUILTIN {
        return Ok(signatures);
    }
    let Some(syscall) = program.tables["functions"].get(LEGACY_LINUX_SYSCALL) else {
        return Ok(signatures);
    };
    let syscall_signature = syscall["function_signature_hash"].as_str()
        .ok_or_else(|| validation("historical syscall signature is missing"))?;
    for (old, row) in &program.tables["function_signatures"] {
        let active = if old == syscall_signature {
            llmlang_spg::parse_function_signature(
                &converted.manifest, llmlang_spg::primitive::SYSCALL_I64_SIGNATURE,
            ).map_err(validation)?
        } else {
            // BD-7 authorizes only these three exact unbound templates.
            // Resolve the original preimage before translating its type leaves.
            let Some(text @ ("() -> Usize"
                | "<T>(value: Sequence<T>) -> Usize"
                | "<T>(value: MutIterator<T>, other: Predicate<T>) -> Option<Usize>"))
                = row["function_signature_content"].as_str() else { continue };
            if program.tables["functions"].values()
                .any(|row| row["function_signature_hash"] == old.as_str())
            {
                return Err(validation("a carried builtin size template unexpectedly has an implementation"));
            }
            llmlang_spg::resolve_function_signature(&program.manifest, old, text)
                .and_then(|signature| signature.restamp_historical_size_types()).map_err(validation)?
        };
        let new = converted.stage_function_signature(&active.typed).map_err(validation)?;
        signatures.insert(old.clone(), new);
    }
    Ok(signatures)
}

/// ADR-073 requires one exact prototype across all target bindings. Neither
/// the first binding nor the public contract alone can supply a default.
fn convert_interfaces(
    program: &Program, tables: &mut Tables, restamped_signatures: &IdentityMap,
) -> Result<(IdentityMap, Vec<Value>)> {
    let mut signatures: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for row in program.tables["bindings"].values() {
        let interface = row["interface_hash"].as_str()
            .ok_or_else(|| validation("missing binding interface"))?;
        let implementation = row["impl_hash"].as_str()
            .ok_or_else(|| validation("missing binding implementation"))?;
        let function = program.tables["functions"].get(implementation)
            .ok_or_else(|| validation(format!("no migration mapping for identity {implementation}")))?;
        let signature = function["function_signature_hash"].as_str()
            .ok_or_else(|| validation("missing function signature hash"))?;
        signatures.entry(interface).or_default().insert(signature);
    }
    let mut mapping = BTreeMap::new();
    let mut records = Vec::new();
    let interfaces = tables.get_mut("interfaces").expect("unified table set");
    for (old, mut row) in std::mem::take(interfaces) {
        let bindings = signatures.remove(old.as_str()).unwrap_or_default();
        if bindings.len() != 1 {
            return Err(validation(format!(
                "interface {old} requires exactly one binding signature, found {bindings:?}"
            )));
        }
        let original_signature = *bindings.first().expect("one binding signature");
        let signature = restamped_signatures.get(original_signature).map(String::as_str)
            .unwrap_or(original_signature);
        let name = row["name"].as_str().ok_or_else(|| validation("missing interface name"))?;
        let contract = row["public_contract_hash"].as_str()
            .ok_or_else(|| validation("missing public contract"))?;
        let new = llmlang_spg::semantic_identity::interface_hash(name, contract, signature)
            .map_err(validation)?;
        row["function_signature_hash"] = json!(signature);
        row["interface_hash"] = json!(new);
        if interfaces.insert(new.clone(), row).is_some() {
            return Err(validation(format!("duplicate unified interface {new}")));
        }
        records.push(json!({
            "old_interface_hash": old,
            "new_interface_hash": new,
            "function_signature_hash": signature,
        }));
        mapping.insert(old, new);
    }
    for row in tables.get_mut("exports").expect("unified table set").values_mut() {
        let old = row["interface_hash"].as_str().ok_or_else(|| validation("missing export interface"))?;
        row["interface_hash"] = json!(mapped_identity(&mapping, old)?);
    }
    Ok((mapping, records))
}

type Binding = (String, String, String, String);

/// SB-1 and MG-2. Keep every input in the mapping even when several rows
/// select the same implementation after normalization.
fn convert_bindings(
    rows: &Rows, interfaces: &IdentityMap, implementations: &IdentityMap,
) -> Result<(Vec<Binding>, Vec<Value>)> {
    let mut grouped = BTreeMap::new();
    let mut records = Vec::new();
    for row in rows.values() {
        let field = |key: &str| row[key].as_str().ok_or_else(|| validation(format!("missing binding {key}")));
        let old_interface = field("interface_hash")?;
        let interface = mapped_identity(interfaces, old_interface)?;
        let old = field("impl_hash")?;
        let new = mapped_identity(implementations, old)?;
        let (arch, os) = (field("arch")?, field("os")?);
        let key = (interface.clone(), arch.to_owned(), os.to_owned());
        if grouped.insert(key, new.clone()).is_some_and(|prior| prior != new) {
            return Err(validation(format!(
                "bindings {interface}:{arch}:{os} map to conflicting implementations"
            )));
        }
        records.push(json!({
            "old_interface_hash": old_interface, "interface_hash": interface,
            "arch": arch, "os": os, "old_impl_hash": old, "new_impl_hash": new,
        }));
    }
    Ok((grouped.into_iter()
        .map(|((interface, arch, os), implementation)| (interface, arch, os, implementation))
        .collect(), records))
}

/// MP-2. Check each rewritten stamped row against the actual destination.
/// The manifest projection alone loses the source storage keys, especially
/// when several historical bindings select one normalized implementation.
fn restamped_keys(
    source: &Tables,
    destination: &Tables,
    version: &str,
    interfaces: &IdentityMap,
    implementations: &IdentityMap,
) -> Result<Value> {
    let mut trace = Map::new();
    for table in ["bindings", "exports", "structure_bindings"] {
        let mut keys = Map::new();
        let mut reached = BTreeSet::new();
        for (old, row) in &source[table] {
            let field = |name: &str| row[name].as_str()
                .ok_or_else(|| validation(format!("missing {table} field {name}")));
            let mut expected = row.clone();
            expected["version_hash"] = json!(version);
            let new = if table == "structure_bindings" {
                let profile: llmlang_spg::structure_layout::TargetAbiProfile =
                    serde_json::from_value(row["target_abi_profile"].clone())?;
                profile.binding_key(version, field("structure_name")?).map_err(validation)?
            } else {
                let interface = mapped_identity(interfaces, field("interface_hash")?)?;
                expected["interface_hash"] = json!(interface);
                if table == "bindings" {
                    expected["impl_hash"] = json!(mapped_identity(implementations, field("impl_hash")?)?);
                    format!("{version}:{interface}:{}:{}", field("arch")?, field("os")?)
                } else {
                    format!("{version}:{interface}")
                }
            };
            let Some((key, mapped)) = destination[table].get_key_value(&new) else {
                return Err(validation(format!("missing mapped {table} row for {old}")));
            };
            if mapped != &expected {
                return Err(validation(format!("inconsistent mapped {table} row for {old}")));
            }
            reached.insert(key);
            keys.insert(old.clone(), Value::String(new));
        }
        if reached.len() != destination[table].len() {
            return Err(validation(format!("untraced destination row in {table}")));
        }
        if !keys.is_empty() {
            trace.insert(table.to_owned(), Value::Object(keys));
        }
    }
    Ok(Value::Object(trace))
}

/// MS-4. Build the expected roots independently from the historical
/// publication, before reading any of the new stamp's selected tuples.
fn check_mapped_selection(
    program: &Program, graph: &llmlang_spg::Graph, claimed: &Value,
    interfaces: &IdentityMap, implementations: &IdentityMap,
) -> Result<()> {
    let mut expected = publication::publication_selection(program)?;
    if let Some(entry) = &mut expected.entry_point {
        *entry = mapped_identity(implementations, entry)?;
    }
    for binding in &mut expected.bindings {
        binding.interface_hash = mapped_identity(interfaces, &binding.interface_hash)?;
        binding.impl_hash = mapped_identity(implementations, &binding.impl_hash)?;
    }
    for export in &mut expected.exports {
        export.interface_hash = mapped_identity(interfaces, &export.interface_hash)?;
    }
    let expected = llmlang_spg::graph_membership::selected_manifest_from_graph(graph, &expected)
        .map_err(validation)?.projection().map_err(validation)?;
    for (collection, members) in expected.as_object().expect("manifest projection") {
        if claimed.get(collection) != Some(members) {
            return Err(validation(format!(
                "selected manifest differs from the historical selection in {collection}"
            )));
        }
    }
    Ok(())
}

/// S12. Missing evidence for even one derived obligation fails closed.
/// ASSUMED is acceptable only for exact primitive boundaries registered by
/// this verifier. It never certifies a caller or a public refinement.
fn check_migration_runs(program: &Program, assumptions: &BTreeSet<String>) -> Result<()> {
    let mut wrappers = BTreeSet::new();
    for (id, function) in &program.tables["functions"] {
        if unified_source::primitive_name(function)?.is_some() {
            wrappers.insert(id.as_str());
        }
    }
    let mut statuses = BTreeMap::new();
    for run in program.tables["verification_runs"].values() {
        let id = run["obligation_hash"].as_str().ok_or_else(|| validation("missing obligation hash"))?;
        if statuses.insert(id, run["status"].as_str().unwrap_or("UNKNOWN")).is_some() {
            return Err(validation(format!("duplicate migration attempt for obligation {id}")));
        }
    }
    for (id, obligation) in &program.tables["verification_obligations"] {
        let caller = obligation["caller_impl_hash"].as_str().unwrap_or_default();
        let status = statuses.get(id.as_str()).copied().unwrap_or("UNVERIFIED");
        let primitive = status == "ASSUMED"
            && obligation["kind"] == "body_conformance"
            && assumptions.contains(id)
            && wrappers.remove(caller);
        if status != "VERIFIED" && !primitive {
            return Err(validation(format!("mandatory obligation {id} of {caller} is {status}")));
        }
    }
    if let Some(missing) = wrappers.first() {
        return Err(validation(format!("missing primitive verification boundary for {missing}")));
    }
    Ok(())
}

fn reverify(server: &Server, candidate: &mut Program) -> Result<()> {
    let package = server.validate(candidate)?;
    let result = server.backend("verify", candidate, &package, None)?;
    let report = &result["report"];
    if report["status"] == "ERROR" {
        return Err(ServerError::new("ToolError", report["diagnostic"].as_str()
            .or_else(|| result["message"].as_str()).unwrap_or("verifier failed")));
    }
    let assumptions = verification_runs::record_migration(server, candidate, report)?;
    check_migration_runs(candidate, &assumptions)?;
    let complete = match report["status"].as_str() {
        Some("VERIFIED" | "NO_OBLIGATIONS") => true,
        Some("ASSUMPTIONS_RECORDED" | "PARTIALLY_VERIFIED") => !assumptions.is_empty(),
        _ => false,
    };
    if result["ok"] != true || !complete {
        return Err(validation(result["message"].as_str().unwrap_or("required verification failed")));
    }
    Ok(())
}

/// A fresh check records its actual time. Keep a current publication only
/// if the new check independently established identical evidence under the
/// same toolchain. This also coalesces identical selections in one run.
fn reuse_current_runs(server: &Server, candidate: &mut Program) -> Result<()> {
    let Some((_, current)) = server.active_unified(&candidate.name)? else { return Ok(()); };
    let normalized = |program: &Program| {
        let mut records: Vec<_> = program.tables["verification_runs"].values()
            .map(|row| json!([
                row["obligation_hash"], row["status"], row["toolchain_digest"], row["certificate"],
            ]).to_string())
            .collect();
        records.sort();
        records
    };
    if normalized(current) != normalized(candidate) {
        return Ok(());
    }
    let previous = current.tables["verification_runs"].clone();
    let fresh = candidate.tables.insert("verification_runs".into(), previous).expect("run table");
    if !candidate.same_publication(current) {
        candidate.tables.insert("verification_runs".into(), fresh);
    }
    Ok(())
}

/// The conversion unit prepared by the traversal: the catalog snapshot ID,
/// the snapshot and its resolved dependency edges
/// `(name, label, provider snapshot ID)`.
struct Conversion<'a> {
    old_id: &'a str,
    program: &'a Program,
    dependencies: &'a [(String, String, String)],
}

/// The conversion catalog of the run (BD-4, OR-2, OR-4): the old-to-new
/// ImplHash mapping of every converted declaration beside the converted
/// unified rows of the packages converted earlier in the run. A local
/// direct-call pin resolves through the OR-7 order inside its own package;
/// a cross-package pin resolves through this catalog against the provider's
/// converted rows and kept contract identities. Every accumulator is an
/// ordered map, so the catalog content is independent of the accumulation
/// order beyond the OR-2 order itself.
#[derive(Default)]
struct RunCatalog {
    /// Old ImplHash to the mapped unified ImplHash (ID-3).
    impl_map: BTreeMap<String, String>,
    /// New ImplHash to the converted unified FUNCTIONS row.
    functions: BTreeMap<String, Value>,
    /// Signature hash to the kept signature row (ID-6).
    signatures: BTreeMap<String, Value>,
    /// Contract hash to the kept contract row (ID-6).
    contracts: BTreeMap<String, Value>,
    /// Contract rule key to the kept rule row (ID-6).
    contract_rules: BTreeMap<String, Value>,
}

/// The outcome of one converted package (S4 to S13).
struct PackageOutcome {
    package_name: String,
    old_version_label: Option<String>,
    new_version_hash: String,
    program: Program,
    mapping_record: Value,
    named_text_conflicts: BTreeMap<String, BTreeMap<String, String>>,
}

/// The migration run: S1 preconditions are enforced by the entry point; this
/// function executes S2 (scope and evidence) through S16 (journal, swap,
/// cleanup) over an already opened, locked and format-checked server.
pub(super) fn run(
    server: &mut Server,
    evidence: Option<&Value>,
    scope: Option<&[(String, String)]>,
) -> Result<Value> {
    let evidence = Evidence::validate(evidence)?;
    let stored = StoredMapping::load(server)?;

    // S2 (SC-1..SC-3): the historical snapshots, the scope and its closure.
    // A historical catalog entry without a binding-version label is workspace
    // authoring state (the workspace-base placeholder of create_package); it
    // is no publication and is carried unchanged (SC-4), not converted.
    let original = server.state.snapshots.clone();
    let historical: Vec<(&String, &Program)> = original
        .iter()
        .filter(|(_, program)| {
            !program.unified && program.selection.binding_version.is_some()
        })
        .collect();
    let (closure, edges) = scope_closure(&original, historical, scope)?;
    let scope_view: BTreeMap<String, &Program> = closure
        .iter()
        .map(|(id, _)| ((*id).clone(), &original[*id]))
        .collect();
    evidence.check_scope(&scope_view)?;
    // No publications also means no format change to a historical-only
    // state or replacement of the mapping from an earlier scoped run.
    if closure.is_empty() {
        return Ok(json!({"converted": [], "reused": [], "publications": {}}));
    }

    // S3 and the conversion loop (OR-1..OR-4): providers before importers;
    // ties go to the smallest historical Snapshot ID in byte order (OR-8:
    // every accumulator is an ordered map or set).
    let mut remaining: BTreeSet<&String> = closure.keys().copied().collect();
    let mut version_map: BTreeMap<(String, String), String> = stored.versions.clone();
    // MP-3: the provenance of every version value.
    let mut provenance: BTreeMap<(String, String), &'static str> = stored
        .versions
        .keys()
        .map(|key| (key.clone(), "stored-mapping"))
        .collect();
    let mut publications = BTreeMap::new();
    // At most one unified output per name across the entire closure.
    let mut outputs = BTreeMap::new();
    let mut records: Vec<Value> = Vec::new();
    let mut named_text_conflicts = BTreeMap::new();
    // BD-4: the run catalog of the converted declarations and rows. A
    // provider is completely converted before any importer is converted
    // (OR-2, OR-4), so the catalog of the importer's conversion always
    // carries every provider identity its bodies pin.
    let mut run_catalog = RunCatalog::default();
    // Count only providers scheduled in this run. An exact external pin
    // still has to pass the stored mapping and admission checks below.
    let mut importers: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
    let mut outstanding = BTreeMap::new();
    let mut available = BTreeSet::new();
    for &id in &remaining {
        let mut count = 0usize;
        for (_, _, provider) in &edges[id] {
            if remaining.contains(provider) {
                importers.entry(provider).or_default().push(id);
                count += 1;
            }
        }
        if count == 0 {
            available.insert(id);
        } else {
            outstanding.insert(id, count);
        }
    }
    while !remaining.is_empty() {
        let ready = available
            .pop_first()
            .cloned()
            .ok_or_else(|| {
                validation(format!(
                    "dependency cycle in the old catalog: {}",
                    dependency_cycle_chain(&remaining, &edges)
                ))
            })?;
        remaining.remove(&ready);
        let outcome = convert_package(
            server,
            Conversion {
                old_id: &ready,
                program: &original[&ready],
                dependencies: &edges[&ready],
            },
            &version_map,
            &provenance,
            &stored,
            &evidence,
            &run_catalog,
        )?;
        let key = unified_key(&outcome.package_name);
        if let Some(source) = outputs.insert(outcome.package_name.clone(), ready.clone()) {
            // The version projection omits import pins and verification history.
            // Compare actual contents before accepting a second historical source.
            if !outcome.program.same_publication(&server.state.snapshots[&key]) {
                return Err(conflict(format!(
                    "package {} converts to distinct unified outputs from {source} and {ready}",
                    outcome.package_name,
                )));
            }
        }
        let mut inputs = outcome.program.publication_inputs()?;
        inputs["package"] = json!(outcome.package_name);
        publications.insert(ready.clone(), inputs);
        if !outcome.named_text_conflicts.is_empty() {
            named_text_conflicts.insert(ready.clone(), outcome.named_text_conflicts);
        }
        server.state.activate(&key, outcome.program);
        // BD-4: the converted declarations of this package join the run
        // catalog before any importer is converted (OR-2, OR-4).
        for record in outcome.mapping_record["functions"].as_array().into_iter().flatten() {
            let old = record["old_impl_hash"].as_str().unwrap_or_default();
            let new = record["new_impl_hash"].as_str().unwrap_or_default();
            if llmlang_spg::check_hash(old).is_ok()
                && llmlang_spg::check_hash(new).is_ok()
            {
                run_catalog.impl_map.insert(old.to_owned(), new.to_owned());
            }
        }
        let converted = &server.state.snapshots[&key];
        run_catalog.functions.extend(converted.tables["functions"].clone());
        run_catalog.signatures.extend(converted.tables["function_signatures"].clone());
        run_catalog.contracts.extend(converted.tables["contracts"].clone());
        run_catalog.contract_rules.extend(converted.tables["contract_rules"].clone());
        records.push(outcome.mapping_record);
        if let Some(label) = outcome.old_version_label {
            version_map.insert(
                (outcome.package_name.clone(), label.clone()),
                outcome.new_version_hash.clone(),
            );
            provenance.insert((outcome.package_name, label), "run");
        }
        // OR-2/OR-4: release dependents only after admission and recording
        // the provider's new identity. Keep byte-order ties deterministic.
        for importer in importers.remove(&ready).unwrap_or_default() {
            let count = outstanding.get_mut(importer).expect("counted importer");
            *count -= 1;
            if *count == 0 {
                available.insert(importer);
            }
        }
    }

    // S14 to S16 (AT-1..AT-11): the staging tree, the staged verification and
    // the journaled swap. Every refusal before the journal removes the
    // staging and leaves the directory exactly as it was (AT-9).
    let staging = server.root.join(STAGING_DIR);
    let (converted, reused) = match build_staging(server, &original, &records, &evidence) {
        Ok(result) => result,
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    if let Err(error) = verify_staging(server, &original, &records, &evidence) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    if let Err(error) = journal_and_swap(server) {
        // An interrupted roll-forward still needs the staged state or
        // mapping. Never discard it while a recovery journal exists.
        if matches!(server.root.join(JOURNAL_FILE).try_exists(), Ok(false)) {
            let _ = fs::remove_dir_all(&staging);
        }
        return Err(error);
    }
    let mut report = json!({
        "converted": converted,
        "reused": reused,
        "publications": publications,
    });
    if !named_text_conflicts.is_empty() {
        report["named_text_conflicts"] = json!(named_text_conflicts);
    }
    Ok(report)
}

/// SC-2: the explicit scope names `(package, label)` pairs and resolves to
/// their dependency closure over historical dependency edges; SC-1 takes
/// every historical snapshot. Each edge resolves against the catalog (OR-1):
/// a dependency naming no catalog snapshot is RF-09, more than one is RF-10,
/// and a scope name that resolves to no historical snapshot is RF-06.
fn scope_closure<'a>(
    catalog: &'a BTreeMap<String, Program>,
    historical: Vec<(&'a String, &'a Program)>,
    scope: Option<&[(String, String)]>,
) -> Result<(
    BTreeMap<&'a String, ()>,
    BTreeMap<&'a String, Vec<(String, String, String)>>,
)> {
    // OR-1: index exact name/label pairs once. Record ambiguity without
    // refusing unrelated snapshots outside the requested closure.
    let mut by_label = BTreeMap::new();
    for (id, program) in catalog {
        if let Some(label) = program.selection.binding_version.as_deref() {
            by_label
                .entry((program.name.as_str(), label))
                .and_modify(|entry| *entry = None)
                .or_insert(Some((id, program)));
        }
    }
    let resolve = |name: &str, label: &str| -> Result<Option<(&'a String, &'a Program)>> {
        match by_label.get(&(name, label)) {
            Some(None) => Err(validation(format!("ambiguous dependency {name}@{label}"))),
            Some(found) => Ok(*found),
            None => Ok(None),
        }
    };
    let mut closure: BTreeMap<&'a String, ()> = BTreeMap::new();
    let mut queue: Vec<&'a String> = Vec::new();
    match scope {
        None => {
            for (id, _) in historical {
                if closure.insert(id, ()).is_none() {
                    queue.push(id);
                }
            }
        }
        Some(pairs) => {
            for (name, label) in pairs {
                let Some((id, program)) = resolve(name, label)? else {
                    return Err(validation(format!(
                        "scope selects {name}@{label}, which is absent or not historical"
                    )));
                };
                if program.unified {
                    return Err(validation(format!(
                        "scope selects {name}@{label}, which is absent or not historical"
                    )));
                }
                if closure.insert(id, ()).is_none() {
                    queue.push(id);
                }
            }
        }
    }
    // OR-1: one edge per manifest dependency, resolved to its provider
    // snapshot. The edges keep the manifest's own name order (OR-3).
    let mut edges: BTreeMap<&'a String, Vec<(String, String, String)>> = BTreeMap::new();
    while let Some(id) = queue.pop() {
        let program = &catalog[id];
        let mut resolved = Vec::new();
        for (name, label) in &program.manifest.dependencies {
            let Some((provider_id, provider)) = resolve(name, label)? else {
                return Err(validation(format!("unavailable {name} at {label}")));
            };
            if !provider.unified && closure.insert(provider_id, ()).is_none() {
                queue.push(provider_id);
            }
            resolved.push((name.clone(), label.clone(), provider_id.clone()));
        }
        edges.insert(id, resolved);
    }
    Ok((closure, edges))
}

/// The RF-08 chain (OR-3): start at the smallest remaining snapshot, follow
/// the dependency with the smallest name whose provider is still remaining,
/// and report the chain from the first occurrence of the repeated snapshot
/// to its repetition.
fn dependency_cycle_chain(
    remaining: &BTreeSet<&String>,
    edges: &BTreeMap<&String, Vec<(String, String, String)>>,
) -> String {
    let mut chain: Vec<String> = Vec::new();
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    let mut current =
        (*remaining.iter().next().expect("a cycle has remaining snapshots")).clone();
    loop {
        if let Some(start) = positions.get(&current) {
            let mut cycle = chain[*start..].to_vec();
            cycle.push(current);
            return cycle.join(" requires ");
        }
        positions.insert(current.clone(), chain.len());
        chain.push(current.clone());
        current = edges[&current]
            .iter()
            .find(|(_, _, provider)| remaining.contains(provider))
            .expect("a cycle requires a remaining provider")
            .2
            .clone();
    }
}

/// Convert one historical snapshot (S4 to S13) and admit it into the staged
/// catalog. A refusal anywhere leaves the package unconverted and aborts the
/// run (INV-3).
fn convert_package(
    server: &Server,
    conversion: Conversion<'_>,
    version_map: &BTreeMap<(String, String), String>,
    provenance: &BTreeMap<(String, String), &'static str>,
    stored: &StoredMapping,
    evidence: &Evidence,
    run_catalog: &RunCatalog,
) -> Result<PackageOutcome> {
    let Conversion { old_id, program, dependencies } = conversion;
    let name = program.name.clone();
    let label = program.selection.binding_version.clone();

    // S4 (PF-1..PF-6).
    // PF-1: the historical Snapshot ID re-derives (RF-11).
    if snapshot_id(program)? != old_id {
        return Err(validation(format!("snapshot {old_id} failed its identity check")));
    }
    // PF-2 (RF-12): the saved package directory exists and agrees with the
    // snapshot in name, selection and Snapshot ID.
    let old_path = server.package_path(program)?;
    let metadata: PackageMetadata = read_json(&old_path.join("package.json"))
        .map_err(|_| validation("saved package metadata disagrees with its snapshot"))?;
    if metadata.name != program.name
        || metadata.selection.binding_version != program.selection.binding_version
        || metadata.selection.entry_point != program.selection.entry_point
        || metadata.snapshot_id != old_id
    {
        return Err(validation("saved package metadata disagrees with its snapshot"));
    }
    // PF-3 (RF-13, D-1): the edition is enabled for the unified profile.
    if !UNIFIED_EDITIONS.contains(&program.manifest.language_version.as_str()) {
        return Err(validation(format!(
            "language version {} is not enabled for the unified profile",
            program.manifest.language_version
        )));
    }
    // PF-4 (RF-14): exactly one publication, every stamped row inside it.
    let versions = &program.tables["versions"];
    let publications = versions.len();
    if publications != 1 {
        return Err(validation(format!(
            "snapshot {old_id} holds {publications} publications or rows stamped outside the selected version"
        )));
    }
    let (old_version_hash, old_version_row) = versions.iter().next().unwrap();
    let old_binding_hash = old_version_row["binding_hash"]
        .as_str()
        .ok_or_else(|| validation(format!("snapshot {old_id} holds an unusable publication row")))?
        .to_owned();
    for table in ["bindings", "structure_bindings", "exports"] {
        if program.tables[table]
            .values()
            .any(|row| row["version_hash"].as_str() != Some(old_version_hash.as_str()))
        {
            return Err(validation(format!(
                "snapshot {old_id} holds {publications} publications or rows stamped outside the selected version"
            )));
        }
    }
    // PF-5 (RF-15, D-5) and PF-6 (RF-16): literal pins and path safety.
    check_literal_registry(program, old_id)?;
    safe_name(&name)?;
    if let Some(label) = &label {
        safe_name(label)?;
    }

    // S5 (5.2, 5.3): the manifest and the IMPORTS table. The conversion works
    // on a package copy; the historical snapshot is never written (INV-1).
    let mut package = program.package();
    let original_manifest = package.manifest.clone();
    // IM-6: classify the inline V15 c_import rows first (RF-26, RF-22), then
    // materialize them in the lossless baseline form.
    let mut c_import_identities: BTreeMap<String, String> = BTreeMap::new();
    for (key, row) in &package.tables["functions"] {
        let Some(value) = row.get("c_import") else { continue };
        if row["canonical_body"].get("foreign").is_some() {
            return Err(validation("ambiguous historical foreign declaration"));
        }
        let import: llmlang_spg::CImport = serde_json::from_value(value.clone())?;
        if import.signature.is_some() || import.effect.is_some() {
            return Err(validation("legacy inline C import carries a signature or an effect"));
        }
        c_import_identities.insert(key.clone(), c_import_identity(program, &import)?);
    }
    changes::materialize_imports(&mut package)?;
    // The imports table belongs to the V17 profiles; a V15 archive carries
    // none until the materialization stages its providers.
    let legacy_rows = package.tables.get("imports").cloned().unwrap_or_default();
    // IM-1, IM-2, IM-4, IM-5 through the baseline primitive: the exact
    // version map (RF-17), the proven system linkage evidence (RF-20, RF-21)
    // and the historical package names (IM-2).
    let migrated = llmlang_spg::unified_imports::migrate_v17_imports(
        &original_manifest,
        &legacy_rows,
        version_map,
        &evidence.system_linkages,
    )
    .map_err(validation)?;
    // IM-1 (RF-18, D-6): a provider of another edition has no
    // content-addressed exception; the registered system-package exception is
    // keyed by historical labels.
    for (dep_name, dep_label, provider_id) in dependencies {
        let provider = server.state.snapshots.get(provider_id).ok_or_else(|| {
            validation(format!("unavailable {dep_name} at {dep_label}"))
        })?;
        if provider.manifest.language_version != program.manifest.language_version {
            return Err(validation(format!(
                "cross-edition provider {dep_name} at {dep_label}: the system-package exception is keyed by historical labels"
            )));
        }
    }
    package.tables.insert(
        "imports".into(),
        llmlang_spg::unified_imports::to_rows(&migrated.imports, true).map_err(validation)?,
    );
    // MF-3: dependencies are removed (R-1). MF-1/MF-2 keep the edition and
    // the registry digest; the unified save path writes `profile` as the
    // edition (I-2).
    package.manifest.dependencies.clear();
    // MF-4: the explicit unified constructor, never inference (I-3, R-4).
    let mut converted = package.as_unified_profile().map_err(validation)?;

    // S6 (TB-1..TB-4): the unchanged-identity tables are carried row for row;
    // each identity re-derives at admission (RF-25) and the legacy structure
    // family refuses (RF-24, D-3).
    ensure_exact_structure_family(&converted.tables)?;
    check_carried_rows(program)?;
    let signature_map = stage_builtin_signatures(program, &mut converted)?;
    let (interface_map, interface_records) =
        convert_interfaces(program, &mut converted.tables, &signature_map)?;

    // S7 (FG-1..FG-6, BD-1..BD-9): FUNCTIONS. Callees convert before callers
    // in the direct-call pin order (OR-7). Foreign declarations convert at
    // the FG-4 ABI-compatibility proof (plan item 111); a local source body
    // converts through the production unified authoring projection (plan
    // item 112, BD-3) and a construct the projection does not admit refuses
    // the whole package (RF-32, D-2).
    let FunctionConversions {
        impl_map,
        records: function_records,
        named_text_conflicts,
    } = if !converted.tables["functions"].is_empty() {
        convert_functions(
            &original_manifest,
            &legacy_rows,
            &migrated,
            evidence,
            run_catalog,
            &mut converted,
        )?
    } else {
        FunctionConversions::default()
    };
    if let Some(current) = server.state.snapshots.get(&unified_key(&name)) {
        let existing = &current.tables["functions"];
        for (id, row) in converted.tables.get_mut("functions").expect("unified table set") {
            if let Some(prior) = existing.get(id).filter(|prior| {
                unified_source::same_with_existing_ast(prior, row)
            }) {
                row.clone_from(prior);
            }
        }
    }
    for old in signature_map.keys() {
        if converted.tables["functions"].values().any(|row| row["function_signature_hash"] == *old)
            || converted.tables["interfaces"].values().any(|row| row["function_signature_hash"] == *old)
        {
            return Err(validation("a restamped historical builtin signature still has a reference"));
        }
        converted.tables.get_mut("function_signatures").unwrap().remove(old);
    }
    // S11 (VF-1): historical obligations and runs certify historical
    // identities — their caller and callee pins name the old ImplHash values
    // the conversion replaced — so they are dropped from the converted
    // package before anything reads it: the publication stamp (S9) is the
    // first reader, and the retained reference check (ID-4) must not see
    // them. The obligations are derived anew over the converted bodies at
    // S12 (VF-2), where the production verifier must discharge them.
    for table in ["verification_obligations", "verification_runs"] {
        converted.tables.get_mut(table).expect("unified table set").clear();
    }
    // The unified publication view is the package's own rows (MS-2): the
    // stamp, the closure validation and the import projection are computed
    // over it, so a converted body whose direct-call pin resolves to a
    // provider implementation has no unified publication. The pin itself was
    // mapped through the run catalog (BD-4); the package refuses fail-closed
    // at this profile boundary until the publication machinery admits
    // cross-package direct-call pins.
    let own_impls: BTreeSet<&String> = converted.tables["functions"].keys().collect();
    for (key, row) in &converted.tables["functions"] {
        if row["canonical_body"].get("foreign").is_some() {
            continue;
        }
        let ir = unified_source::reference_ir(&converted, row)?;
        let mut pins = BTreeSet::new();
        obligations::collect_pins(&ir, &mut pins);
        for pin in &pins {
            if !own_impls.contains(&pin.callee_impl_hash) {
                return Err(validation(format!(
                    "converted function {key} pins the provider implementation {}, which the own publication view does not resolve: the unified profile admits no cross-package direct-call publication",
                    pin.callee_impl_hash
                )));
            }
        }
    }

    // S8 (SB-1..SB-5, ID-3, ID-4): the stamped tables and the selection.
    // Every reference to an old ImplHash is replaced through the mapping of
    // the converted declarations; the body-family increment converts no
    // further implementation, so any remaining reference is unmapped and
    // refuses (RF-39). Every replaced binding reference is recorded (MP-1).
    let entry_point = match &program.selection.entry_point {
        Some(old) => Some(mapped_identity(&impl_map, old)?),
        None => None,
    };
    let (bindings, binding_records) =
        convert_bindings(&program.tables["bindings"], &interface_map, &impl_map)?;
    // SB-5: the converted selection carries no label (6.5) and opts into the
    // publication projection, so verify and commit re-check the closure.
    let selection = Selection {
        binding_version: None,
        entry_point,
        publication_projection: true,
    };

    // S9 and S10 (MS-1..MS-7): the publication stamp is the production
    // unified write path (W-4..W-7): membership closure, VersionHash,
    // self-verifying VERSIONS row, stamped BINDINGS, STRUCTURE_BINDINGS and
    // EXPORTS rows. The record limit (RF-47) is enforced by the same save
    // path at S14.
    changes::stamp_unified_selection(&name, &mut converted, selection.entry_point.as_deref(), bindings)?;

    let mut candidate = Program {
        name: name.clone(),
        selection,
        manifest: converted.manifest.clone(),
        tables: converted.tables.clone(),
        unified: true,
    };

    // ID-4 (RF-42): after the mapping no unified table carries an old
    // ImplHash of the same package — no retained row, no retained
    // implementation reference.
    check_mapped_references(&candidate.tables, &impl_map)?;

    // MS-5 (RF-43): the publication closure validates over the candidate's
    // own publication view. The stamped tables stay in the view: the closure
    // matches the claimed binding, export and structure-binding tuples
    // against the version-stamped rows in both directions, so a converted
    // publication that carries them — for example a binding that selects the
    // converted foreign declaration — closes exactly like an imported one.
    {
        let version_hash = Server::unified_version_hash(&candidate)?;
        let document = candidate.tables["versions"][version_hash]["selected_manifest"].clone();
        let claimed: llmlang_spg::selected_manifest::SelectedManifest =
            serde_json::from_value(document.clone()).map_err(validation)?;
        let view = candidate.package();
        let graph =
            llmlang_spg::Graph::from_named_package(&view, Some(&name)).map_err(validation)?;
        check_mapped_selection(program, &graph, &document, &interface_map, &impl_map)?;
        llmlang_spg::graph_membership::validate_membership_closure(&graph, &claimed).map_err(
            |error| validation(format!("publication closure: {error}")),
        )?;
    }

    // Re-derive the call obligations before verification. Check the independent
    // inputs a repeat conversion must preserve, even when VersionHash agrees.
    server.validate_edit(&mut candidate)?;
    let inputs = candidate.publication_inputs()?;
    let derived_calls = json!(candidate.tables["verification_obligations"].keys().collect::<Vec<_>>());
    let new_version_hash = Server::unified_version_hash(&candidate)?.to_owned();
    if let Some(record) = stored.records.get(old_id) {
        for (field, derived) in [
            ("package", &json!(name)),
            ("new_version_hash", &inputs["version_hash"]),
            ("import_pins", &inputs["imports"]),
            ("derived_calls", &derived_calls),
        ] {
            if record.get(field) != Some(derived) {
                return Err(validation(format!(
                    "migration is not reproducible for snapshot {old_id}: {field} differs"
                )));
            }
        }
    }

    // VF-4: always verify against the staged catalog before comparing the
    // actual evidence. A backend failure is RF-49.
    reverify(server, &mut candidate)?;
    reuse_current_runs(server, &mut candidate)?;

    // S13: admission checks are identical to those for a fresh import.
    let key = catalog_key(&candidate)?;
    server.package_path(&candidate)?;
    server.check_binding_version(&candidate, &key)?;
    server.check_version_hash_integrity(&candidate)?;
    server.validate(&candidate)?;
    publication::check_import(server, &candidate)?;

    // MP-1 to MP-6: trace the conversion through the exact rows and pins.
    let unchanged_tables: Vec<&str> = [
        "contracts",
        "contract_rules",
        "function_signatures",
        "constants",
        "structures",
        "structure_types",
        "structure_layouts",
    ]
    .into_iter()
    .filter(|table| !program.tables[*table].is_empty())
    .collect();
    // Report identity mappings as sorted key lists. Include unselected
    // rows as well. A fresh verification run has no migrated predecessor
    // and its timestamp-dependent key must stay outside the trace (MP-5).
    let mut preserved = Map::new();
    for &table in &unchanged_tables {
        let destination = &candidate.tables[table];
        let before = &program.tables[table];
        let unaffected = if table == "function_signatures" && !signature_map.is_empty() {
            for (old, new) in &signature_map {
                if destination.contains_key(old) || !destination.contains_key(new) {
                    return Err(validation("incomplete builtin signature restamping"));
                }
            }
            let unaffected = before.iter().filter(|(key, _)| !signature_map.contains_key(*key));
            let retained = destination.iter()
                .filter(|(key, _)| !signature_map.values().any(|new| new == *key));
            if !unaffected.clone().eq(retained) {
                return Err(validation("migration changed a preserved function signature"));
            }
            unaffected.map(|(key, _)| key).collect::<Vec<_>>()
        } else {
            if before != destination {
                return Err(validation(format!("migration changed a preserved row in {table}")));
            }
            before.keys().collect::<Vec<_>>()
        };
        preserved.insert(table.to_owned(), json!(unaffected));
    }
    let mut discarded = Map::new();
    for table in ["verification_obligations", "verification_runs"] {
        if !program.tables[table].is_empty() {
            discarded.insert(table.to_owned(), json!(program.tables[table].keys().collect::<Vec<_>>()));
        }
    }
    let mut restamped = restamped_keys(
        &program.tables, &candidate.tables, &new_version_hash, &interface_map, &impl_map,
    )?;
    if !signature_map.is_empty() {
        restamped["function_signatures"] = json!(signature_map);
    }
    let row_keys = json!({
        "preserved": preserved,
        "restamped": restamped,
        "inline_imports": c_import_identities,
        "discarded": discarded,
    });
    if let Some(prior) = stored.records.get(old_id).and_then(|record| record.get("row_keys")) {
        if *prior != row_keys {
            return Err(validation(format!(
                "migration is not reproducible for snapshot {old_id}: row keys differ"
            )));
        }
    }
    let historical_profile = if program.tables.contains_key("imports") {
        "llmlang.spg.tables.v17"
    } else if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
        "llmlang.spg.tables.v16"
    } else {
        "llmlang.spg.tables.v15"
    };
    let mut import_records = Vec::new();
    for (dep_name, dep_label, _) in dependencies {
        let version = version_map
            .get(&(dep_name.clone(), dep_label.clone()))
            .ok_or_else(|| {
                validation(format!("missing version migration for {dep_name}@{dep_label}"))
            })?;
        import_records.push(json!({
            "old_kind": "dependency",
            "old_key": format!("{dep_name}@{dep_label}"),
            "new_key": format!("{dep_name}:native_package"),
            "version": version,
            "source": provenance
                .get(&(dep_name.clone(), dep_label.clone()))
                .copied()
                .unwrap_or("run"),
        }));
    }
    let inline_providers: BTreeSet<_> = c_import_identities.values().collect();
    for (import_hash, (library, kind)) in &migrated.legacy_native_keys {
        // MP-3: a linkage policy derived from a witness names the witness
        // record; a policy derived from the historical provider row itself
        // (static_archive) names that row.
        let source = evidence
            .witness_digests
            .get(import_hash)
            .cloned()
            .unwrap_or_else(|| {
                legacy_rows
                    .get(import_hash)
                    .and_then(|row| record_digest(row).ok())
                    .unwrap_or_default()
            });
        import_records.push(json!({
            "old_kind": if inline_providers.contains(import_hash) {
                "c_import"
            } else {
                "import_hash"
            },
            "old_key": import_hash,
            "new_key": format!("{library}:{}", kind.as_str()),
            "source": source,
        }));
    }
    let mut mapping_record = json!({
        "package": name,
        "language_version": program.manifest.language_version,
        "historical_profile": historical_profile,
        "old_snapshot_id": old_id,
        "old_version_label": label,
        "old_version_hash": old_version_hash,
        "old_binding_hash": old_binding_hash,
        "new_version_hash": new_version_hash,
        "import_pins": inputs["imports"],
        "derived_calls": derived_calls,
        "package_path": server.package_path(&candidate)?.strip_prefix(&server.root)
            .expect("package path below the state root"),
        "unchanged_tables": unchanged_tables,
        "row_keys": row_keys,
        "imports": import_records,
        "functions": function_records,
        "interfaces": interface_records,
        "bindings": binding_records,
    });
    if let Some(new_entry) = &candidate.selection.entry_point {
        mapping_record["entry_point"] = json!({
            "old_impl_hash": program.selection.entry_point,
            "new_impl_hash": new_entry,
        });
    }

    if stored.records.get(old_id).is_some_and(|prior| *prior != mapping_record) {
        return Err(validation(format!(
            "migration is not reproducible for snapshot {old_id}: mapping differs"
        )));
    }
    Ok(PackageOutcome {
        package_name: name,
        old_version_label: label,
        new_version_hash,
        program: candidate,
        mapping_record,
        named_text_conflicts,
    })
}

/// The old-to-new identity mapping lookup (ID-3, RF-39).
fn mapped_identity(map: &BTreeMap<String, String>, old: &str) -> Result<String> {
    map.get(old)
        .cloned()
        .ok_or_else(|| validation(format!("no migration mapping for identity {old}")))
}

#[derive(Default)]
struct FunctionConversions {
    impl_map: IdentityMap,
    records: Vec<Value>,
    named_text_conflicts: BTreeMap<String, BTreeMap<String, String>>,
}

/// S7 (OR-7): convert legacy functions after their local callees. Foreign
/// declarations require the FG-4 ABI proof. Local source uses the unified
/// authoring projection (BD-3). Refuse unknown shapes and cycles (RF-31, RF-33).
/// Return the identity mapping and durable mapping records separately from
/// any conflicting named candidates for the run report.
fn convert_functions(
    manifest: &Manifest,
    legacy_rows: &Rows,
    migrated: &llmlang_spg::unified_imports::MigratedImports,
    evidence: &Evidence,
    run_catalog: &RunCatalog,
    candidate: &mut Package,
) -> Result<FunctionConversions> {
    let tables = &candidate.tables;
    /// The stored shape of one legacy row after the IM-6 materialization.
    enum Shape {
        Local,
        Foreign,
    }
    // Classification (RF-31) and pin extraction precede the order check.
    let mut pending: BTreeMap<
        String,
        (Shape, Vec<(std::ops::Range<usize>, String)>, Value),
    > = BTreeMap::new();
    for (old, row) in &tables["functions"] {
        let body = row
            .get("canonical_body")
            .ok_or_else(|| validation("missing legacy function body"))?;
        let (shape, pins) = if let Some(source) = body.as_str() {
            let pins = upgrade::exact_call_pins(source)?;
            (Shape::Local, pins)
        } else if body["foreign"]["import_hash"].is_string() {
            (Shape::Foreign, Vec::new())
        } else {
            return Err(validation("missing legacy function body"));
        };
        pending.insert(old.clone(), (shape, pins, row.clone()));
    }
    // BD-4: the exact-contract admission view of the projection — the
    // candidate's own contracts beside the converted providers' contracts,
    // joined on the content-hash identities whose membership re-derives
    // (RF-25). Contracts keep their identities, so a required contract of a
    // cross-package pin resolves against its owning package's kept rows.
    let mut admission_view = Package::empty(manifest.clone());
    let mut contracts = tables["contracts"].clone();
    contracts.extend(run_catalog.contracts.clone());
    admission_view.tables.insert("contracts".into(), contracts);
    let mut rules = tables["contract_rules"].clone();
    rules.extend(run_catalog.contract_rules.clone());
    admission_view.tables.insert("contract_rules".into(), rules);

    // OR-7: a function is ready when every local callee is converted; ties
    // go to the smallest historical key (the BTreeMap order). Foreign
    // declarations carry no pins and convert first.
    let local: BTreeSet<String> = pending.keys().cloned().collect();
    let mut converted_set: BTreeSet<String> = BTreeSet::new();
    let mut output = FunctionConversions::default();
    loop {
        if pending.is_empty() {
            output.named_text_conflicts.retain(|_, variants| {
                let mut texts = variants.values();
                texts.next().is_some_and(|first| texts.any(|candidate| candidate != first))
            });
            return Ok(output);
        }
        let ready = pending
            .iter()
            .find(|(_, (_, pins, _))| {
                pins.iter()
                    .all(|(_, callee)| !local.contains(callee) || converted_set.contains(callee))
            })
            .map(|(key, _)| key.clone());
        let Some(ready) = ready else {
            let adjacency: BTreeMap<String, Vec<String>> = pending
                .iter()
                .map(|(key, (_, pins, _))| {
                    (
                        key.clone(),
                        pins.iter().map(|(_, callee)| callee.clone()).collect(),
                    )
                })
                .collect();
            return Err(validation(format!(
                "cycle among legacy exact calls: {}",
                function_cycle_chain(&adjacency)
            )));
        };
        let (shape, pins, row) = pending.remove(&ready).expect("ready row is pending");
        converted_set.insert(ready.clone());
        match shape {
            Shape::Local => {
                let (new_impl, record, candidate_text) = convert_local_source_body(
                    manifest,
                    run_catalog,
                    &output.impl_map,
                    &admission_view,
                    candidate,
                    &ready,
                    &row,
                    &pins,
                )?;
                if let Some(text) = candidate_text {
                    output.named_text_conflicts.entry(new_impl.clone()).or_default()
                        .insert(ready.clone(), text);
                }
                output.impl_map.insert(ready, new_impl);
                output.records.push(record);
            }
            Shape::Foreign => {
                let (new_impl, record) = convert_foreign_declaration(
                    manifest, legacy_rows, migrated, evidence, &mut candidate.tables, &ready, &row,
                )?;
                output.impl_map.insert(ready, new_impl);
                output.records.push(record);
            }
        }
    }
}

/// The RF-32 refusal of one non-admitted construct (BD-5): the projection
/// admits no partial conversion, no opaque fallback node and no lowering
/// bridge, so the construct refuses the whole package with its spelling.
fn unadmitted(old_impl: &str, construct: impl std::fmt::Display) -> ServerError {
    validation(format!(
        "function {old_impl} uses {construct}, which the canonical AST does not admit"
    ))
}

/// The spelling of the first construct of a lowered scalar IR body outside
/// the canonical subset the production projection admits
/// ([`llmlang_spg::canonical_ast::project_scalar_ir_with_references`] over
/// the empty layout catalog the unified authoring passes, BD-5). The
/// statements are `let`, `return`, `fail` and `if`; the expressions are the
/// Boolean, fixed-width integer and binding forms, the integer conversions,
/// the comparisons and checked arithmetic, and the exact direct-call and
/// package-call objects.
fn unadmitted_ir_construct(value: &Value) -> Option<String> {
    match value {
        Value::Object(fields) => {
            if fields.contains_key("exact_layout_size") {
                return Some("an exact layout query".to_owned());
            }
            // A package-call object is produced only by the lowering with a
            // resolved requirement context, which is the admitted form.
            if fields.contains_key("package_call") {
                return None;
            }
            for child in fields.values() {
                if let Some(construct) = unadmitted_ir_construct(child) {
                    return Some(construct);
                }
            }
            None
        }
        Value::Array(items) => {
            if let Some(tag) = items.first().and_then(Value::as_str) {
                let admitted = matches!(
                    tag,
                    "let" | "return"
                        | "fail"
                        | "if"
                        | "bool"
                        | "i64"
                        | "var"
                        | "integer_conversion"
                        | "bin"
                        | "i8"
                        | "i16"
                        | "i32"
                        | "u8"
                        | "u16"
                        | "u32"
                        | "u64"
                );
                if !admitted {
                    return Some(format!("the {tag} IR construct"));
                }
            }
            for child in items {
                if let Some(construct) = unadmitted_ir_construct(child) {
                    return Some(construct);
                }
            }
            None
        }
        _ => None,
    }
}

/// ID-4 and RF-42. Traverse each row once, including nested call pins.
fn check_mapped_references(tables: &Tables, prior: &IdentityMap) -> Result<()> {
    fn retained<'a>(value: &'a Value, prior: &IdentityMap) -> Option<&'a str> {
        match value {
            Value::Object(fields) => fields.iter().find_map(|(key, child)| {
                if key.contains("impl_hash") {
                    if let Some(old) = child.as_str().filter(|id| prior.contains_key(*id)) {
                        return Some(old);
                    }
                }
                retained(child, prior)
            }),
            Value::Array(items) => items.iter().find_map(|item| retained(item, prior)),
            _ => None,
        }
    }
    for (table, rows) in tables {
        for (key, row) in rows {
            let old = if prior.contains_key(key) { Some(key.as_str()) } else { retained(row, prior) };
            if let Some(old) = old {
                return Err(validation(format!("historical identity {old} is retained in {table}")));
            }
        }
    }
    Ok(())
}

/// ADR-080 preserves the unsigned size type across source spellings.
/// Rewrite only cast targets in the parsed body, never identifiers in value
/// position, strings, or the historical bytes used for BD-1.
fn restamp_size_casts(source: &str) -> Result<String> {
    use syn::visit_mut::{self, VisitMut};
    struct Casts {
        edits: Vec<std::ops::Range<usize>>,
        active_spelling: bool,
    }
    impl VisitMut for Casts {
        fn visit_expr_cast_mut(&mut self, expr: &mut syn::ExprCast) {
            if let syn::Type::Path(path) = expr.ty.as_ref() {
                if path.qself.is_none() {
                    if let Some(name) = path.path.get_ident() {
                        if name == "Usize" {
                            self.edits.push(name.span().byte_range());
                        } else if name == "USize" {
                            self.active_spelling = true;
                        }
                    }
                }
            }
            visit_mut::visit_expr_cast_mut(self, expr);
        }
    }
    let mut syntax = syn::parse_str::<syn::Block>(source).map_err(validation)?;
    let mut casts = Casts { edits: Vec::new(), active_spelling: false };
    casts.visit_block_mut(&mut syntax);
    if casts.active_spelling {
        return Err(validation("historical size casts require Usize"));
    }
    let mut active = source.to_owned();
    for range in casts.edits {
        // The replacement has exactly the original byte length.
        active.replace_range(range, "USize");
    }
    Ok(active)
}

/// BD-1 to BD-8 for one historical source body (plan item 112). The stored
/// identity re-derives under the historical formula before anything is
/// converted (BD-1, RF-35); the signature and provided contract identities
/// are kept and must resolve (BD-7, RF-36); every direct-call pin is
/// replaced by the mapped ImplHash of a callee converted earlier in this
/// package (OR-7) or of a converted provider (OR-2, OR-4), with the required
/// contract unchanged and an unresolved pin refused (BD-4, RF-34); the body
/// projects through the production unified authoring projection — the
/// typed scalar or floating projection with exact direct calls resolved
/// against the converted rows — a pure function of the
/// body, the signature, the edition, the exact call catalog and the declared
/// scope (BD-3); and the row is built and validated as a `SemanticFunction`
/// under the ADR-074 identity with the target scope copied verbatim (BD-6,
/// BD-8, RF-37). Returns the new ImplHash and the MP-1 mapping record.
fn convert_local_source_body(
    manifest: &Manifest,
    run_catalog: &RunCatalog,
    local_impl_map: &BTreeMap<String, String>,
    admission_view: &Package,
    candidate: &mut Package,
    old_impl: &str,
    row: &Value,
    pins: &[(std::ops::Range<usize>, String)],
) -> Result<(String, Value, Option<String>)> {
    let tables = &candidate.tables;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing legacy function body"))?
        .to_owned();
    // BD-7: the signature hash and the provided contract hash are kept and
    // must resolve (U-FN-8).
    let signature_hash = row["function_signature_hash"]
        .as_str()
        .ok_or_else(|| validation("missing function signature hash"))?
        .to_owned();
    let signature_text = tables["function_signatures"]
        .get(&signature_hash)
        .and_then(|row| row["function_signature_content"].as_str())
        .ok_or_else(|| {
            validation(format!("function_signature_hash {signature_hash} resolves to no row"))
        })?;
    let signature = llmlang_spg::resolve_function_signature(manifest, &signature_hash, signature_text)
        .map_err(validation)?;
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing provided contract"))?
        .to_owned();
    if !tables["contracts"].contains_key(&provided) {
        return Err(validation(format!(
            "provided_contract_hash {provided} resolves to no row"
        )));
    }
    // BD-1: the stored impl_hash is recomputed from the stored row under the
    // historical formula before anything is converted.
    let scope = llmlang_spg::target_scope(row)
        .map_err(|_| validation("invalid implementation target scope"))?;
    if changes::function_identity(&signature.typed, &row["canonical_body"], &provided, scope)?
        != old_impl
    {
        return Err(validation("legacy function implementation hash mismatch"));
    }
    if old_impl == LEGACY_LINUX_SYSCALL {
        let active = llmlang_spg::parse_function_signature(
            manifest, llmlang_spg::primitive::SYSCALL_I64_SIGNATURE,
        ).map_err(validation)?;
        let active_hash = Package::empty(manifest.clone()).stage_function_signature(&active.typed).map_err(validation)?;
        if signature.typed["result"] != "AbiResult" || !tables["function_signatures"].contains_key(&active_hash) {
            return Err(validation("unmapped historical Linux syscall signature"));
        }
        let body = unified_source::project_primitive(&source, &active.typed, &provided)?
            .ok_or_else(|| validation("missing registered Linux syscall body"))?;
        let text = unified_source::named_primitive(&source, &provided)?;
        return finish_local_conversion(&mut candidate.tables, old_impl, &active_hash, provided, scope, body, Some(text));
    }
    if let Some(ast) = unified_source::project_primitive(&source, &signature.typed, &provided)
        .map_err(|error| unadmitted(old_impl, error.message))? {
        let text = unified_source::named_primitive(&source, &provided)
            .map_err(|error| unadmitted(old_impl, error.message))?;
        return finish_local_conversion(&mut candidate.tables, old_impl, &signature_hash, provided, scope, ast, Some(text));
    }
    // The callable-form boundary of the production authoring projection: the
    // total and overflow-option forms are outside the unified increment, so
    // the projection must not silently drop the callable form of the body.
    if source.contains("total_scalar") || source.contains("try_arithmetic") {
        return Err(unadmitted(old_impl, "the total or overflow-option callable form"));
    }
    // BD-4: every direct-call pin names a callee converted earlier in this
    // package (OR-7) or a function of a provider converted earlier in the
    // run (OR-2, OR-4). The callee identity in the body is replaced by the
    // mapped ImplHash; the required contract hash is unchanged because
    // contracts keep their identities. An unresolved pin is refused (RF-34).
    let mut rewritten = source.clone();
    let mut ordered: Vec<&(std::ops::Range<usize>, String)> = pins.iter().collect();
    ordered.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, callee) in ordered {
        let mapped = local_impl_map
            .get(callee)
            .or_else(|| run_catalog.impl_map.get(callee))
            .ok_or_else(|| validation(format!("unresolved legacy exact call {callee}")))?;
        if mapped.as_str() != callee.as_str() {
            rewritten.replace_range(range.clone(), &format!("\"{mapped}\""));
        }
    }
    // ADR-049 register operations and exclusive whole-block stores have
    // separate typed projections. Only self-contained operations can move
    // without a historical provider/binding correspondence. In particular
    // a feature fallback is part of the body even on a supporting host.
    let store = signature.typed["result"] == "Unit"
        && llmlang_spg::named_function_text::unit_simd_store_parameters(
            &manifest.language_version, &signature.typed,
        ).is_ok();
    if store || llmlang_spg::named_function_text::simd::recognizes(signature_text, &rewritten) {
        if !pins.is_empty() || scalar_source::has_qualified_calls(&rewritten) {
            return Err(unadmitted(old_impl, "a SIMD call without binding correspondence"));
        }
        signature.check_unified_computation_signature()
            .map_err(|error| unadmitted(old_impl, error))?;
        let (text, ast) = if store {
            let (text, envelope) = llmlang_spg::named_function_text::NamedFunctionText::from_unit_simd_store(
                &manifest.language_version, &signature, &rewritten,
            ).map_err(|error| unadmitted(old_impl, error))?;
            unit_simd_store::check(candidate, &signature.typed, &envelope.body, &provided, scope)
                .map_err(|error| unadmitted(old_impl, error.message))?;
            (text, serde_json::to_value(envelope)?)
        } else {
            let active = restamp_size_casts(&rewritten)
                .map_err(|error| unadmitted(old_impl, error.message))?;
            unified_simd::author(candidate, &signature, &active, &provided, scope)
                .map_err(|error| unadmitted(old_impl, error.message))?
        };
        return finish_local_conversion(
            &mut candidate.tables, old_impl, &signature_hash, provided, scope, ast, Some(text),
        );
    }
    // BD-3/4: use the same typed float projection and independent named
    // replay as authoring. Resolve exact calls against the candidate as it
    // stands after OR-7, never against the original historical rows. The
    // authoring resolver requires a named, portable callee and its contract.
    if llmlang_spg::named_function_text::floating::signature(&signature).is_some() {
        signature.check_unified_computation_signature()
            .map_err(|error| unadmitted(old_impl, error))?;
        // A qualified provider needs a historical binding correspondence.
        // The current authoring catalog alone cannot establish that edge.
        if scalar_source::has_qualified_calls(&rewritten) {
            return Err(unadmitted(old_impl, "a qualified floating package call"));
        }
        let (text, ast) = unified_float::author(
            candidate, &signature, &rewritten, &provided, scope,
        ).map_err(|error| unadmitted(old_impl, error.message))?;
        return finish_local_conversion(
            &mut candidate.tables, old_impl, &signature_hash, provided, scope, ast, Some(text),
        );
    }
    // BD-3: the production projection that authors unified functions — the
    // scalar surface of the row's own signature, the historical lowering
    // with the exact requirement resolver for qualified package calls, the
    // exact direct-call catalog over the converted rows and the scalar-IR
    // projection. Every parameter and the result are scalar types; the
    // hosted main keeps its ExitStatus signature, whose body result is the
    // fixed-width integer exit status.
    let scalar_type = |spelling: &str| -> Result<llmlang_spg::canonical_ast::ScalarType> {
        serde_json::from_value(json!(spelling.to_lowercase()))
            .map_err(|_| unadmitted(old_impl, format!("the {spelling} type surface")))
    };
    let body_result = if signature.typed["result"] == "ExitStatus" {
        llmlang_spg::canonical_ast::ScalarType::I32
    } else {
        let spelling = signature.typed["result"]
            .as_str()
            .ok_or_else(|| unadmitted(old_impl, "a non-scalar result surface"))?;
        scalar_type(spelling)?
    };
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing function parameters"))?
        .iter()
        .map(|parameter| {
            let name = parameter["name"]
                .as_str()
                .ok_or_else(|| validation("missing parameter name"))?;
            let spelling = parameter["type"].as_str().ok_or_else(|| {
                unadmitted(old_impl, "a non-scalar parameter surface")
            })?;
            Ok((name.to_owned(), scalar_type(spelling)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let requirement = if scalar_source::has_qualified_calls(&rewritten) {
        Some(scalar_source::unified_requirement_context(candidate, &rewritten)?.ok_or_else(|| {
            unadmitted(old_impl, "a qualified package call")
        })?)
    } else {
        None
    };
    let lowering = |error: ServerError| unadmitted(old_impl, format!("the stored source body ({})", error.message));
    let ir = match &requirement {
        Some(context) => {
            let tags: Vec<(String, String)> = parameters.iter().map(|(name, kind)| {
                (
                    name.clone(),
                    serde_json::to_value(kind)
                        .expect("serializable scalar type")
                        .as_str()
                        .expect("scalar tag")
                        .to_owned(),
                )
            }).collect();
            scalar_source::lower_with_requirements(
                &rewritten,
                &manifest.language_version,
                &tags,
                context,
                false,
            )
            .map_err(lowering)?
        }
        None => scalar_source::lower(&rewritten, &manifest.language_version).map_err(lowering)?,
    };
    // BD-5: the projection admits no fallback. A construct outside the
    // canonical subset names itself in the refusal.
    if let Some(construct) = unadmitted_ir_construct(&ir) {
        return Err(unadmitted(old_impl, construct));
    }
    let mut resolved = BTreeSet::new();
    super::obligations::collect_pins(&ir, &mut resolved);
    let catalog_pins: Vec<_> = resolved
        .into_iter()
        .map(|call| (call.callee_impl_hash, call.required_contract_hash))
        .collect();
    // The exact call catalog of the converted rows (BD-3, BD-4): a mapped
    // pin resolves against the package's own converted rows (OR-7) or the
    // converted providers' rows (OR-2, OR-4). A call to a converted foreign
    // declaration is no scalar callable and refuses (BD-5); a pin that
    // resolves to no converted row refuses in the catalog builder.
    let mut functions_view: BTreeMap<String, Value> = BTreeMap::new();
    for (callee, _) in &catalog_pins {
        let converted_row = tables["functions"]
            .get(callee)
            .or_else(|| run_catalog.functions.get(callee));
        if let Some(row) = converted_row {
            let body = &row["canonical_body"];
            if body.get("encoding_version").is_some() && body.get("foreign").is_some() {
                return Err(unadmitted(
                    old_impl,
                    format!("a direct call to the foreign declaration {callee}"),
                ));
            }
            functions_view.insert(callee.clone(), row.clone());
        }
    }
    let catalog = if catalog_pins.is_empty() {
        BTreeMap::new()
    } else {
        let mut signatures_view = tables["function_signatures"].clone();
        signatures_view.extend(run_catalog.signatures.clone());
        let admitted = |required: &str| -> llmlang_spg::Result<()> {
            changes::check_exact_function_contract(admission_view, required)
                .map_err(|error| llmlang_spg::Error::Invalid(error.to_string()))
        };
        llmlang_spg::canonical_ast::build_exact_scalar_call_catalog(
            manifest,
            &functions_view,
            &signatures_view,
            &catalog_pins,
            scope,
            admitted,
        )
        .map_err(|error| validation(error.to_string()))?
    };
    let empty_requirements = llmlang_spg::canonical_ast::ScalarPackageCallCatalog::new();
    let requirements = match &requirement {
        Some(context) => context.packages(),
        None => &empty_requirements,
    };
    let body = llmlang_spg::canonical_ast::project_scalar_ir_with_references(
        &parameters,
        body_result,
        &ir,
        &catalog,
        requirements,
        &BTreeMap::new(),
    )
    .map_err(|error| validation(error.to_string()))?;
    let ast = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
        encoding_version: 1,
        body,
    })?;
    // Named direct references must resolve in the package's own rows. Keep
    // the checked projection for cross-package direct pins so the existing
    // publication gate can diagnose the mapped provider and refuse it.
    let named_text = if catalog_pins.iter().all(|(callee, _)| tables["functions"].contains_key(callee)) {
        Some(llmlang_spg::named_function_text::NamedFunctionText::from_ordinary_scalar(&ir, &signature, &ast)
            .map_err(validation)?.ok_or_else(|| validation(format!("legacy function {old_impl} lacks reversible named text")))?)
    } else {
        None
    };
    finish_local_conversion(&mut candidate.tables, old_impl, &signature_hash, provided, scope, ast, named_text)
}

/// BD-8: validate the canonical projection under the unified identity
/// formulas and replace the historical row in the candidate. An identical
/// projection keeps the already staged immutable row inside this one
/// offline conversion. OR-7 orders the inputs before staging (ID-5, RF-38).
fn finish_local_conversion(
    tables: &mut Tables,
    old_impl: &str,
    signature_hash: &str,
    provided: String,
    scope: (&str, &str),
    ast: Value,
    named_text: Option<llmlang_spg::named_function_text::NamedFunctionText>,
) -> Result<(String, Value, Option<String>)> {
    let mut function = llmlang_spg::semantic_identity::SemanticFunction::new(
        signature_hash,
        ast,
        &provided,
        scope.0,
        scope.1,
    )
    .map_err(validation)?;
    function.named_text = named_text;
    // Keep each spelling for the run report, including repeated identities.
    let candidate_text = function.named_text.as_ref().map(|named| named.text.clone());
    let new_impl = function.impl_hash.clone();
    let new_row = function.to_row().map_err(validation)?;
    let record = json!({
        "old_impl_hash": old_impl,
        "new_impl_hash": new_impl,
        "new_body_hash": function.body_hash,
    });
    let functions = tables.get_mut("functions").expect("unified table set");
    if let Some(prior) = functions.get(&new_impl).filter(|prior| **prior != new_row) {
        use llmlang_spg::semantic_identity::SemanticFunction;
        let prior = SemanticFunction::from_row(&new_impl, prior).map_err(validation)?;
        // This conversion has already written a row. Only the rendered
        // spelling can vary. Compare the full validated AST, signature,
        // contract, scope and every carried reference before reuse.
        let (Some(existing), Some(proposed)) = (&prior.named_text, function.named_text.as_mut()) else {
            return Err(validation("legacy implementations map to conflicting rows"));
        };
        proposed.text.clone_from(&existing.text);
        if function != prior {
            return Err(validation("legacy implementations map to conflicting rows"));
        }
    }
    functions.remove(old_impl);
    functions.entry(new_impl.clone()).or_insert(new_row);
    Ok((new_impl, record, candidate_text))
}

/// FG-1 to FG-6 for one historical foreign declaration (plan item 111). The
/// baseline FG-2/FG-3 checks run through `migrate_foreign_body`; the FG-4
/// gate (D-4) proves the ABI compatibility from recorded data before the
/// convention is converted: the recorded signature classifies under the
/// 051-052 model on the historical provider ABI with the exact inputs the
/// unified build re-derives — the recorded foreign ABI attributes when the
/// provided contract carries a `foreign_abi` rule, the default attributes
/// otherwise — and an ambiguous or potentially incompatible surface refuses
/// with the RF-30 diagnostic. The recorded foreign_effect and foreign_abi
/// rules stay in the immutable CONTRACT_RULES table (ID-6) of the converted
/// package: the unified admission validates them and the unified build
/// consumes them from the provided contract exactly like the historical
/// path (owner decision of 2026-12-15), so the conversion loses no recorded
/// semantics. The proven declaration converts into the unified canonical
/// foreign envelope under the ADR-074 identity (FG-5, FG-6, BD-6 to BD-8):
/// the signature hash, the provided contract and the exact target scope are
/// kept, the BodyHash and ImplHash re-derive under the unified formulas,
/// and the old row is replaced so no old ImplHash remains (ID-4). Returns
/// the new ImplHash and the MP-1 mapping record of the conversion.
fn convert_foreign_declaration(
    manifest: &Manifest,
    legacy_rows: &Rows,
    migrated: &llmlang_spg::unified_imports::MigratedImports,
    evidence: &Evidence,
    tables: &mut Tables,
    old_impl: &str,
    row: &Value,
) -> Result<(String, Value)> {
    let import_hash = row["canonical_body"]["foreign"]["import_hash"]
        .as_str()
        .ok_or_else(|| validation("missing legacy function body"))?
        .to_owned();
    let abi = legacy_rows
        .get(&import_hash)
        .and_then(|provider| provider["provider"]["abi"].as_str())
        .ok_or_else(|| validation("missing historical provider"))?
        .to_owned();
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing provided contract"))?
        .to_owned();
    if !tables["contracts"].contains_key(&provided) {
        return Err(validation(format!("provided_contract_hash {provided} resolves to no row")));
    }
    let declaration = llmlang_spg::unified_imports::migrate_foreign_body(
        manifest, legacy_rows, migrated, row,
    )
    .map_err(validation)?;
    // The historical foreign contract rules. The rules stay in the immutable
    // CONTRACT_RULES table (ID-6) of the converted package — the migration
    // carries the table unchanged — and the unified admission validates them
    // while the unified build consumes them from the provided contract
    // exactly like the historical path, so carrying them loses no recorded
    // semantics.
    let (effect, call_abi) = foreign_contract_rules(&tables["contract_rules"], &provided)?;
    // FG-4 (D-4): the ABI-compatibility proof over the recorded signature.
    // The unified build classifies the emitted call from exactly these
    // inputs — the recorded ABI attributes included — so a classification
    // failure is the RF-30 refusal of the conversion.
    let signature_hash = row["function_signature_hash"]
        .as_str()
        .ok_or_else(|| validation("missing function signature hash"))?
        .to_owned();
    let signature = llmlang_spg::resolve_function_signature(
        manifest,
        &signature_hash,
        tables["function_signatures"]
            .get(&signature_hash)
            .and_then(|row| row["function_signature_content"].as_str())
            .ok_or_else(|| validation(format!("function_signature_hash {signature_hash} resolves to no row")))?,
    )
    .map_err(validation)?;
    let parameters: Vec<Value> = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing foreign signature parameters"))?
        .iter()
        .map(|parameter| parameter["type"].clone())
        .collect();
    let scope = llmlang_spg::target_scope(row)
        .map_err(|_| validation("invalid implementation target scope"))?;
    let no_proof = || validation(format!("no ABI proof for {abi}: callingConvention cannot be derived"));
    let witness = evidence.abi_proofs.get(&abi).ok_or_else(no_proof)?;
    llmlang_spg::unified_imports::prove_foreign_abi_compatibility(
        &abi,
        scope,
        &manifest.language_version,
        &parameters,
        &signature.typed["result"],
        call_abi.as_ref(),
    )
    .map_err(|_| no_proof())?;
    // The unified row. The declaration resolved its exact `(library, type)`
    // slot through `migrate_foreign_body`, so the envelope admission of the
    // candidate re-derives (FG-5).
    let ast = declaration.canonical_body().map_err(validation)?;
    let mut function = llmlang_spg::semantic_identity::SemanticFunction::new(
        &signature_hash,
        ast,
        &provided,
        scope.0,
        scope.1,
    )
    .map_err(validation)?;
    function.named_text = Some(
        llmlang_spg::named_function_text::NamedFunctionText::from_foreign(&declaration)
            .map_err(validation)?,
    );
    let new_impl = function.impl_hash.clone();
    let new_row = function.to_row().map_err(validation)?;
    let record = json!({
        "old_impl_hash": old_impl,
        "new_impl_hash": new_impl,
        "new_body_hash": function.body_hash,
        "symbol": declaration.symbol,
        "abi_proof": witness,
        "library": declaration.library,
        "type": declaration.kind.as_str(),
        "foreign_effect": serde_json::to_value(&effect).map_err(validation)?,
        "foreign_abi": serde_json::to_value(&call_abi).map_err(validation)?,
    });
    let functions = tables.get_mut("functions").expect("unified table set");
    if functions.get(&new_impl).is_some_and(|prior| prior != &new_row) {
        return Err(validation("legacy implementations map to conflicting rows"));
    }
    functions.remove(old_impl);
    functions.entry(new_impl.clone()).or_insert(new_row);
    Ok((new_impl, record))
}

/// The historical foreign contract rules of one provided contract: the
/// ownership effect and the explicit call ABI predicates, read with the same
/// `{contract_hash}:{rule}` prefix scan and canonicality checks the
/// `Package::foreign_effect` primitives apply.
fn foreign_contract_rules(
    rules: &Rows,
    provided: &str,
) -> Result<(Option<llmlang_spg::CImportEffect>, Option<llmlang_spg::CImportCallAbi>)> {
    let mut effect = None;
    let mut call_abi = None;
    let prefix = format!("{provided}:");
    for (_, row) in rules
        .range(prefix.clone()..)
        .take_while(|(key, _)| key.starts_with(&prefix))
    {
        match row["kind"].as_str() {
            Some(kind) if kind == llmlang_spg::FOREIGN_EFFECT_RULE => {
                let value: llmlang_spg::CImportEffect =
                    serde_json::from_value(row["predicate"].clone()).map_err(validation)?;
                if effect.replace(value).is_some() {
                    return Err(validation("a foreign contract may declare one C import effect"));
                }
            }
            Some(kind) if kind == llmlang_spg::FOREIGN_ABI_RULE => {
                let value: llmlang_spg::CImportCallAbi =
                    serde_json::from_value(row["predicate"].clone()).map_err(validation)?;
                if serde_json::to_value(&value).map_err(validation)? != row["predicate"]
                    || value.pointer_only.windows(2).any(|pair| pair[0] >= pair[1])
                    || (value.pointer_only.is_empty() && value.variadic_after.is_none())
                {
                    return Err(validation("foreign ABI options must be canonical and nonempty"));
                }
                if call_abi.replace(value).is_some() {
                    return Err(validation("a foreign contract may specify one C call ABI"));
                }
            }
            _ => {}
        }
    }
    Ok((effect, call_abi))
}

/// The RF-33 chain, built like the OR-3 chain: from the smallest remaining
/// function, follow the smallest pending callee until a function repeats.
fn function_cycle_chain(pending: &BTreeMap<String, Vec<String>>) -> String {
    let mut chain: Vec<String> = Vec::new();
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    let mut current = pending
        .keys()
        .next()
        .expect("a cycle has pending functions")
        .clone();
    loop {
        if let Some(start) = positions.get(&current) {
            let mut cycle = chain[*start..].to_vec();
            cycle.push(current);
            return cycle.join(" calls ");
        }
        positions.insert(current.clone(), chain.len());
        chain.push(current.clone());
        current = pending[&current]
            .iter()
            .filter(|callee| pending.contains_key(*callee))
            .min()
            .expect("a cycle requires a pending callee")
            .clone();
    }
}

/// S14 (AT-2..AT-4): build the staging tree. Every entry of the package tree
/// is copied byte for byte (INV-1: a historical package is never re-saved);
/// each converted package uses the unified save path. Only exact content
/// equality permits reuse. Otherwise a verified current destination can be
/// replaced on the staged copy. The state and mapping complete the transaction.
fn build_staging(
    server: &Server,
    original: &BTreeMap<String, Program>,
    records: &[Value],
    evidence: &Evidence,
) -> Result<(Vec<String>, Vec<String>)> {
    let root = server.root.clone();
    let staging = root.join(STAGING_DIR);
    // A leftover scratch tree from an interrupted pre-journal phase is
    // removed before staging (AT-8, AT-9).
    if staging.try_exists()? {
        fs::remove_dir_all(&staging)?;
    }
    // AT-2: the staging directory is owner-only, on the same filesystem as
    // the state directory, so every swap is a rename.
    fs::DirBuilder::new().mode(0o700).create(&staging)?;
    let packages = staging.join("packages");
    fs::create_dir(&packages)?;
    // AT-3: byte-for-byte copies, including regular files, directories and
    // symbolic links.
    for entry in fs::read_dir(root.join("packages"))? {
        let entry = entry?;
        upgrade::copy_package_entry(&entry.path(), &packages.join(entry.file_name()))?;
    }
    let mut converted = Vec::new();
    let mut reused = Vec::new();
    for record in records {
        let name = record["package"]
            .as_str()
            .expect("recorded mapping package")
            .to_owned();
        let key = unified_key(&name);
        let program = &server.state.snapshots[&key];
        let destination = staging.join(record["package_path"].as_str().expect("mapped destination"));
        let parent = destination.parent().expect("nested destination");
        if parent.is_symlink() || destination.is_symlink() {
            return Err(conflict("package destination already exists"));
        }
        fs::create_dir_all(parent)?;
        if destination.try_exists()? {
            let mismatch = || conflict("package destination already exists");
            let (on_disk, loaded_key) = Server::load_snapshot(&destination).map_err(|_| mismatch())?;
            // The same name can occur twice when equivalent historical
            // versions collapse. After the first write, compare to that
            // output, even when the original directory contained older data.
            let prior = if converted.contains(&name) {
                program
            } else {
                original.get(&key).ok_or_else(mismatch)?
            };
            if loaded_key != key || !on_disk.same_stored_program(prior) {
                return Err(mismatch());
            }
            if on_disk.same_stored_program(program) {
                reused.push(name);
                continue;
            }
            // Only the staged copy is removed. The prior live directory
            // remains intact until the journaled generation swap.
            fs::remove_dir_all(&destination)?;
        } else if original.contains_key(&key) {
            return Err(conflict("the current publication is missing its live directory"));
        }
        llmlang_spg::save(
            &destination,
            &program.package(),
            SaveOptions { write_text_dump: false },
        )
        .map_err(validation)?;
        write_package_metadata(&destination, program)?;
        converted.push(name);
    }
    write_object(&staging.join("state.pb"), &server.state)?;
    write_object(&staging.join(MAPPING_FILE), &mapping_document(records, evidence))?;
    Ok((converted, reused))
}

fn mapping_document(records: &[Value], evidence: &Evidence) -> Value {
    json!({
        "kind": MAPPING_KIND,
        "algorithm": ALGORITHM_TAG,
        "evidence_digest": evidence.digest,
        "packages": records,
    })
}

/// S15 (AT-5): verify the staged tree before anything is renamed (RF-51).
fn verify_staging(
    server: &Server,
    original: &BTreeMap<String, Program>,
    records: &[Value],
    evidence: &Evidence,
) -> Result<()> {
    let root = server.root.clone();
    let staging = root.join(STAGING_DIR);
    let converted_prefixes: Vec<String> = records
        .iter()
        .filter_map(|record| record["package_path"].as_str().map(str::to_owned))
        .collect();
    // AT-5a: the digest of every copied file equals its source; the only new
    // staged entries are the converted package destinations.
    compare_trees(
        &root.join("packages"),
        &staging.join("packages"),
        "packages",
        &converted_prefixes,
    )?;
    // AT-5b and AT-5c: reload each historical and unified package through
    // the same metadata and table readers as an import. Historical inputs
    // keep their identity checks. Compare unified rows and selection directly.
    let mut expected: BTreeSet<_> = server.state.snapshots.iter()
        .filter(|(_, program)| program.unified)
        .map(|(key, _)| key)
        .collect();
    for name in fs::read_dir(staging.join("packages"))? {
        let name = name?;
        for version in fs::read_dir(name.path())? {
            let version = version?;
            let relative = format!(
                "packages/{}/{}",
                name.file_name().to_string_lossy(),
                version.file_name().to_string_lossy()
            );
            let (program, key) = Server::load_snapshot(&version.path()).map_err(|error| {
                validation(format!("staged verification failed: {relative}: {error}"))
            })?;
            // Metadata identifies the snapshot independently of its directory.
            // Check both historical labels and current publication slots.
            let installed = root.join("packages").join(name.file_name()).join(version.file_name());
            if server.package_path(&program)? != installed {
                return Err(validation(format!(
                    "staged verification failed: {relative}: package stored at the wrong path"
                )));
            }
            if program.unified {
                let current = server.state.snapshots.get(&key).ok_or_else(|| validation(format!(
                    "staged verification failed: {relative}: no current catalog entry"
                )))?;
                if !expected.remove(&key)
                    || !program.same_stored_program(current)
                {
                    return Err(validation(format!(
                        "staged verification failed: {relative}: the staged unified package does not reload equal"
                    )));
                }
                publication::check_import(server, &program).map_err(|error| {
                    validation(format!("staged verification failed: {relative}: {error}"))
                })?;
            }
        }
    }
    if let Some(key) = expected.first() {
        let name = &server.state.snapshots[*key].name;
        return Err(validation(format!(
            "staged verification failed: missing unified package {name}"
        )));
    }
    // AT-5d: the staged state holds exactly the historical snapshots of the
    // original state under their original identities and passes the state
    // checks.
    check_state_layout(&server.state)?;
    check_current_state(&server.state)?;
    // Apply the same draft and receipt checks as normal reopen against
    // the candidate catalog, before the journal makes installation durable.
    server.revalidate_workspaces(&server.state)?;
    for (id, program) in original {
        if program.unified && records.iter().any(|row| row["package"] == program.name) {
            continue;
        }
        // Reopening the installed state will also check out-of-scope
        // catalog entries, including historical workspace bases.
        if catalog_key(program)? != *id
            || !server.state.snapshots.get(id).is_some_and(|stored| stored.same_stored_program(program))
        {
            return Err(validation(format!(
                "staged verification failed: state.pb: the catalog entry {id} changed or has an invalid key"
            )));
        }
    }
    let staged_state: State = read_object(&staging.join("state.pb"))?;
    if serde_json::to_vec(&staged_state)? != serde_json::to_vec(&server.state)? {
        return Err(validation(
            "staged verification failed: state.pb: the staged state does not round-trip",
        ));
    }
    let mapping: Value = read_object(&staging.join(MAPPING_FILE))?;
    if mapping != mapping_document(records, evidence) {
        return Err(validation("staged verification failed: migration mapping differs"));
    }
    Ok(())
}

/// The recursive digest comparison of a copied tree (AT-5a, AT-3): every
/// source entry exists in the staged tree with equal content; the only
/// staged entries without a source are the converted destinations.
fn compare_trees(
    source: &Path,
    staged: &Path,
    relative: &str,
    allowed_new: &[String],
) -> Result<()> {
    let list = |path: &Path| -> Result<BTreeMap<String, fs::DirEntry>> {
        let mut entries = BTreeMap::new();
        if path.try_exists()? {
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                entries.insert(entry.file_name().to_string_lossy().into_owned(), entry);
            }
        }
        Ok(entries)
    };
    let source_entries = list(source)?;
    let staged_entries = list(staged)?;
    for (name, entry) in &source_entries {
        let staged_entry = staged_entries.get(name).ok_or_else(|| {
            validation(format!(
                "staged verification failed: {relative}/{name}: the staged copy is missing"
            ))
        })?;
        // The current unified directory is checked by reload against its
        // new catalog record, including when it replaced a prior version.
        if allowed_new.contains(&format!("{relative}/{name}")) {
            continue;
        }
        compare_entry(
            &entry.path(),
            &staged_entry.path(),
            &format!("{relative}/{name}"),
            allowed_new,
        )?;
    }
    for name in staged_entries.keys() {
        if !source_entries.contains_key(name) {
            let child = format!("{relative}/{name}");
            if !allowed_new
                .iter()
                .any(|prefix| child == *prefix || child.starts_with(&format!("{prefix}/")))
            {
                return Err(validation(format!(
                    "staged verification failed: {child}: unexpected staged entry"
                )));
            }
        }
    }
    Ok(())
}

fn compare_entry(
    source: &Path,
    staged: &Path,
    relative: &str,
    allowed_new: &[String],
) -> Result<()> {
    let mismatch =
        |reason: &str| validation(format!("staged verification failed: {relative}: {reason}"));
    let source_type = fs::symlink_metadata(source)?;
    let staged_type = fs::symlink_metadata(staged)?;
    if source_type.file_type().is_symlink() {
        if !staged_type.file_type().is_symlink() || fs::read_link(source)? != fs::read_link(staged)?
        {
            return Err(mismatch("the staged symbolic link differs from its source"));
        }
        return Ok(());
    }
    if source_type.is_dir() {
        if !staged_type.is_dir() {
            return Err(mismatch("the staged directory differs from its source"));
        }
        return compare_trees(source, staged, relative, allowed_new);
    }
    if !staged_type.is_file() || digest_file(source)? != digest_file(staged)? {
        return Err(mismatch("the staged file differs from its source"));
    }
    Ok(())
}

fn digest_file(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}

/// Commit to the entry type, exact file bytes or symlink target, and the
/// complete sorted directory inventory. Never follow links while hashing.
fn tree_digest(path: &Path, sync_staged: bool) -> Result<[u8; 32]> {
    use std::os::unix::ffi::OsStrExt;
    let metadata = fs::symlink_metadata(path)?;
    let mut digest = Sha256::new();
    if metadata.is_file() {
        digest.update(b"file");
        let mut file = File::open(path)?;
        io::copy(&mut file, &mut digest)?;
        if sync_staged {
            file.sync_all()?;
        }
    } else if metadata.is_symlink() {
        digest.update(b"link");
        digest.update(fs::read_link(path)?.as_os_str().as_bytes());
    } else if metadata.is_dir() {
        digest.update(b"directory");
        let mut names = fs::read_dir(path)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<Vec<_>>>()?;
        names.sort();
        for name in names {
            digest.update((name.as_bytes().len() as u64).to_be_bytes());
            digest.update(name.as_bytes());
            digest.update(tree_digest(&path.join(name), sync_staged)?);
        }
        if sync_staged {
            File::open(path)?.sync_all()?;
        }
    } else {
        return Err(validation("unexpected migration artifact type"));
    }
    Ok(digest.finalize().into())
}

/// Record independent digests because a crash may leave only a suffix of
/// the three verified artifacts in staging. Replayed prefixes are checked
/// at their installed paths before any further rename.
fn migration_journal(staging: &Path) -> Result<Value> {
    let mut digests = BTreeMap::new();
    for artifact in ARTIFACTS {
        // Sync copied files and their containing directories bottom-up
        // before making the journal durable. Replay only reads them.
        digests.insert(artifact, tree_digest(&staging.join(artifact), true)?);
    }
    File::open(staging)?.sync_all()?;
    Ok(json!({
        "kind": JOURNAL_KIND, "staging": STAGING_DIR,
        "artifacts": ARTIFACTS, "digests": digests,
    }))
}

/// S16 (AT-6..AT-9): write and sync the journal, run the fixed rename
/// sequence, clean up. An I/O error during the swap recovers by the journal
/// and reports the error (RF-52).
fn journal_and_swap(server: &Server) -> Result<()> {
    let root = server.root.clone();
    let staging = root.join(STAGING_DIR);
    let journal = root.join(JOURNAL_FILE);
    if root.join("packages.previous").try_exists()? {
        return Err(conflict("migration backup already exists without its journal"));
    }
    // AT-6: the journal names the staging directory and the artifacts of the
    // swap; it is written and synced before the first swap rename.
    let document = migration_journal(&staging)?;
    #[cfg(test)]
    crate::transaction_tests::exit_after("migration-staged");
    write_object(&journal, &document)?;
    #[cfg(test)]
    crate::transaction_tests::exit_after("migration-journal");
    let previous = root.join("packages.previous");
    let swapped = (|| -> Result<()> {
        fs::rename(root.join("packages"), &previous)?;
        File::open(&root)?.sync_all()?;
        #[cfg(test)]
        crate::transaction_tests::exit_after("migration-previous");
        // The fixed sequence of AT-7. The staged tree was verified before the
        // journal was written, so an interruption rolls forward (AT-8).
        swap_staged_tree(&staging, &root, &document)
    })();
    if let Err(error) = swapped {
        // RF-52: recover by the journal — roll back or roll forward — and
        // report the I/O error.
        let _ = replay_journal(&root);
        return Err(error);
    }
    finish_journal(&root)
}

/// A completed swap and a recovered one have the same cleanup boundary.
/// Keep the journal until all scratch paths have been removed and the
/// removal is durable. Repeating a partially completed cleanup is safe.
fn finish_journal(root: &Path) -> Result<()> {
    let previous = root.join("packages.previous");
    if previous.try_exists()? {
        fs::remove_dir_all(previous)?;
        #[cfg(test)]
        crate::transaction_tests::exit_after("migration-retired");
    }
    let staging = root.join(STAGING_DIR);
    if staging.try_exists()? {
        fs::remove_dir_all(staging)?;
        #[cfg(test)]
        crate::transaction_tests::exit_after("migration-clean");
    }
    let directory = File::open(root)?;
    directory.sync_all()?;
    fs::remove_file(root.join(JOURNAL_FILE))?;
    directory.sync_all()?;
    #[cfg(test)]
    crate::transaction_tests::exit_after("migration-complete");
    Ok(())
}

/// The staged renames of AT-7 after the package tree was moved away: the
/// staged packages, state file and mapping file replace their live
/// counterparts. Every step is skipped when its staged artifact is already
/// in place, so recovery is idempotent.
fn swap_staged_tree(staging: &Path, root: &Path, document: &Value) -> Result<()> {
    let mut pending = Vec::new();
    for artifact in ARTIFACTS {
        let staged = staging.join(artifact);
        let installed = root.join(artifact);
        let source = if staged.try_exists()? {
            pending.push(artifact);
            &staged
        } else {
            // AT-7 installs a prefix in order. Matching bytes at a live
            // path cannot prove a later rename happened ahead of a pending one.
            if !pending.is_empty() {
                return Err(validation(format!("out-of-order migration artifact: {artifact}")));
            }
            &installed
        };
        if document["digests"][artifact] != json!(tree_digest(source, false)?) {
            return Err(validation(format!("migration artifact digest mismatch: {artifact}")));
        }
    }
    for artifact in pending {
        fs::rename(staging.join(artifact), root.join(artifact))?;
        File::open(root)?.sync_all()?;
        File::open(staging)?.sync_all()?;
        #[cfg(test)]
        crate::transaction_tests::exit_after(artifact);
    }
    // The offline copy may have begun as a historical-only file store.
    // Retire its catalog only after all new artifacts are durable. The
    // journal and previous directory still guard a crash at this boundary.
    let historical = root.join("state.json");
    if historical.try_exists()? {
        fs::remove_file(historical)?;
        File::open(root)?.sync_all()?;
        #[cfg(test)]
        crate::transaction_tests::exit_after("migration-state-retired");
    }
    Ok(())
}

/// AT-8. With `packages.previous` present, validate the installed prefix
/// and staged suffix and finish the renames. Otherwise the interruption
/// preceded the first rename or followed retirement of the backup. In
/// either case leave the live generation alone and finish cleanup.
/// A journal that cannot be replayed refuses (RF-04).
pub(super) fn replay_journal(root: &Path) -> Result<()> {
    let journal = root.join(JOURNAL_FILE);
    if !journal.try_exists()? {
        return Ok(());
    }
    let replay = || -> Result<()> {
        let document: Value = read_object(&journal)?;
        if document["kind"].as_str() != Some(JOURNAL_KIND)
            || document["staging"].as_str() != Some(STAGING_DIR)
            || document["artifacts"] != json!(ARTIFACTS)
        {
            return Err(validation("unrecognized migration journal"));
        }
        let previous = root.join("packages.previous");
        let staging = root.join(STAGING_DIR);
        if previous.try_exists()? {
            swap_staged_tree(&staging, root, &document)?;
        }
        finish_journal(root)
    };
    replay()
        .map_err(|error| conflict(format!("migration journal cannot be replayed: {}", error.message)))
}

#[cfg(test)]
mod tests;
