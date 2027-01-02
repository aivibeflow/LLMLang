//! Package language definitions and the append-only component registry.

use super::{invalid, Manifest, Result};
use sha2::{Digest, Sha256};

pub const LANGUAGE_VERSION: &str = "0.1.0.0.0";
pub const F64_LANGUAGE_VERSION: &str = "0.2.1.0.0";
pub const F32_LANGUAGE_VERSION: &str = "0.3.2.0.0";
pub const INITIAL_SMALL_FLOAT_LANGUAGE_VERSION: &str = "0.4.3.0.0";
pub const SMALL_FLOAT_LANGUAGE_VERSION: &str = "0.4.4.0.0";
pub const F80_LANGUAGE_VERSION: &str = "0.5.5.0.0";
pub const UNSIGNED_LANGUAGE_VERSION: &str = "1.5.6.0.0";
pub const SIMD_LANGUAGE_VERSION: &str = "1.5.7.0.0";
pub const CALLABLE_EFFECTS_LANGUAGE_VERSION: &str = "2.5.8.1.1";
pub const EXACT_LAYOUTS_LANGUAGE_VERSION: &str = "2.5.9.1.1";
pub const SUPPORTED_LANGUAGE_VERSIONS: &[&str] = &[
    LANGUAGE_VERSION,
    F64_LANGUAGE_VERSION,
    F32_LANGUAGE_VERSION,
    INITIAL_SMALL_FLOAT_LANGUAGE_VERSION,
    SMALL_FLOAT_LANGUAGE_VERSION,
    F80_LANGUAGE_VERSION,
    UNSIGNED_LANGUAGE_VERSION,
    SIMD_LANGUAGE_VERSION,
    CALLABLE_EFFECTS_LANGUAGE_VERSION,
    EXACT_LAYOUTS_LANGUAGE_VERSION,
];

/// Resolve a floating-point type under an exact language version.
pub fn float_kind(version: &str, name: &str) -> Option<&'static str> {
    match (version, name) {
        (
            F64_LANGUAGE_VERSION
            | F32_LANGUAGE_VERSION
            | INITIAL_SMALL_FLOAT_LANGUAGE_VERSION
            | SMALL_FLOAT_LANGUAGE_VERSION
            | F80_LANGUAGE_VERSION
            | UNSIGNED_LANGUAGE_VERSION
            | SIMD_LANGUAGE_VERSION
            | CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "F64",
        ) => Some("f64"),
        (
            F32_LANGUAGE_VERSION
            | INITIAL_SMALL_FLOAT_LANGUAGE_VERSION
            | SMALL_FLOAT_LANGUAGE_VERSION
            | F80_LANGUAGE_VERSION
            | UNSIGNED_LANGUAGE_VERSION
            | SIMD_LANGUAGE_VERSION
            | CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "F32",
        ) => Some("f32"),
        (
            INITIAL_SMALL_FLOAT_LANGUAGE_VERSION
            | SMALL_FLOAT_LANGUAGE_VERSION
            | F80_LANGUAGE_VERSION
            | UNSIGNED_LANGUAGE_VERSION
            | SIMD_LANGUAGE_VERSION
            | CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "F16",
        ) => Some("F16"),
        (F80_LANGUAGE_VERSION | UNSIGNED_LANGUAGE_VERSION | SIMD_LANGUAGE_VERSION
            | CALLABLE_EFFECTS_LANGUAGE_VERSION, "F80") => {
            Some("F80")
        }
        (INITIAL_SMALL_FLOAT_LANGUAGE_VERSION, "E4M3FN")
        | (
            SMALL_FLOAT_LANGUAGE_VERSION
            | F80_LANGUAGE_VERSION
            | UNSIGNED_LANGUAGE_VERSION
            | SIMD_LANGUAGE_VERSION
            | CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "F8E4M3FN",
        ) => Some("F8E4M3FN"),
        (INITIAL_SMALL_FLOAT_LANGUAGE_VERSION, "E5M2")
        | (
            SMALL_FLOAT_LANGUAGE_VERSION
            | F80_LANGUAGE_VERSION
            | UNSIGNED_LANGUAGE_VERSION
            | SIMD_LANGUAGE_VERSION
            | CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "F8E5M2",
        ) => Some("F8E5M2"),
        _ => None,
    }
}

/// Whether this edition includes the SIMD types and lowering surface.
pub fn supports_simd(version: &str) -> bool {
    matches!(version, SIMD_LANGUAGE_VERSION | CALLABLE_EFFECTS_LANGUAGE_VERSION)
}

const COMPONENTS: &[&str] = &[
    "syntax",
    "core_semantics",
    "type_system",
    "effects_execution",
    "modules_packages",
];

pub fn language_component_registry_digest() -> String {
    let mut digest = Sha256::new();
    digest.update(b"LLMLANG\0language-component-registry\0");
    for component in COMPONENTS {
        digest.update((component.len() as u32).to_be_bytes());
        digest.update(component.as_bytes());
    }
    format!("{:x}", digest.finalize())
}

pub(crate) fn check_manifest(manifest: &Manifest, supported_versions: &[&str]) -> Result<()> {
    if manifest.language_component_registry_digest != language_component_registry_digest() {
        return Err(invalid("unknown language component registry digest"));
    }
    let parts: Vec<_> = manifest.language_version.split('.').collect();
    if parts.len() != COMPONENTS.len()
        || parts.iter().any(|part| {
            part.is_empty()
                || (part.len() > 1 && part.starts_with('0'))
                || !part.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        return Err(invalid("invalid manifest language_version"));
    }
    if !SUPPORTED_LANGUAGE_VERSIONS.contains(&manifest.language_version.as_str())
        || !supported_versions.contains(&manifest.language_version.as_str())
    {
        return Err(invalid(format!(
            "unsupported language_version {}",
            manifest.language_version
        )));
    }
    Ok(())
}

/// ADR-091 structural fixtures only. No reader advertises this definition.
#[cfg(test)]
pub(crate) const OUTCOME_EFFECTS_CANDIDATE: &str = "2.5.8.2.1";

#[test]
fn candidate_changes_only_effects_execution() {
    let mut revisions: Vec<_> = CALLABLE_EFFECTS_LANGUAGE_VERSION.split('.').collect();
    assert_eq!(revisions.len(), COMPONENTS.len());
    let effects = COMPONENTS.iter().position(|&id| id == "effects_execution").unwrap();
    assert_eq!(revisions[effects], "1");
    revisions[effects] = "2";
    assert_eq!(revisions.join("."), OUTCOME_EFFECTS_CANDIDATE);
    assert!(!SUPPORTED_LANGUAGE_VERSIONS.contains(&OUTCOME_EFFECTS_CANDIDATE));
}
