//! Candidate model for native library artifacts (ADR-073 plan item 048).
//!
//! The model is pure: the caller supplies the artifact environment (which
//! artifacts exist, in which form, from which provenance), and the model
//! derives the candidates eligible for one exact import slot on one build
//! target. Filesystem discovery, catalog lookup, header-level machine checks
//! and linkage selection stay outside this model: production discovery lives
//! in the server build path (`resolve_archive`, SDK probes), and linkage
//! selection is plan item 049. Every ineligible artifact is excluded before
//! linkage selection; an empty eligible set, an unadmitted target or
//! conflicting artifact identities fail closed.
use crate::c_abi::{LINUX_X86_64_C_ABI, MACOS_AARCH64_C_ABI};
use crate::unified_imports::{Import, ImportType, Linkage, validate_imports};
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Admitted ABI identifiers for native artifact candidates. The supported
/// set follows the historical C import ABI registry (`CImportProvider` and
/// `import_target`) and the native compiler targets of the build path.
pub const SUPPORTED_ABI_TARGETS: &[&str] = &[LINUX_X86_64_C_ABI, MACOS_AARCH64_C_ABI];

/// Linkage form of an available artifact file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactForm {
    /// A static archive (`.a`) linked at build time.
    StaticArchive,
    /// A shared library (`.so`/`.dylib`) linked at build time.
    SharedLibrary,
}

/// Where the artifact environment obtained the artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactProvenance {
    /// A provider archive staged with the build environment: a state-root
    /// native-library directory, `LIBRARY_PATH`, or a compiler default path.
    Staged,
    /// A system SDK provider, such as a macOS SDK dylib.
    System,
}

/// One native artifact the environment reports as available. The environment
/// owns discovery and content validation; this record carries only the facts
/// the candidate model needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeArtifact {
    /// Exact logical library name the artifact can satisfy; never an alias.
    pub library: String,
    /// Canonical ABI identifier the artifact was built for.
    pub abi: String,
    /// Linkage form of the artifact file.
    pub form: ArtifactForm,
    /// Where the environment obtained the artifact.
    pub provenance: ArtifactProvenance,
    /// Native-library version the artifact was produced from, when known.
    pub version: Option<String>,
    /// Stable artifact identity recorded in build receipts (ADR-073).
    pub identity: String,
}

/// One eligible native artifact for an exact import slot on one target,
/// after every ineligible artifact has been excluded and before any linkage
/// selection (plan item 049).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeCandidate {
    /// Exact import slot satisfied by this candidate.
    pub library: String,
    #[serde(rename = "type")]
    pub kind: ImportType,
    /// Canonical ABI identifier of the requested target.
    pub abi: String,
    /// Linkage form available for selection.
    pub form: ArtifactForm,
    /// Where the environment obtained the artifact.
    pub provenance: ArtifactProvenance,
    /// Native-library version reported by the environment, when known.
    pub version: Option<String>,
    /// Stable artifact identity recorded in build receipts (ADR-073).
    pub identity: String,
}

/// The eligible candidates of one exact import slot on one build target.
/// Candidates are ordered by artifact identity, so the set is deterministic
/// for a given environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EligibleCandidates {
    /// Exact library name of the resolved slot.
    pub library: String,
    /// Exact import policy of the resolved slot; never native_package.
    pub kind: ImportType,
    /// Canonical ABI identifier of the requested target.
    pub abi: String,
    /// Eligible candidates ordered by artifact identity.
    pub candidates: Vec<NativeCandidate>,
}

impl EligibleCandidates {
    /// Shared-library availability derived only from eligible candidates.
    pub fn shared_available(&self) -> bool {
        self.candidates.iter().any(|c| c.form == ArtifactForm::SharedLibrary)
    }

    /// Static-archive availability derived only from eligible candidates.
    pub fn static_available(&self) -> bool {
        self.candidates.iter().any(|c| c.form == ArtifactForm::StaticArchive)
    }

    /// Linkage selection over eligible availability only. Call this after
    /// exclusion: a subsequent verification or post-selection failure is
    /// never a fallback trigger (ADR-073, plan item 050).
    pub fn select_linkage(&self) -> Result<Linkage> {
        self.kind.select_linkage(self.shared_available(), self.static_available())
    }
}

/// Compute the eligible native artifact candidates for one exact import slot
/// on one build target. `available` is the artifact environment supplied by
/// the caller: this model performs no filesystem or catalog discovery.
///
/// Eligibility, evaluated before any linkage selection:
/// 1. the slot must be a native-library policy; native_package slots resolve
///    through package snapshots, not artifact candidates (ADR-073; the 047
///    resolver stops at the exact import row);
/// 2. target compatibility: the requested target must be an admitted ABI
///    identifier and the artifact must have been built for exactly that ABI;
/// 3. the artifact must carry the slot's exact library name, never an alias;
/// 4. the slot's optional version constrains provider resolution when
///    present (ADR-073): a pinned slot admits only artifacts of that exact
///    version, an unpinned slot admits every reported version;
/// 5. provider constraints follow the historical provider records
///    (`CImportProvider::validate`): system SDK providers are shared
///    libraries on macOS aarch64 with a system library name; staged
///    providers carry the same filename-safe library rule as static
///    archives, because production stages them as `lib{name}.a` or
///    `lib{name}.so`;
/// 6. one artifact identity describes exactly one artifact: duplicate
///    reports collapse only when every field agrees, and contradicting
///    reports fail closed.
///
/// Machine-level archive checks (ELF/Mach-O headers, symbol definitions)
/// remain mandatory post-selection validation in the production build path.
pub fn eligible_candidates(
    slot: &Import,
    target_abi: &str,
    available: &[NativeArtifact],
) -> Result<EligibleCandidates> {
    if slot.kind == ImportType::NativePackage {
        return Err(invalid(
            "native_package slots resolve through package snapshots, not native artifact candidates",
        ));
    }
    validate_imports(std::slice::from_ref(slot), false)?;
    if !SUPPORTED_ABI_TARGETS.contains(&target_abi) {
        return Err(invalid(format!("unsupported native artifact target {target_abi}")));
    }
    let mut candidates = BTreeMap::new();
    for artifact in available {
        if !is_eligible(artifact, slot, target_abi) {
            continue;
        }
        let candidate = NativeCandidate {
            library: slot.library.clone(),
            kind: slot.kind,
            abi: target_abi.to_owned(),
            form: artifact.form,
            provenance: artifact.provenance,
            version: artifact.version.clone(),
            identity: artifact.identity.clone(),
        };
        match candidates.get(&artifact.identity) {
            Some(previous) if *previous != candidate => {
                return Err(invalid(format!(
                    "conflicting native artifact identity {}",
                    artifact.identity
                )))
            }
            Some(_) => {}
            None => {
                candidates.insert(artifact.identity.clone(), candidate);
            }
        }
    }
    let candidates: Vec<_> = candidates.into_values().collect();
    if candidates.is_empty() {
        return Err(invalid(format!(
            "no eligible native artifact candidate for {}:{} on {}",
            slot.library,
            slot.kind.as_str(),
            target_abi
        )));
    }
    Ok(EligibleCandidates {
        library: slot.library.clone(),
        kind: slot.kind,
        abi: target_abi.to_owned(),
        candidates,
    })
}

/// Is the reported artifact eligible for the exact slot on the target?
/// Every failed predicate excludes the artifact; it is never an error.
fn is_eligible(artifact: &NativeArtifact, slot: &Import, target_abi: &str) -> bool {
    // Exact slot membership and target compatibility.
    artifact.library == slot.library
        && artifact.abi == target_abi
        // A reported identity and version must be real values.
        && !artifact.identity.is_empty()
        && artifact.version.as_deref().map_or(true, |version| !version.is_empty())
        // A pinned slot version constrains provider resolution exactly.
        && slot.version.as_ref().map_or(true, |pinned| {
            artifact.version.as_deref() == Some(pinned.as_str())
        })
        // Provider constraints of the historical provider records.
        && check_provider_constraints(artifact).is_ok()
}

/// Provider constraints of one artifact, following the historical provider
/// records. System provenance models `CImportLinkage::SystemLibrary`; staged
/// provenance models the staged archive and shared providers of the build
/// path.
fn check_provider_constraints(artifact: &NativeArtifact) -> Result<()> {
    match artifact.provenance {
        ArtifactProvenance::Staged => crate::c_abi::validate_staged_provider_library(&artifact.library),
        ArtifactProvenance::System => {
            if artifact.form != ArtifactForm::SharedLibrary {
                return Err(invalid("system providers are shared SDK libraries"));
            }
            crate::c_abi::validate_system_provider_library(&artifact.abi, &artifact.library)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: &str = LINUX_X86_64_C_ABI;
    const MACOS: &str = MACOS_AARCH64_C_ABI;

    fn artifact(
        library: &str, abi: &str, form: ArtifactForm, provenance: ArtifactProvenance,
        version: Option<&str>, identity: &str,
    ) -> NativeArtifact {
        NativeArtifact {
            library: library.into(),
            abi: abi.into(),
            form,
            provenance,
            version: version.map(Into::into),
            identity: identity.into(),
        }
    }

    fn slot(library: &str, kind: ImportType, version: Option<&str>) -> Import {
        Import { library: library.into(), kind, version: version.map(Into::into) }
    }

    #[test]
    fn excludes_ineligible_artifacts_before_linkage_selection() {
        use ImportType::*;
        let available = vec![
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "libc-linux-static"),
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("2.0"), "libc-linux-static-2"),
            artifact("libc", MACOS, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "libc-macos-static"),
            artifact("libc", "linux-aarch64-sysv", ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "libc-aarch64-static"),
            artifact("other", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "other-linux-static"),
            artifact("libc", LINUX, ArtifactForm::SharedLibrary, ArtifactProvenance::Staged, Some("1.0"), "libc-linux-shared"),
        ];
        // An unpinned slot admits every reported version; only target and
        // library compatibility exclude here.
        let candidates = eligible_candidates(&slot("libc", StaticLibraryOnly, None), LINUX, &available).unwrap();
        let identities: Vec<_> = candidates.candidates.iter().map(|c| c.identity.as_str()).collect();
        assert_eq!(identities, ["libc-linux-shared", "libc-linux-static", "libc-linux-static-2"]);
        assert!(candidates.static_available());
        assert_eq!(candidates.select_linkage().unwrap(), Linkage::Static);
    }

    #[test]
    fn pinned_version_constrains_candidates_exactly() {
        use ImportType::*;
        let available = vec![
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "one"),
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("2.3.4"), "two"),
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, None, "three"),
        ];
        let candidates = eligible_candidates(&slot("libc", StaticLibraryOnly, Some("2.3.4")), LINUX, &available).unwrap();
        assert_eq!(candidates.candidates.len(), 1);
        assert_eq!(candidates.candidates[0].identity, "two");
        assert_eq!(candidates.candidates[0].version.as_deref(), Some("2.3.4"));
    }

    #[test]
    fn provider_constraints_exclude_ineligible_artifacts() {
        use ImportType::*;
        let available = vec![
            artifact("System", MACOS, ArtifactForm::SharedLibrary, ArtifactProvenance::System, None, "sdk-dylib"),
            artifact("System", MACOS, ArtifactForm::StaticArchive, ArtifactProvenance::System, None, "sdk-static"),
            artifact("System", MACOS, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, None, "staged-static"),
            artifact("System", MACOS, ArtifactForm::SharedLibrary, ArtifactProvenance::Staged, None, "staged-shared"),
        ];
        let candidates = eligible_candidates(&slot("System", SharedLibraryOnly, None), MACOS, &available).unwrap();
        let identities: Vec<_> = candidates.candidates.iter().map(|c| c.identity.as_str()).collect();
        assert_eq!(identities, ["sdk-dylib", "staged-shared", "staged-static"]);
        assert!(candidates.shared_available());
        assert_eq!(candidates.select_linkage().unwrap(), Linkage::Shared);

        // A staged static provider beside a shared-only policy still selects
        // shared; the first policy may fall back only when no eligible
        // preferred-form candidate exists.
        let candidates = eligible_candidates(&slot("System", SharedLibraryFirst, None), MACOS, &available).unwrap();
        assert_eq!(candidates.select_linkage().unwrap(), Linkage::Shared);
        let candidates = eligible_candidates(&slot("System", StaticLibraryFirst, None), MACOS, &available).unwrap();
        assert_eq!(candidates.select_linkage().unwrap(), Linkage::Static);

        // System providers exist only on macOS aarch64: a staged Linux
        // report of the same provenance is excluded, leaving no candidate.
        let linux_system = vec![
            artifact("System", LINUX, ArtifactForm::SharedLibrary, ArtifactProvenance::System, None, "linux-system"),
        ];
        let error = eligible_candidates(&slot("System", SharedLibraryOnly, None), LINUX, &linux_system)
            .unwrap_err().to_string();
        assert!(error.contains("no eligible native artifact candidate for System:shared_library_only on linux-x86_64-sysv"), "{error}");

        // A staged provider library name must stay filename-safe.
        let unsafe_name = vec![
            artifact("lib c", LINUX, ArtifactForm::SharedLibrary, ArtifactProvenance::Staged, None, "unsafe-name"),
        ];
        assert!(eligible_candidates(&slot("lib c", SharedLibraryOnly, None), LINUX, &unsafe_name).is_err());

        // A system provider library name admits only system-library
        // characters; a slot of the same name stays unsatisfied.
        let underscored = vec![
            artifact("bad_name+", MACOS, ArtifactForm::SharedLibrary, ArtifactProvenance::System, None, "bad-system-name"),
        ];
        assert!(eligible_candidates(&slot("bad_name+", SharedLibraryOnly, None), MACOS, &underscored).is_err());
    }

    #[test]
    fn identity_conflicts_fail_closed_and_duplicates_collapse() {
        use ImportType::*;
        let identical = vec![
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "same"),
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "same"),
        ];
        let candidates = eligible_candidates(&slot("libc", StaticLibraryOnly, Some("1.0")), LINUX, &identical).unwrap();
        assert_eq!(candidates.candidates.len(), 1);

        let conflicting = vec![
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "same"),
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("2.0"), "same"),
        ];
        let error = eligible_candidates(&slot("libc", StaticLibraryOnly, None), LINUX, &conflicting)
            .unwrap_err().to_string();
        assert!(error.contains("conflicting native artifact identity same"), "{error}");
    }

    #[test]
    fn package_slots_and_unsupported_targets_fail_closed() {
        use ImportType::*;
        let error = eligible_candidates(&slot("builtin", NativePackage, Some(&"ab".repeat(32))), LINUX, &[])
            .unwrap_err().to_string();
        assert!(error.contains("native_package slots resolve through package snapshots"), "{error}");

        let error = eligible_candidates(&slot("libc", StaticLibraryOnly, None), "windows-x86_64-msvc", &[])
            .unwrap_err().to_string();
        assert!(error.contains("unsupported native artifact target windows-x86_64-msvc"), "{error}");
    }

    #[test]
    fn empty_eligible_set_and_malformed_input_fail_closed() {
        use ImportType::*;
        let pinned = vec![
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "one"),
        ];
        let error = eligible_candidates(&slot("libc", StaticLibraryOnly, Some("9.9")), LINUX, &pinned)
            .unwrap_err().to_string();
        assert!(
            error.contains("no eligible native artifact candidate for libc:static_library_only on linux-x86_64-sysv"),
            "{error}"
        );
        assert!(eligible_candidates(&slot("libc", StaticLibraryOnly, None), LINUX, &[]).is_err());

        // An empty identity or an empty reported version never qualifies.
        let malformed = vec![
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, None, ""),
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some(""), "empty-version"),
        ];
        assert!(eligible_candidates(&slot("libc", StaticLibraryOnly, None), LINUX, &malformed).is_err());
    }

    #[test]
    fn artifact_records_round_trip_canonically() {
        let record = artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "id");
        let json = serde_json::to_value(&record).unwrap();
        assert_eq!(json["form"], "static_archive");
        assert_eq!(json["provenance"], "staged");
        assert_eq!(serde_json::from_value::<NativeArtifact>(json).unwrap(), record);

        let unknown = serde_json::json!({
            "library": "libc", "abi": LINUX, "form": "static_archive",
            "provenance": "staged", "version": "1.0", "identity": "id",
            "importHash": "unexpected",
        });
        assert!(serde_json::from_value::<NativeArtifact>(unknown).is_err());
    }
}
