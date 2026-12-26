//! Unified import declarations and deterministic linkage selection (ADR-073).
//! These logical types do not change the historical wire profiles.
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportType {
    NativePackage,
    SharedLibraryOnly,
    SharedLibraryFirst,
    StaticLibraryOnly,
    StaticLibraryFirst,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    pub library: String,
    #[serde(rename = "type")]
    pub kind: ImportType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linkage {
    Shared,
    Static,
}

impl ImportType {
    /// Canonical enum spelling, also used in the composite storage key.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NativePackage => "native_package",
            Self::SharedLibraryOnly => "shared_library_only",
            Self::SharedLibraryFirst => "shared_library_first",
            Self::StaticLibraryOnly => "static_library_only",
            Self::StaticLibraryFirst => "static_library_first",
        }
    }

    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "native_package" => Ok(Self::NativePackage),
            "shared_library_only" => Ok(Self::SharedLibraryOnly),
            "shared_library_first" => Ok(Self::SharedLibraryFirst),
            "static_library_only" => Ok(Self::StaticLibraryOnly),
            "static_library_first" => Ok(Self::StaticLibraryFirst),
            _ => Err(invalid("unknown unified import type")),
        }
    }

    /// Input availability must already incorporate target, provider and ABI eligibility.
    /// Call once during selection; a subsequent verification failure is not a fallback trigger.
    pub fn select_linkage(self, shared: bool, static_: bool) -> Result<Linkage> {
        use ImportType::*;
        match self {
            SharedLibraryOnly | SharedLibraryFirst if shared => Ok(Linkage::Shared),
            StaticLibraryOnly | StaticLibraryFirst if static_ => Ok(Linkage::Static),
            SharedLibraryFirst if static_ => Ok(Linkage::Static),
            StaticLibraryFirst if shared => Ok(Linkage::Shared),
            _ => Err(invalid("no eligible native linkage for import policy")),
        }
    }
}

impl Import {
    /// Encode a canonical flat IMPORTS row (separate from V17 storage).
    pub fn encode_record(&self) -> Result<Vec<u8>> {
        crate::record::encode_unified_import(self)
    }

    pub fn decode_record(raw: &[u8]) -> Result<Self> {
        crate::record::decode_unified_import(raw)
    }

    /// Version-independent composite key. The enum suffix has no colon,
    /// so splitting at the last colon recovers the exact library name.
    pub fn key(&self) -> String {
        format!("{}:{}", self.library, self.kind.as_str())
    }
}

/// Convert logical import rows into a deterministic keyed table.
pub fn to_rows(imports: &[Import], published: bool) -> Result<crate::Rows> {
    validate_imports(imports, published)?;
    imports.iter().map(|row| Ok((row.key(), serde_json::to_value(row)?))).collect()
}

/// Reject mismatched keys, unknown fields and noncanonical optional values.
pub fn from_rows(rows: &crate::Rows, published: bool) -> Result<Vec<Import>> {
    let mut imports = Vec::new();
    for (key, value) in rows {
        let row: Import = serde_json::from_value(value.clone())?;
        if row.key() != *key || serde_json::to_value(&row)? != *value {
            return Err(invalid("noncanonical unified import row"));
        }
        imports.push(row);
    }
    validate_imports(&imports, published)?;
    Ok(imports)
}

pub fn validate_imports(imports: &[Import], published: bool) -> Result<()> {
    let mut keys = BTreeSet::new();
    for row in imports {
        if row.library.is_empty() || row.version.as_deref() == Some("") {
            return Err(invalid("empty import library or version"));
        }
        if !keys.insert((&row.library, row.kind)) {
            return Err(invalid("duplicate import key"));
        }
        if row.kind == ImportType::NativePackage {
            match &row.version {
                Some(version) => crate::check_hash(version)?,
                None if published => return Err(invalid("published native package import has no selected version")),
                None => {}
            }
        }
    }
    Ok(())
}

/// A deterministic migration projection for candidate validation. Keep the
/// original package immutable until all references and obligations are rebuilt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigratedImports {
    pub imports: Vec<Import>,
    pub historical_package_pins: BTreeMap<String, String>,
    pub legacy_native_keys: BTreeMap<String, (String, ImportType)>,
}

/// Convert manifest dependency labels and V17 native provider records into
/// flat imports. The caller must supply admitted old-to-new version mappings
/// and proven target SDK/provider linkage evidence for system_library rows.
/// No fallback policy is introduced by migration. This does not migrate
/// function bodies, contracts, implementation hashes or verification evidence.
pub fn migrate_v17_imports(
    manifest: &crate::Manifest,
    legacy_rows: &crate::Rows,
    version_map: &BTreeMap<(String, String), String>,
    system_linkages: &BTreeMap<String, Linkage>,
) -> Result<MigratedImports> {
    let mut imports = BTreeMap::<(String, ImportType), Import>::new();
    for (name, old_version) in &manifest.dependencies {
        let version = version_map.get(&(name.clone(), old_version.clone()))
            .ok_or_else(|| invalid(format!("missing version migration for {name}@{old_version}")))?;
        let row = Import { library: name.clone(), kind: ImportType::NativePackage, version: Some(version.clone()) };
        imports.insert((name.clone(), row.kind), row);
    }
    let mut legacy_native_keys = BTreeMap::new();
    for (hash, old) in legacy_rows {
        let fields = old.as_object().ok_or_else(|| invalid("invalid legacy import row"))?;
        if fields.len() != 2 || old["import_hash"].as_str() != Some(hash.as_str()) {
            return Err(invalid("legacy import row key mismatch"));
        }
        let provider = crate::c_abi::check_import_row(manifest, hash, &old["provider"])?;
        let linkage = match provider.linkage {
            crate::CImportLinkage::StaticArchive => {
                if system_linkages.contains_key(hash) {
                    return Err(invalid("unexpected system linkage evidence for a static archive"));
                }
                Linkage::Static
            }
            crate::CImportLinkage::SystemLibrary => *system_linkages.get(hash)
                .ok_or_else(|| invalid(format!("missing proven system linkage for {hash}")))?,
            crate::CImportLinkage::StagedShared => {
                return Err(invalid("staged shared linkage is not a historical provider"));
            }
        };
        let kind = match linkage {
            Linkage::Shared => ImportType::SharedLibraryOnly,
            Linkage::Static => ImportType::StaticLibraryOnly,
        };
        let key = (provider.library.clone(), kind);
        // Different historical target-specific providers may share one flat key.
        // Preserve their original identities in the migration mapping.
        imports.entry(key.clone()).or_insert(Import {
            library: provider.library, kind, version: None,
        });
        legacy_native_keys.insert(hash.clone(), key);
    }
    let imports: Vec<_> = imports.into_values().collect();
    validate_imports(&imports, true)?;
    Ok(MigratedImports {
        imports,
        historical_package_pins: manifest.dependencies.clone(),
        legacy_native_keys,
    })
}

/// Logical foreign declaration in the new profile. Concrete target ABI and
/// selected artifact identity belong to resolution, not to this declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForeignDeclaration {
    pub library: String,
    #[serde(rename = "type")]
    pub kind: ImportType,
    pub symbol: String,
    #[serde(rename = "callingConvention")]
    pub calling_convention: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ForeignEnvelope {
    encoding_version: u32,
    foreign: ForeignDeclaration,
}

impl ForeignDeclaration {
    pub fn validate(&self) -> Result<()> {
        if self.library.is_empty() || self.kind == ImportType::NativePackage {
            return Err(invalid("foreign declaration requires a native library import"));
        }
        let mut bytes = self.symbol.bytes();
        if !bytes.next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(invalid("invalid foreign symbol"));
        }
        // C is the only currently specified convention in ADR-073.
        if self.calling_convention != "C" {
            return Err(invalid("unsupported foreign calling convention"));
        }
        Ok(())
    }

    pub fn from_body(body: &serde_json::Value) -> Result<Self> {
        let envelope: ForeignEnvelope = serde_json::from_value(body.clone())?;
        crate::canonical_ast::check_encoding_version(envelope.encoding_version)?;
        envelope.foreign.validate()?;
        Ok(envelope.foreign)
    }

    pub fn canonical_body(&self) -> Result<serde_json::Value> {
        self.validate()?;
        Ok(serde_json::json!({
            "encoding_version": crate::canonical_ast::AST_ENCODING_VERSION,
            "foreign": self,
        }))
    }

    pub fn resolve<'a>(&self, imports: &'a [Import]) -> Result<&'a Import> {
        self.validate()?;
        resolve_foreign_import(imports, &self.library, self.kind)
    }
}

/// Source fields for replaying a unified foreign function in a package
/// with the same imports and contracts. The caller chooses the local ID.
#[derive(Debug, Serialize)]
pub struct ForeignFunctionSource {
    pub signature: String,
    pub canonical_body: String,
    pub provided_contract: String,
    pub arch: String,
    pub os: String,
}

impl crate::Package {
    /// Restore both halves of a declaration by ImplHash. A symbol or BodyHash
    /// alone does not select a prototype. Resolution of the owning package's
    /// imports and contracts remains a graph obligation.
    pub fn foreign_function_source(&self, key: &str) -> Result<ForeignFunctionSource> {
        if !self.is_unified_profile() {
            return Err(invalid("expected a unified foreign function"));
        }
        let row = self.tables["functions"].get(key)
            .ok_or_else(|| invalid("missing foreign implementation"))?;
        let function = crate::semantic_identity::SemanticFunction::from_row(key, row)?;
        let declaration = ForeignDeclaration::from_body(&function.canonical_body)?;
        let named = crate::named_function_text::NamedFunctionText::from_foreign(&declaration)?;
        let prototype = self.function_signature(row)?;
        let signature = crate::function_signature_text(&prototype.typed)?;
        if self.tables["function_signatures"][&function.function_signature_hash]["function_signature_content"] != signature {
            return Err(invalid("foreign source differs from the pinned prototype"));
        }
        Ok(ForeignFunctionSource {
            signature,
            canonical_body: named.text,
            provided_contract: function.provided_contract_hash,
            arch: function.arch,
            os: function.os,
        })
    }
}

/// Convert a historical foreign body only after its old provider and exact
/// target have been validated. Preserve the old ABI outside the new body for
/// replay and require downstream identity/proof regeneration.
pub fn migrate_foreign_body(
    manifest: &crate::Manifest,
    legacy_rows: &crate::Rows,
    migrated: &MigratedImports,
    function: &serde_json::Value,
) -> Result<ForeignDeclaration> {
    let old = crate::c_abi::foreign_body(&function["canonical_body"])?
        .ok_or_else(|| invalid("expected historical V17 foreign body"))?;
    if function.get("c_import").is_some() {
        return Err(invalid("ambiguous historical foreign declaration"));
    }
    let row = legacy_rows.get(&old.import_hash).ok_or_else(|| invalid("missing historical provider"))?;
    let provider = crate::c_abi::check_import_row(manifest, &old.import_hash, &row["provider"])?;
    if provider.target()? != crate::target_scope(function)? {
        return Err(invalid("historical foreign ABI does not match exact function target"));
    }
    let (library, kind) = migrated.legacy_native_keys.get(&old.import_hash)
        .ok_or_else(|| invalid("missing historical native import mapping"))?;
    if library != &provider.library || !matches!(kind, ImportType::SharedLibraryOnly | ImportType::StaticLibraryOnly)
        || (provider.linkage == crate::CImportLinkage::StaticArchive && *kind != ImportType::StaticLibraryOnly)
    {
        return Err(invalid("incompatible historical native import mapping"));
    }
    let declaration = ForeignDeclaration {
        library: library.clone(), kind: *kind, symbol: old.symbol, calling_convention: "C".into(),
    };
    declaration.resolve(&migrated.imports)?;
    Ok(declaration)
}

/// FG-4 (D-4, plan item 111): the ABI-compatibility proof of one historical
/// foreign declaration. The unified envelope declares `callingConvention: C`
/// — the registered default C convention of the target — and the production
/// build re-derives the Function ABI Contract of the emitted call from
/// exactly the surface this proof classifies: the target profile of the
/// historical provider ABI, the C convention, the typed signature kinds, no
/// selected layouts, and the foreign ABI attributes — the recorded
/// `foreign_abi` contract rule when the provided contract carries one, the
/// default attributes otherwise. The recorded foreign_effect and foreign_abi
/// rules stay in the unchanged CONTRACT_RULES table: the unified admission
/// validates them and the unified build consumes them from the provided
/// contract exactly like the historical path (owner decision of
/// 2026-12-15), so nothing is dropped here. The proof holds when the
/// classification succeeds and its target equals the declaration's exact
/// target binding: the historical lowering and the unified lowering then
/// classify the same signature under the same model on the same ABI with
/// the same attributes, so `callingConvention: C` is lossless. Every
/// ambiguous or potentially incompatible surface fails closed (RF-30): an
/// ABI outside the registered platform system, a signature the model cannot
/// classify — an aggregate without its selected layout, a type with no C
/// ABI representation, a raw result outside its registered target —
/// attributes outside their registered target, and a classified target that
/// does not match the binding.
pub fn prove_foreign_abi_compatibility(
    historical_abi: &str,
    target: (&str, &str),
    language_version: &str,
    parameters: &[serde_json::Value],
    result: &serde_json::Value,
    call_abi: Option<&crate::CImportCallAbi>,
) -> Result<crate::abi_contract::FunctionAbiContract> {
    let contract = crate::abi_contract::function_abi_contract(
        historical_abi,
        crate::abi_contract::C_CALLING_CONVENTION,
        language_version,
        parameters,
        result,
        &BTreeMap::new(),
        call_abi.unwrap_or(&crate::CImportCallAbi::default()),
    )?;
    if (contract.arch, contract.os) != target {
        return Err(invalid(format!(
            "historical foreign ABI {historical_abi} classifies as ({}, {}), which does not match the exact target binding ({}, {})",
            contract.arch, contract.os, target.0, target.1,
        )));
    }
    Ok(contract)
}

/// Exact lookup in the caller's own import declarations. No alias, prefix,
/// version fallback or cross-policy substitution is permitted.
pub fn resolve_import<'a>(imports: &'a [Import], library: &str, kind: ImportType) -> Result<&'a Import> {
    let mut matches = imports.iter().filter(|row| row.library == library && row.kind == kind);
    let row = matches.next().ok_or_else(|| invalid("missing reachable import"))?;
    if matches.next().is_some() {
        return Err(invalid("ambiguous reachable import"));
    }
    Ok(row)
}

/// Resolve a reachable package slot to its exact selected version.
/// Unreachable declarations need not have an available provider.
pub fn selected_package_version<'a>(imports: &'a [Import], library: &str) -> Result<&'a str> {
    let row = resolve_import(imports, library, ImportType::NativePackage)?;
    let version = row.version.as_deref().ok_or_else(|| invalid("reachable package import has no selected version"))?;
    crate::check_hash(version)?;
    Ok(version)
}

/// Foreign declarations reference a native-library policy, never a package slot.
pub fn resolve_foreign_import<'a>(imports: &'a [Import], library: &str, kind: ImportType) -> Result<&'a Import> {
    if kind == ImportType::NativePackage {
        return Err(invalid("foreign declaration cannot reference native_package"));
    }
    resolve_import(imports, library, kind)
}

/// Collect exact package pins for an already target-selected set of reachable
/// slots. The graph traversal owns discovery of these slots; this function
/// deliberately never resolves unused declarations or substitutes versions.
pub fn reachable_package_pins<'a>(
    imports: &'a [Import],
    reachable: impl IntoIterator<Item = &'a str>,
) -> Result<std::collections::BTreeMap<&'a str, &'a str>> {
    let mut pins = std::collections::BTreeMap::new();
    for library in reachable {
        pins.insert(library, selected_package_version(imports, library)?);
    }
    Ok(pins)
}

/// Compare exact selected native package pins between workspace states.
/// A library is reported whenever its declared `native_package` row appears,
/// disappears, or its selected version differs between the sides — including
/// transitions through the unpinned state (a declared row with no selected
/// version) in either direction. A changed, added or removed pin requires
/// compatibility validation; this function reports changes, it does not
/// establish compatibility.
pub fn changed_package_pins(
    before: &[Import],
    after: &[Import],
) -> Result<BTreeSet<String>> {
    validate_imports(before, false)?;
    validate_imports(after, false)?;
    let pins = |rows: &[Import]| -> std::collections::BTreeMap<String, Option<String>> {
        rows.iter().filter(|row| row.kind == ImportType::NativePackage)
            .map(|row| (row.library.clone(), row.version.clone())).collect()
    };
    let old = pins(before);
    let new = pins(after);
    Ok(old.keys().chain(new.keys())
        .filter(|name| old.get(*name) != new.get(*name))
        .cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_reachable_slots_and_foreign_policies() {
        let version = "ab".repeat(32);
        let rows = vec![
            Import { library: "syscalls".into(), kind: ImportType::NativePackage, version: Some(version.clone()) },
            Import { library: "darwin_io".into(), kind: ImportType::NativePackage, version: None },
            Import { library: "System".into(), kind: ImportType::SharedLibraryOnly, version: None },
            Import { library: "System".into(), kind: ImportType::StaticLibraryOnly, version: None },
        ];
        assert_eq!(selected_package_version(&rows, "syscalls").unwrap(), version.as_str());
        assert!(selected_package_version(&rows, "darwin_io").is_err());
        assert!(selected_package_version(&rows, "sys").is_err());
        assert!(selected_package_version(&rows, "System").is_err());
        assert_eq!(resolve_foreign_import(&rows, "System", ImportType::StaticLibraryOnly).unwrap().kind, ImportType::StaticLibraryOnly);
        assert!(resolve_foreign_import(&rows, "System", ImportType::SharedLibraryFirst).is_err());
        assert!(resolve_foreign_import(&rows, "syscalls", ImportType::NativePackage).is_err());
        let duplicate = vec![rows[0].clone(), rows[0].clone()];
        assert!(selected_package_version(&duplicate, "syscalls").is_err());
    }

    #[test]
    fn reachable_pins_and_upgrade_detection() {
        let row = |library: &str, version: Option<String>| Import {
            library: library.into(), kind: ImportType::NativePackage, version,
        };
        let old = vec![row("syscalls", Some("11".repeat(32))), row("darwin_io", None)];
        let pins = reachable_package_pins(&old, ["syscalls", "syscalls"]).unwrap();
        assert_eq!(pins.len(), 1);
        assert_eq!(pins["syscalls"], "11".repeat(32).as_str());
        assert!(reachable_package_pins(&old, ["darwin_io"]).is_err());
        let mut next = old.clone();
        next.reverse();
        assert!(changed_package_pins(&old, &next).unwrap().is_empty());
        next[0].version = Some("22".repeat(32));
        assert_eq!(changed_package_pins(&old, &next).unwrap(), BTreeSet::from(["darwin_io".into()]));
        next.pop();
        assert_eq!(changed_package_pins(&old, &next).unwrap(), BTreeSet::from(["darwin_io".into(), "syscalls".into()]));
    }

    /// The primitive reports every state difference of a declared
    /// `native_package` slot: row appearance and disappearance in either
    /// version state, and the unpinned <-> pinned transitions. Equal states
    /// (including absent on both sides) and non-native rows report nothing.
    #[test]
    fn changed_pin_transition_matrix() {
        let row = |library: &str, version: Option<&str>| Import {
            library: library.into(), kind: ImportType::NativePackage,
            version: version.map(str::to_owned),
        };
        let shared = |library: &str| Import {
            library: library.into(), kind: ImportType::SharedLibraryOnly, version: None,
        };
        let v1 = "11".repeat(32);
        let v2 = "22".repeat(32);
        let cases: &[(&[Import], &[Import], &[&str])] = &[
            (&[], &[row("a", None)], &["a"]),
            (&[row("a", None)], &[], &["a"]),
            (&[row("a", None)], &[row("a", Some(&v1))], &["a"]),
            (&[row("a", Some(&v1))], &[row("a", None)], &["a"]),
            (&[row("a", Some(&v1))], &[row("a", Some(&v2))], &["a"]),
            (&[row("a", Some(&v1))], &[row("a", Some(&v1))], &[]),
            (&[row("a", None)], &[row("a", None)], &[]),
            (&[], &[], &[]),
            (&[], &[shared("a")], &[]),
            (&[shared("a")], &[row("a", Some(&v1))], &["a"]),
        ];
        for (before, after, expected) in cases {
            let expected = expected.iter().map(|name| (*name).to_owned()).collect::<BTreeSet<_>>();
            assert_eq!(changed_package_pins(before, after).unwrap(), expected, "{before:?} -> {after:?}");
        }
    }

    #[test]
    fn canonical_table_roundtrip() {
        let rows: Vec<_> = [
            ImportType::NativePackage,
            ImportType::SharedLibraryOnly,
            ImportType::SharedLibraryFirst,
            ImportType::StaticLibraryOnly,
            ImportType::StaticLibraryFirst,
        ].into_iter().map(|kind| Import {
            library: "exact.package:slot".into(), kind,
            version: Some(if kind == ImportType::NativePackage { "ab".repeat(32) } else { "1.2".into() }),
        }).collect();
        for row in &rows {
            assert_eq!(ImportType::parse(row.kind.as_str()).unwrap(), row.kind);
            assert_eq!(serde_json::to_value(row).unwrap()["type"], row.kind.as_str());
        }
        let duplicate = [rows[0].clone(), rows[0].clone()];
        assert!(validate_imports(&duplicate, true).unwrap_err().to_string().contains("duplicate import key"));
        let table = to_rows(&rows, true).unwrap();
        let mut reordered = rows.clone();
        reordered.reverse();
        assert_eq!(table, to_rows(&reordered, true).unwrap());
        assert_eq!(to_rows(&from_rows(&table, true).unwrap(), true).unwrap(), table);
        let mut invalid_table = table.clone();
        invalid_table.insert("wrong:key".into(), table.values().next().unwrap().clone());
        assert!(from_rows(&invalid_table, true).is_err());
        let mut unresolved = rows[0].clone();
        unresolved.version = None;
        assert!(to_rows(&[unresolved.clone()], true).is_err());
        assert!(to_rows(&[unresolved], false).is_ok());
        assert!(ImportType::parse("unknown").is_err());
    }

    #[test]
    fn migrate_exact_pins_without_guessing_native_linkage() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: String::new(),
            dependencies: BTreeMap::from([("builtin".into(), "0.4.32".into())]),
        };
        let mut legacy = crate::Rows::new();
        let static_provider = serde_json::json!({
            "abi": crate::LINUX_X86_64_C_ABI, "library": "support", "linkage": "static_archive",
        });
        let system_provider = serde_json::json!({
            "abi": crate::MACOS_AARCH64_C_ABI, "library": "System", "linkage": "system_library",
        });
        let static_hash = crate::c_abi::import_hash(&static_provider).unwrap();
        let system_hash = crate::c_abi::import_hash(&system_provider).unwrap();
        legacy.insert(static_hash.clone(), serde_json::json!({"import_hash": static_hash, "provider": static_provider}));
        legacy.insert(system_hash.clone(), serde_json::json!({"import_hash": system_hash, "provider": system_provider}));
        let versions = BTreeMap::from([(("builtin".into(), "0.4.32".into()), "ab".repeat(32))]);
        let evidence = BTreeMap::from([(system_hash.clone(), Linkage::Shared)]);
        assert!(migrate_v17_imports(&manifest, &legacy, &BTreeMap::new(), &evidence).is_err());
        assert!(migrate_v17_imports(&manifest, &legacy, &versions, &BTreeMap::new()).is_err());
        let plan = migrate_v17_imports(&manifest, &legacy, &versions, &evidence).unwrap();
        assert_eq!(plan.imports.len(), 3);
        assert_eq!(plan.historical_package_pins, manifest.dependencies);
        assert_eq!(selected_package_version(&plan.imports, "builtin").unwrap(), "ab".repeat(32).as_str());
        assert_eq!(plan.legacy_native_keys[&static_hash], ("support".into(), ImportType::StaticLibraryOnly));
        assert_eq!(plan.legacy_native_keys[&system_hash], ("System".into(), ImportType::SharedLibraryOnly));
        assert!(plan.imports.iter().all(|row| !matches!(row.kind, ImportType::StaticLibraryFirst | ImportType::SharedLibraryFirst)));
        let mut wrong = legacy.clone();
        wrong.get_mut(&system_hash).unwrap()["provider"]["library"] = serde_json::json!("Other");
        assert!(migrate_v17_imports(&manifest, &wrong, &versions, &evidence).is_err());
    }

    #[test]
    fn staged_shared_cannot_enter_historical_imports_or_migration() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: String::new(),
            dependencies: BTreeMap::new(),
        };
        let provider = crate::CImportProvider {
            abi: crate::LINUX_X86_64_C_ABI.into(), library: "support".into(),
            linkage: crate::CImportLinkage::StagedShared,
        };
        let mut package = crate::Package::empty(manifest.clone());
        assert!(provider.validate(&manifest).is_err());
        assert!(package.stage_c_import(&provider).is_err());
        assert!(!package.tables.contains_key("imports"));

        let mut inline = serde_json::to_value(&provider).unwrap();
        assert_eq!(inline["linkage"], "staged_shared");
        assert!(serde_json::from_value::<crate::CImportProvider>(inline.clone()).is_err());
        let hash = crate::c_abi::import_hash(&inline).unwrap();
        let rows = crate::Rows::from([(hash.clone(), serde_json::json!({
            "import_hash": hash, "provider": inline,
        }))]);
        let evidence = BTreeMap::from([(hash, Linkage::Shared)]);
        assert!(migrate_v17_imports(&manifest, &rows, &BTreeMap::new(), &evidence).is_err());

        inline["symbol"] = serde_json::json!("work");
        assert!(crate::CImport::from_value(&manifest, &inline, ("x86_64", "linux")).is_err());
    }

    #[test]
    fn foreign_convention_and_migration() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: String::new(),
            dependencies: BTreeMap::new(),
        };
        let provider = serde_json::json!({
            "abi": crate::LINUX_X86_64_C_ABI, "library": "support", "linkage": "static_archive",
        });
        let hash = crate::c_abi::import_hash(&provider).unwrap();
        let rows = crate::Rows::from([(hash.clone(), serde_json::json!({"import_hash": hash, "provider": provider}))]);
        let migrated = migrate_v17_imports(&manifest, &rows, &BTreeMap::new(), &BTreeMap::new()).unwrap();
        let mut function = serde_json::json!({
            "arch": "x86_64", "os": "linux",
            "canonical_body": {"foreign": {"import_hash": hash, "symbol": "work"}},
        });
        let declaration = migrate_foreign_body(&manifest, &rows, &migrated, &function).unwrap();
        let body = declaration.canonical_body().unwrap();
        assert_eq!(body["foreign"]["callingConvention"], "C");
        assert!(body["foreign"].get("import_hash").is_none());
        assert_eq!(ForeignDeclaration::from_body(&body).unwrap(), declaration);
        for (field, invalid) in [("library", ""), ("symbol", ""), ("symbol", "9work"), ("symbol", "bad-name")] {
            let mut wrong = body.clone();
            wrong["foreign"][field] = serde_json::json!(invalid);
            assert!(ForeignDeclaration::from_body(&wrong).is_err(), "{field}={invalid:?}");
        }
        let mut wrong = body.clone();
        wrong["foreign"]["type"] = serde_json::json!("native_package");
        assert!(ForeignDeclaration::from_body(&wrong).is_err());
        wrong = body.clone();
        wrong["foreign"]["callingConvention"] = serde_json::json!("unsupported");
        assert!(ForeignDeclaration::from_body(&wrong).is_err());
        function["os"] = serde_json::json!("windows");
        assert!(migrate_foreign_body(&manifest, &rows, &migrated, &function).is_err());
    }

    /// FG-4 (D-4, plan item 111): the proof classifies the historical
    /// signature under the 051-052 model with the exact inputs the unified
    /// build re-derives, and every ambiguous or potentially incompatible
    /// surface refuses: an ABI outside the registered platform system, a
    /// signature the model cannot classify (the raw AbiResult outside its
    /// registered target, an aggregate without its selected layout), and a
    /// classified target that does not match the binding. The recorded
    /// `foreign_abi` contract rule classifies with its explicit attributes;
    /// attributes outside their registered target refuse.
    #[test]
    fn foreign_abi_proof_gates_the_convention() {
        let version = crate::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let contract = prove_foreign_abi_compatibility(
            crate::LINUX_X86_64_C_ABI,
            ("x86_64", "linux"),
            version,
            &[serde_json::json!("I32")],
            &serde_json::json!("I32"),
            None,
        )
        .unwrap();
        assert_eq!((contract.arch, contract.os), ("x86_64", "linux"));
        assert_eq!(contract.calling_convention, crate::abi_contract::C_CALLING_CONVENTION);
        assert_eq!(contract.target_abi, crate::LINUX_X86_64_C_ABI);
        // A borrowed byte slice parameter classifies through the same model
        // on the macOS aarch64 target.
        let contract = prove_foreign_abi_compatibility(
            crate::MACOS_AARCH64_C_ABI,
            ("aarch64", "macos"),
            version,
            &[serde_json::json!("&[U8]"), serde_json::json!("I32")],
            &serde_json::json!("I64"),
            None,
        )
        .unwrap();
        assert_eq!((contract.arch, contract.os), ("aarch64", "macos"));
        assert_eq!(contract.parameters.len(), 2);

        // The recorded foreign ABI attributes classify with the proof: the
        // `open` surface of the shipped darwin_io rules passes one
        // pointer-only slice argument and a variadic promoted tail.
        let attributes = crate::CImportCallAbi {
            variadic_after: Some(2),
            pointer_only: vec![0],
        };
        let contract = prove_foreign_abi_compatibility(
            crate::MACOS_AARCH64_C_ABI,
            ("aarch64", "macos"),
            version,
            &[serde_json::json!("ByteSlice"), serde_json::json!("I32"), serde_json::json!("I32")],
            &serde_json::json!("I32"),
            Some(&attributes),
        )
        .unwrap();
        assert_eq!(contract.attributes, attributes);
        assert_eq!(contract.parameters.len(), 3);

        // The platform system does not cover the target: an ABI outside the
        // registered profiles refuses, as does a raw AbiResult outside its
        // registered macOS aarch64 result, and recorded attributes outside
        // their registered macOS aarch64 target.
        assert!(prove_foreign_abi_compatibility(
            "unknown-abi",
            ("x86_64", "linux"),
            version,
            &[serde_json::json!("I32")],
            &serde_json::json!("I32"),
            None,
        )
        .is_err());
        assert!(prove_foreign_abi_compatibility(
            crate::LINUX_X86_64_C_ABI,
            ("x86_64", "linux"),
            version,
            &[],
            &serde_json::json!("AbiResult"),
            None,
        )
        .is_err());
        assert!(prove_foreign_abi_compatibility(
            crate::LINUX_X86_64_C_ABI,
            ("x86_64", "linux"),
            version,
            &[serde_json::json!("ByteSlice")],
            &serde_json::json!("I32"),
            Some(&attributes),
        )
        .is_err());
        // An aggregate without its selected layout fails closed instead of
        // guessing the ABI.
        assert!(prove_foreign_abi_compatibility(
            crate::LINUX_X86_64_C_ABI,
            ("x86_64", "linux"),
            version,
            &[serde_json::json!({"struct_impl_hash": "cd".repeat(32)})],
            &serde_json::json!("I32"),
            None,
        )
        .is_err());
        // A classified target that does not match the exact binding refuses.
        assert!(prove_foreign_abi_compatibility(
            crate::LINUX_X86_64_C_ABI,
            ("aarch64", "macos"),
            version,
            &[serde_json::json!("I32")],
            &serde_json::json!("I32"),
            None,
        )
        .is_err());
        // A pointer-only slot that addresses no borrowed scalar slice
        // parameter refuses with the recorded attributes.
        assert!(prove_foreign_abi_compatibility(
            crate::MACOS_AARCH64_C_ABI,
            ("aarch64", "macos"),
            version,
            &[serde_json::json!("I32"), serde_json::json!("I32")],
            &serde_json::json!("I32"),
            Some(&attributes),
        )
        .is_err());
    }

    #[test]
    fn linkage_matrix() {
        use ImportType::*;
        use Linkage::*;
        let availability = [(true,true),(true,false),(false,true),(false,false)];
        for (policy, expected) in [
            (SharedLibraryOnly, [Some(Shared),Some(Shared),None,None]),
            (SharedLibraryFirst, [Some(Shared),Some(Shared),Some(Static),None]),
            (StaticLibraryOnly, [Some(Static),None,Some(Static),None]),
            (StaticLibraryFirst, [Some(Static),Some(Shared),Some(Static),None]),
            (NativePackage, [None;4]),
        ] {
            for ((shared, static_), expected) in availability.into_iter().zip(expected) {
                assert_eq!(policy.select_linkage(shared, static_).ok(), expected);
            }
        }
    }

    #[test]
    fn package_selection_and_flat_keys() {
        let mut row = Import { library: "builtin".into(), kind: ImportType::NativePackage, version: None };
        assert!(validate_imports(&[row.clone()], false).is_ok());
        assert!(validate_imports(&[row.clone()], true).is_err());
        row.version = Some("ab".repeat(32));
        assert!(validate_imports(&[row.clone()], true).is_ok());
        assert!(validate_imports(&[row.clone(), row.clone()], true).is_err());
        let json = serde_json::to_value(&row).unwrap();
        assert_eq!(json["type"], "native_package");
        assert!(json.get("importHash").is_none());
        assert_eq!(serde_json::from_value::<Import>(json).unwrap(), row);
    }
}


/// Split authored package/interface paths without losing segment boundaries.
/// Both dotted names and source namespace separators are accepted; a lone
/// colon or empty segment is invalid. The catalog retains exact names.
pub(crate) fn qualified_segments(path: &str) -> Result<Vec<&str>> {
    let mut parts = Vec::new();
    let mut rest = path;
    loop {
        let end = rest.find(|c| c == '.' || c == ':').unwrap_or(rest.len());
        let part = &rest[..end];
        if part.is_empty() || part.chars().any(char::is_whitespace) {
            return Err(invalid("invalid qualified path segment"));
        }
        parts.push(part);
        if end == rest.len() { break; }
        let separator = &rest[end..];
        rest = if let Some(tail) = separator.strip_prefix("::") {
            tail
        } else if let Some(tail) = separator.strip_prefix('.') {
            tail
        } else {
            return Err(invalid("invalid qualified path separator"));
        };
    }
    Ok(parts)
}

/// Does the declared package slot prefix the qualified interface name as an
/// exact path prefix (no partial segments and never a whole-name match)?
/// Resolution accepts a qualified interface only under slots satisfying this
/// relation, so callers can enumerate retained requirements without
/// re-implementing the segment rules.
pub fn slot_prefixes_interface(slot: &str, interface: &str) -> Result<bool> {
    let prefix = qualified_segments(slot)?;
    let full = qualified_segments(interface)?;
    Ok(prefix.len() < full.len() && full.starts_with(&prefix))
}

/// Resolve against exact import slots and explicit (slot, qualified interface)
/// pairs from an already authorized catalog. Does not select a provider or
/// infer ownership from a flattened name. Reject every ambiguous match.
pub fn resolve_qualified_interface<'a>(
    authored: &str,
    imports: &[Import],
    candidates: &'a [(String, String)],
) -> Result<(&'a str, &'a str)> {
    validate_imports(imports, false)?;
    let wanted = qualified_segments(authored)?;
    let mut matches = BTreeSet::new();
    for (slot, interface) in candidates {
        let prefix = qualified_segments(slot)?;
        let full = qualified_segments(interface)?;
        if prefix.len() >= full.len() || !full.starts_with(&prefix) {
            return Err(invalid("qualified interface does not belong to package slot"));
        }
        if full == wanted && imports.iter().any(|row|
            row.kind == ImportType::NativePackage && row.library == *slot)
        {
            matches.insert((slot.as_str(), interface.as_str()));
        }
    }
    if matches.len() != 1 {
        return Err(invalid(if matches.is_empty() {
            "missing qualified package interface"
        } else {
            "ambiguous qualified package interface"
        }));
    }
    Ok(matches.into_iter().next().unwrap())
}

#[cfg(test)]
mod qualified_interface_tests {
    use super::*;
    fn slot(name: &str) -> Import {
        Import { library: name.into(), kind: ImportType::NativePackage, version: None }
    }

    #[test]
    fn exact_dotted_slot_and_nested_namespace() {
        let candidates = vec![("org.pkg".into(), "org.pkg.io.read".into())];
        assert_eq!(resolve_qualified_interface("org.pkg::io::read", &[slot("org.pkg")], &candidates).unwrap(),
            ("org.pkg", "org.pkg.io.read"));
        assert_eq!(resolve_qualified_interface("org::pkg::io::read", &[slot("org.pkg")], &candidates).unwrap(),
            ("org.pkg", "org.pkg.io.read"));
        for malformed in ["org:pkg::io::read", "org..pkg::io::read", "::org.pkg::io::read", "org.pkg::io::read::", "alias::io::read", "org.pkg::write"] {
            assert!(resolve_qualified_interface(malformed, &[slot("org.pkg")], &candidates).is_err());
        }
        assert!(resolve_qualified_interface("org.pkg::io::read", &[slot("org")], &candidates).is_err());
    }

    #[test]
    fn overlapping_slots_do_not_guess_longest_prefix() {
        let candidates = vec![
            ("org".into(), "org.pkg.io.read".into()),
            ("org.pkg".into(), "org.pkg.io.read".into()),
        ];
        assert!(resolve_qualified_interface("org::pkg::io::read", &[slot("org"), slot("org.pkg")], &candidates).is_err());
        assert_eq!(resolve_qualified_interface("org::pkg::io::read", &[slot("org.pkg")], &candidates).unwrap().0, "org.pkg");
    }
}
