//! Unified import declarations and deterministic linkage selection (ADR-073).
//! These logical types do not change the historical wire profiles.
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
/// A changed, added or removed pin requires compatibility validation; this
/// function reports changes, it does not establish compatibility.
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
