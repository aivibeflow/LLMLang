//! ADR-076 source selection and bootstrap metadata inspection only.
//!
//! Keep these requests out of BUILD_TARGETS. That native registry also
//! controls stored row validation, binding coverage and graph publication.
//! A profile digest here is a caller's reference, never admission evidence.
use crate::{capabilities, check_hash, check_manifest, invalid, structure, Package, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

/// Identifies a source family, independently of the eventual execution ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceTarget {
    C,
    Rust,
    JavaScript,
}

impl SourceTarget {
    pub fn parse(arch: &str, os: &str) -> Result<Self> {
        if !arch.is_empty() {
            return Err(invalid("source emission requires empty arch"));
        }
        match os {
            "c-lang" => Ok(Self::C),
            "rust-lang" => Ok(Self::Rust),
            "js-lang" => Ok(Self::JavaScript),
            _ => Err(invalid("unregistered source emission OS")),
        }
    }

    pub fn pair(self) -> (&'static str, &'static str) {
        (
            "",
            match self {
                Self::C => "c-lang",
                Self::Rust => "rust-lang",
                Self::JavaScript => "js-lang",
            },
        )
    }

    /// Query exact source scope first, then portable scope only. The lookup
    /// must use exact keys, as for the ordinary structure selector.
    pub fn select<T>(
        self,
        lookup: impl FnMut(&str, &str) -> Result<Option<T>>,
    ) -> Result<Option<T>> {
        structure::select_target(self.pair(), lookup)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Member {
    arch: String,
    os: String,
    profile_digest: String,
    language_version: String,
    language_component_registry_digest: String,
    registry_digest: String,
    available_features: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    target_profile: String,
    members: [Member; 2],
    allowlist: Vec<String>,
}

/// Even a well-formed declaration cannot authorize source emission.
/// No toolchain, host, grants or reachable program have been verified.
#[derive(Debug, PartialEq, Eq)]
pub enum BootstrapInspection {
    Unsupported {
        /// Identity of the normalized declaration, independent of package contents.
        metadata_digest: String,
        declared_intersection: Vec<String>,
        allowlist: Vec<String>,
    },
}

/// Match the registry identity used by publication and dependency upgrade.
pub fn registry_digest() -> Result<String> {
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(&(
        "adr-076/v1",
        capabilities::NAMES,
    ))?)))
}

/// Inspect a JSON declaration against the selected unified package edition.
/// Supply `target_profile = "bootstrap"`, a project `allowlist`, and two
/// `members`. Each declares `arch`, `os`, a lowercase SHA-256 `profile_digest`,
/// the package's `language_version` and `language_component_registry_digest`,
/// the current feature `registry_digest` and its `available_features`.
/// Member order is immaterial. Feature arrays must already be canonical.
/// The allowlist may be narrower than the declared intersection. Reachable
/// requirements and member evidence remain outside this metadata check.
pub fn inspect_bootstrap(package: &Package, input: &[u8]) -> Result<BootstrapInspection> {
    if !package.is_unified_profile() {
        return Err(invalid("bootstrap inspection requires a unified package"));
    }
    check_manifest(&package.manifest, crate::SUPPORTED_LANGUAGE_VERSIONS)?;
    let Request {
        target_profile,
        members: [a, b],
        allowlist,
    } = serde_json::from_slice(input)?;
    if target_profile != "bootstrap" {
        return Err(invalid("expected bootstrap target_profile"));
    }
    let (c, rust) = match (
        SourceTarget::parse(&a.arch, &a.os)?,
        SourceTarget::parse(&b.arch, &b.os)?,
    ) {
        (SourceTarget::C, SourceTarget::Rust) => (a, b),
        (SourceTarget::Rust, SourceTarget::C) => (b, a),
        _ => return Err(invalid("bootstrap requires one C and one Rust profile")),
    };
    let registry = registry_digest()?;
    for member in [&c, &rust] {
        check_hash(&member.profile_digest)?;
        if member.language_version != package.manifest.language_version
            || member.language_component_registry_digest
                != package.manifest.language_component_registry_digest
            || member.registry_digest != registry
        {
            return Err(invalid("source profile edition or registry mismatch"));
        }
        capabilities::validate(&member.available_features).map_err(invalid)?;
    }
    capabilities::validate(&allowlist).map_err(invalid)?;
    let common: Vec<_> = c
        .available_features
        .iter()
        .filter(|name| rust.available_features.binary_search(name).is_ok())
        .cloned()
        .collect();
    for required in ["lang.type.i64", "lang.type.u64"] {
        if !allowlist.iter().any(|name| name == required) {
            return Err(invalid(format!("bootstrap allowlist lacks {required}")));
        }
    }
    for name in &allowlist {
        if common.binary_search(name).is_err() {
            return Err(invalid(format!(
                "bootstrap feature outside intersection: {name}"
            )));
        }
    }
    Ok(BootstrapInspection::Unsupported {
        metadata_digest: crate::semantic_identity::identity(
            "llmlang-source-profile-declaration/v1",
            &json!({"target_profile":target_profile,"members":[c,rust],"allowlist":allowlist}),
        )?,
        declared_intersection: common,
        allowlist,
    })
}
