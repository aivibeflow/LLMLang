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

#[cfg(test)]
mod tests {
    use super::*;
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
