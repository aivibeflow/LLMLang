//! Unified import declarations and deterministic linkage selection (ADR-073).
//! These logical types do not change the historical wire profiles.
use crate::abi_contract::{C_CALLING_CONVENTION, WIN64_CALLING_CONVENTION};
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Derive a receipt from the selected provider's live import rows.
pub fn provider_inputs_from_rows(version: &str, rows: &crate::Rows) -> Result<String> {
    from_rows(rows, true)?;
    let imports = rows.iter().map(|(slot, row)| (slot, &row["version"])).collect::<BTreeMap<_, _>>();
    dependent_provider_inputs(version, &serde_json::to_value(imports)?)
}

/// Bind a provider version to its exact import map in a dependency receipt.
pub fn dependent_provider_inputs(version: &str, imports: &serde_json::Value) -> Result<String> {
    use sha2::{Digest, Sha256};
    crate::check_hash(version)?;
    if !imports.is_object() {
        return Err(invalid("missing dependent provider import pins"));
    }
    let input = serde_json::to_vec(&("llmlang-dependent-provider-inputs/v1", version, imports))?;
    Ok(hex::encode(Sha256::digest(input)))
}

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
    /// The text projection and the wire encoder must accept the same
    /// logical row as the table reader. An absent version is omitted.
    pub(crate) fn from_row(key: &str, value: &serde_json::Value) -> Result<Self> {
        let row: Self = serde_json::from_value(value.clone())
            .map_err(|error| invalid(format!("imports: {error}")))?;
        if row.key() != key {
            return Err(invalid("imports: row key does not match primary key columns"));
        }
        if serde_json::to_value(&row)? != *value {
            return Err(invalid("noncanonical unified import row"));
        }
        Ok(row)
    }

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
        imports.push(Import::from_row(key, value)?);
    }
    validate_imports(&imports, published)?;
    Ok(imports)
}

/// Check the character set shared by catalog names and native package imports.
pub fn is_ascii_package_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| (b' '..=b'~').contains(&byte))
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
            if !is_ascii_package_name(&row.library) {
                return Err(invalid("package name must contain only printable ASCII characters"));
            }
            match &row.version {
                Some(version) => crate::check_hash(version)?,
                None if published => return Err(invalid("published native package import has no selected version")),
                None => {}
            }
        }
    }
    Ok(())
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
        // The graph checks the target and signature once both are resolved.
        if !matches!(
            self.calling_convention.as_str(),
            C_CALLING_CONVENTION | WIN64_CALLING_CONVENTION
        ) {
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
    fn staged_shared_cannot_enter_non_unified_imports() {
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
        inline["symbol"] = serde_json::json!("work");
        assert!(crate::CImport::from_value(&manifest, &inline, ("x86_64", "linux")).is_err());
    }

    #[test]
    fn foreign_convention_is_part_of_the_body() {
        let declaration = ForeignDeclaration {
            library: "support".into(),
            kind: ImportType::StaticLibraryOnly,
            symbol: "work".into(),
            calling_convention: C_CALLING_CONVENTION.into(),
        };
        let body = declaration.canonical_body().unwrap();
        assert_eq!(body["foreign"]["callingConvention"], "C");
        assert!(body["foreign"].get("import_hash").is_none());
        assert_eq!(ForeignDeclaration::from_body(&body).unwrap(), declaration);
        // Calling convention belongs to the symbol even under the same import.
        let mut win64 = declaration.clone();
        win64.calling_convention = WIN64_CALLING_CONVENTION.into();
        assert_eq!(
            crate::semantic_identity::body_hash(&win64.canonical_body().unwrap()).unwrap(),
            "d0c843dc0b1d75f40987d910593e49843e0c40bcd32d2a0ca9572cb050685591",
        );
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

/// Compare source path segments without changing either retained identity.
pub fn same_qualified_path(left: &str, right: &str) -> Result<bool> {
    Ok(qualified_segments(left)? == qualified_segments(right)?)
}

/// A source path identifies segments, while the interface hash retains the
/// exact separators. Reject aliases before matching a contract or target.
pub fn unique_qualified_path<'a, T>(
    authored: &str, candidates: impl Iterator<Item = (&'a str, T)>,
) -> Result<Option<T>> {
    let mut resolved = None;
    for (name, entry) in candidates {
        if same_qualified_path(name, authored)? {
            if resolved.is_some() {
                return Err(invalid(format!("ambiguous local interface {authored}")));
            }
            resolved = Some(entry);
        }
    }
    Ok(resolved)
}

/// Resolve one local prototype while retaining its exact interface key.
pub fn local_interface<'a>(
    interfaces: &'a crate::Rows, authored: &str,
) -> Result<Option<(&'a String, &'a serde_json::Value)>> {
    unique_qualified_path(authored, interfaces.iter().filter_map(|(key, row)| {
        Some((row["name"].as_str()?, (key, row)))
    }))
}

/// Return the retained namespace and terminal symbol, accepting either
/// separator. Do not rewrite the qualified spelling used in interface pins.
pub fn interface_parts(name: &str) -> Result<(&str, &str)> {
    let parts = qualified_segments(name)?;
    let [_, .., symbol] = parts.as_slice() else {
        return Err(invalid("expected a qualified interface name"));
    };
    let prefix = &name[..name.len() - symbol.len()];
    let namespace = prefix.strip_suffix("::").or_else(|| prefix.strip_suffix('.'))
        .ok_or_else(|| invalid("expected a qualified interface name"))?;
    Ok((namespace, symbol))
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

/// Enumerate all exact slots and retained prototypes that could denote
/// this source path. No matching slot permits a local lookup. An imported
/// path without its required prototype has a present, empty candidate set.
pub fn retained_qualified_candidates(
    imports: &[Import], interfaces: &crate::Rows, authored: &str,
) -> Result<Option<Vec<(String, String)>>> {
    let names = interfaces.values().map(|row| {
        row["name"].as_str().ok_or_else(|| invalid("missing interface name"))
    });
    retained_qualified_names(imports, names, authored)
}

pub(crate) fn retained_qualified_names<'a>(
    imports: &[Import], names: impl Iterator<Item = Result<&'a str>>, authored: &str,
) -> Result<Option<Vec<(String, String)>>> {
    let mut slots = Vec::new();
    for import in imports.iter().filter(|row| row.kind == ImportType::NativePackage) {
        if slot_prefixes_interface(&import.library, authored)? {
            slots.push(&import.library);
        }
    }
    if slots.is_empty() {
        return Ok(None);
    }
    let mut candidates = Vec::new();
    for name in names {
        let name = name?;
        if same_qualified_path(name, authored)? {
            candidates.extend(slots.iter().map(|slot| ((*slot).clone(), name.to_owned())));
        }
    }
    Ok(Some(candidates))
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
    unique_qualified_match(matches.into_iter())
}

/// Both callers supply distinct pairs of exact slot and interface spellings.
pub(crate) fn unique_qualified_match<'a>(
    mut matches: impl Iterator<Item = (&'a str, &'a str)>,
) -> Result<(&'a str, &'a str)> {
    let first = matches.next().ok_or_else(|| invalid("missing qualified package interface"))?;
    if matches.next().is_some() {
        return Err(invalid("ambiguous qualified package interface"));
    }
    Ok(first)
}

#[cfg(test)]
mod qualified_interface_tests {
    use super::*;
    fn slot(name: &str) -> Import {
        Import { library: name.into(), kind: ImportType::NativePackage, version: None }
    }

    #[test]
    fn exact_dotted_slot_and_nested_namespace() {
        for (name, namespace) in [
            ("org.pkg.io.read", "org.pkg.io"),
            ("org.pkg::io::read", "org.pkg::io"),
            ("org::pkg.io.read", "org::pkg.io"),
            ("org::read", "org"),
        ] {
            assert_eq!(interface_parts(name).unwrap(), (namespace, "read"));
        }
        for invalid in ["read", ".read", "org.:read", "org..io.read", "org::io::"] {
            assert!(interface_parts(invalid).is_err());
        }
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
