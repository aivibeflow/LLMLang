//! Candidate model and production linkage resolution for native library
//! artifacts (ADR-073 plan items 048–050).
//!
//! The model is pure: the caller supplies the artifact environment (which
//! artifacts exist, in which form, from which provenance), and the model
//! derives the candidates eligible for one exact import slot on one build
//! target, resolves their linkage form (049) and selects one concrete
//! artifact deterministically (050). Filesystem discovery, catalog lookup
//! and machine-level archive checks stay outside the model: production
//! discovery lives in the server build path (`resolve_archive`, SDK probes),
//! its resolver wiring is plan item 053, and the caller supplies the
//! machine-level post-selection validation of `EligibleCandidates::
//! resolve_artifact`. Every ineligible artifact is excluded before linkage
//! selection; an empty eligible set, an unadmitted target or conflicting
//! artifact identities fail closed.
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

    /// The production-chain linkage selection (plan item 049): the same
    /// matrix over eligible availability, with a diagnostic naming the exact
    /// slot and target instead of the bare policy error.
    fn select_linkage_for_slot(&self) -> Result<Linkage> {
        self.select_linkage().map_err(|_| {
            invalid(format!(
                "no eligible native linkage for {}:{} on {}",
                self.library,
                self.kind.as_str(),
                self.abi
            ))
        })
    }
}

/// Check a logical slot before turning it into provider filenames or
/// compiler arguments. The wire allows logical names that no native
/// provider can supply. Discovery must enforce the filename constraints
/// before it accesses the filesystem, then check each candidate's provenance.
pub fn validate_discovery_name(abi: &str, library: &str) -> Result<()> {
    crate::c_abi::validate_staged_provider_library(library)
        .or_else(|_| crate::c_abi::validate_system_provider_library(abi, library))
}

/// Compute the eligible native artifact candidates for one exact import slot
/// on one build target. `available` is the artifact environment supplied by
/// the caller: this model performs no filesystem or catalog discovery.
///
/// Eligibility, evaluated before any linkage selection:
/// 1. the slot must be a native-library policy; native_package slots resolve
///    through the package catalog (ADR-073);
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
/// Machine-level archive checks (ELF/Mach-O headers, symbol definitions,
/// file readability) remain the caller-supplied mandatory post-selection
/// validation of `EligibleCandidates::resolve_artifact` (plan item 050); the
/// production build path owns these checks.
pub fn eligible_candidates(
    slot: &Import,
    target_abi: &str,
    available: &[NativeArtifact],
) -> Result<EligibleCandidates> {
    if slot.kind == ImportType::NativePackage {
        return Err(invalid(
            "native_package slots resolve through the package catalog",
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

/// The resolution of one exact unified import slot on one build target
/// (plan item 049). The production linkage resolution covers all five
/// IMPORTS types: a native_package slot resolves through its provider
/// package, every native-library policy resolves through the eligible
/// candidates and the linkage matrix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedImport {
    /// The provider package of a native_package slot, resolved to its exact
    /// selected version (ADR-073). The package resolver checks everything
    /// beyond the pin; artifact candidates and linkage never apply to a
    /// package slot.
    Package {
        library: String,
        version: String,
    },
    /// The native-library slot resolved to the linkage form selected over the
    /// eligible candidates alone. The concrete artifact choice among the
    /// candidates of that form is plan item 050.
    Native {
        candidates: EligibleCandidates,
        linkage: Linkage,
    },
}

/// Resolve one exact unified import slot through the production resolution
/// chain (plan item 049): candidate eligibility first (048), then the
/// linkage selection over that availability alone.
///
/// A native_package slot resolves through its provider package: the build
/// requires the slot's exact selected version (ADR-073 — a published package
/// carries the complete import rows, so an unresolved workspace must
/// select its package pins before building), and no artifact candidate ever
/// applies. Every native-library policy derives its eligible candidates and
/// then applies the linkage matrix: `*_only` policies require their form and
/// fail closed without it, `*_first` policies prefer their form and fall back
/// to the other form only when no eligible preferred-form candidate exists.
/// Availability already incorporates target, ABI, provider and version
/// eligibility, so an artifact excluded before selection is simply absent
/// from availability, while a selected candidate that later fails validation
/// is never a fallback trigger (ADR-073; plan item 050).
pub fn resolve_import_slot(
    slot: &Import,
    target_abi: &str,
    available: &[NativeArtifact],
) -> Result<ResolvedImport> {
    match slot.kind {
        ImportType::NativePackage => {
            let version = slot.version.as_deref()
                .ok_or_else(|| invalid(format!("package import {} has no selected version", slot.library)))?;
            crate::check_hash(version)?;
            Ok(ResolvedImport::Package {
                library: slot.library.clone(),
                version: version.to_owned(),
            })
        }
        _ => {
            let candidates = eligible_candidates(slot, target_abi, available)?;
            let linkage = candidates.select_linkage_for_slot()?;
            Ok(ResolvedImport::Native { candidates, linkage })
        }
    }
}

/// Resolve every declared unified import slot of one package on one build
/// target (plan item 049). The result is keyed by the version-independent
/// composite import key (`Import::key`), so it is deterministic for a given
/// import table and artifact environment. The build-time chain resolves every
/// declared slot against the published import rows (ADR-073).
pub fn resolve_imports(
    imports: &[Import],
    target_abi: &str,
    available: &[NativeArtifact],
) -> Result<BTreeMap<String, ResolvedImport>> {
    validate_imports(imports, false)?;
    imports.iter()
        .map(|slot| Ok((slot.key(), resolve_import_slot(slot, target_abi, available)?)))
        .collect()
}

/// One concretely resolved native artifact (plan item 050): the linkage form
/// actually selected for the build and the deterministic artifact choice.
/// This is the record a build receipt carries (ADR-073): actual linkage plus
/// the selected artifact's identity, provenance and version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedArtifact {
    /// Linkage form actually selected for the build.
    pub linkage: Linkage,
    /// The selected artifact candidate.
    pub artifact: NativeCandidate,
}

impl EligibleCandidates {
    /// Deterministic choice of one concrete artifact among the eligible
    /// candidates of the selected linkage form (plan item 050).
    ///
    /// Selection rule, fixed and reproducible from the environment report
    /// alone — the same candidate set always selects the same artifact:
    /// 1. Artifact version: the greatest byte-wise (lexicographic) order of
    ///    the exact reported version strings, and an artifact with no
    ///    reported version loses to any reported version. The comparison is
    ///    purely lexical with no semantic version interpretation; a pinned
    ///    slot admits one exact version anyway, so this only breaks ties
    ///    among unpinned reports.
    /// 2. Provenance: staged providers win over system SDK providers — the
    ///    build environment staged the artifact deliberately, while a system
    ///    SDK provider is the residual SDK fallback.
    /// 3. Artifact identity: the greatest byte-wise identity breaks any
    ///    remaining tie. Identity is unique within the candidate set, so the
    ///    order is total and independent of the environment's report order.
    pub fn select_artifact(&self, linkage: Linkage) -> Result<&NativeCandidate> {
        let form = linkage_form(linkage);
        self.candidates.iter()
            .filter(|candidate| candidate.form == form)
            .max_by(|left, right| candidate_rank(left).cmp(&candidate_rank(right)))
            .ok_or_else(|| {
                invalid(format!(
                    "no eligible {} candidate for {}:{} on {}",
                    if linkage == Linkage::Shared { "shared" } else { "static" },
                    self.library,
                    self.kind.as_str(),
                    self.abi
                ))
            })
    }

    /// Resolve the concrete artifact through the full chain (plan items 049
    /// and 050): linkage selection over eligible availability, the
    /// deterministic artifact choice, then mandatory post-selection
    /// validation. The model first re-derives the selected candidate's
    /// structural consistency with the resolved slot and the selected
    /// linkage (`validate_selected`), then applies the caller's machine-level
    /// validation (ELF/Mach-O headers, symbol definitions, readability — the
    /// production build path owns these checks, and the same hook carries
    /// contract verification once wired). Any failure after linkage selection
    /// fails the whole resolution: the model never retries another candidate
    /// of the same form and never falls back to the other linkage form
    /// (ADR-073), because availability was fixed before selection.
    pub fn resolve_artifact(
        &self,
        validate: impl FnOnce(&NativeCandidate) -> Result<()>,
    ) -> Result<ResolvedArtifact> {
        let linkage = self.select_linkage_for_slot()?;
        let artifact = self.select_artifact(linkage)?;
        validate_selected(self, linkage, artifact)?;
        validate(artifact)?;
        Ok(ResolvedArtifact { linkage, artifact: artifact.clone() })
    }
}

/// The artifact form of one selected linkage form.
fn linkage_form(linkage: Linkage) -> ArtifactForm {
    match linkage {
        Linkage::Shared => ArtifactForm::SharedLibrary,
        Linkage::Static => ArtifactForm::StaticArchive,
    }
}

/// The deterministic selection rank of one candidate (plan item 050): the
/// reported version (greatest first, no reported version lowest), the
/// provenance (staged above system) and the artifact identity (greatest
/// first). Identity is unique within a candidate set, so the rank is a total
/// order and the choice never depends on the environment's report order.
fn candidate_rank(candidate: &NativeCandidate) -> (Option<&str>, u8, &str) {
    (
        candidate.version.as_deref(),
        match candidate.provenance {
            ArtifactProvenance::System => 0,
            ArtifactProvenance::Staged => 1,
        },
        candidate.identity.as_str(),
    )
}

/// Mandatory post-selection structural validation of the model (plan item
/// 050): the selected candidate must still identify the exact resolved slot,
/// the requested target and the selected linkage form. The candidate set is
/// constructed by `eligible_candidates`, so this re-derivation fails only on
/// an internally inconsistent candidate report; it is the gate the caller's
/// machine-level validation joins, and its failure is terminal — no other
/// candidate is tried.
fn validate_selected(
    candidates: &EligibleCandidates,
    linkage: Linkage,
    artifact: &NativeCandidate,
) -> Result<()> {
    let form = linkage_form(linkage);
    if artifact.library != candidates.library
        || artifact.kind != candidates.kind
        || artifact.abi != candidates.abi
        || artifact.form != form
        || artifact.identity.is_empty()
    {
        return Err(invalid(format!(
            "selected native artifact {} is inconsistent with the resolved slot {}:{} on {}",
            artifact.identity,
            candidates.library,
            candidates.kind.as_str(),
            candidates.abi
        )));
    }
    Ok(())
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
        assert!(error.contains("native_package slots resolve through the package catalog"), "{error}");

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

    #[test]
    fn linkage_matrix_resolves_through_the_production_chain() {
        use ImportType::*;
        let shared = artifact("libc", LINUX, ArtifactForm::SharedLibrary, ArtifactProvenance::Staged, Some("1.0"), "libc-shared");
        let static_archive = artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "libc-static");
        let shared_env = vec![shared.clone()];
        let static_env = vec![static_archive.clone()];
        let both_env = vec![shared, static_archive];
        let neither_env: Vec<NativeArtifact> = vec![];
        let environments = [
            ("shared only", &shared_env),
            ("static only", &static_env),
            ("both", &both_env),
            ("neither", &neither_env),
        ];
        // Every cell of the linkage matrix resolves through the production
        // chain: eligible candidates first, then the policy over that
        // availability alone.
        for (kind, expected) in [
            (SharedLibraryOnly, [Some(Linkage::Shared), None, Some(Linkage::Shared), None]),
            (SharedLibraryFirst, [Some(Linkage::Shared), Some(Linkage::Static), Some(Linkage::Shared), None]),
            (StaticLibraryOnly, [None, Some(Linkage::Static), Some(Linkage::Static), None]),
            (StaticLibraryFirst, [Some(Linkage::Shared), Some(Linkage::Static), Some(Linkage::Static), None]),
        ] {
            for ((name, available), expected) in environments.into_iter().zip(expected) {
                let resolved = resolve_import_slot(&slot("libc", kind, None), LINUX, available);
                match expected {
                    Some(linkage) => match resolved.unwrap() {
                        ResolvedImport::Native { candidates, linkage: selected } => {
                            assert_eq!(selected, linkage, "{kind:?} over {name}");
                            assert_eq!(candidates.kind, kind);
                            assert_eq!(candidates.abi, LINUX);
                            let chosen = candidates.resolve_artifact(|_| Ok(())).unwrap();
                            assert_eq!(chosen.linkage, linkage);
                            assert_eq!(chosen.artifact.identity, match linkage {
                                Linkage::Shared => "libc-shared",
                                Linkage::Static => "libc-static",
                            });
                            assert_eq!(chosen.artifact.version.as_deref(), Some("1.0"));
                        }
                        other => panic!("unexpected package resolution for {kind:?}: {other:?}"),
                    },
                    None => {
                        let error = resolved.unwrap_err().to_string();
                        assert!(error.contains("libc"), "{error}");
                    }
                }
            }
        }

        // The package slot resolves through its provider package pin and
        // ignores the artifact environment entirely; an unselected pin fails
        // closed before any artifact work.
        let pin = "ab".repeat(32);
        for (_name, available) in environments {
            let resolved = resolve_import_slot(&slot("builtin", NativePackage, Some(&pin)), LINUX, available).unwrap();
            assert_eq!(resolved, ResolvedImport::Package { library: "builtin".into(), version: pin.clone() });
            assert!(resolve_import_slot(&slot("builtin", NativePackage, None), LINUX, available).is_err());
        }
    }

    #[test]
    fn first_policies_fall_back_only_on_zero_eligible_preferred_candidates() {
        use ImportType::*;
        // A shared artifact exists but fails the slot's pinned version, so
        // the eligible set holds the static candidate alone: the first
        // policy falls back to static because no eligible preferred-form
        // candidate exists.
        let pinned = vec![
            artifact("libc", LINUX, ArtifactForm::SharedLibrary, ArtifactProvenance::Staged, Some("9.9"), "libc-shared-wrong-version"),
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "libc-static"),
        ];
        let resolved = resolve_import_slot(&slot("libc", SharedLibraryFirst, Some("1.0")), LINUX, &pinned).unwrap();
        match resolved {
            ResolvedImport::Native { candidates, linkage } => {
                assert_eq!(linkage, Linkage::Static);
                assert_eq!(candidates.candidates.len(), 1);
                assert_eq!(candidates.candidates[0].identity, "libc-static");
            }
            other => panic!("unexpected resolution: {other:?}"),
        }

        // The same environment with the shared artifact of the pinned
        // version prefers shared and never falls back.
        let mut eligible_shared = pinned;
        eligible_shared[0].version = Some("1.0".into());
        let resolved = resolve_import_slot(&slot("libc", SharedLibraryFirst, Some("1.0")), LINUX, &eligible_shared).unwrap();
        match resolved {
            ResolvedImport::Native { linkage, .. } => assert_eq!(linkage, Linkage::Shared),
            other => panic!("unexpected resolution: {other:?}"),
        }

        // The only-policy refuses the same static-only environment without
        // any fallback.
        let static_env = vec![
            artifact("libc", LINUX, ArtifactForm::StaticArchive, ArtifactProvenance::Staged, Some("1.0"), "libc-static"),
        ];
        let error = resolve_import_slot(&slot("libc", SharedLibraryOnly, None), LINUX, &static_env)
            .unwrap_err().to_string();
        assert!(
            error.contains("no eligible native linkage for libc:shared_library_only on linux-x86_64-sysv"),
            "{error}"
        );
    }

    #[test]
    fn resolve_imports_covers_every_declared_slot() {
        let pin = "ab".repeat(32);
        let imports = vec![
            slot("builtin", ImportType::NativePackage, Some(&pin)),
            slot("System", ImportType::SharedLibraryOnly, None),
        ];
        let available = vec![
            artifact("System", MACOS, ArtifactForm::SharedLibrary, ArtifactProvenance::System, None, "sdk-dylib"),
        ];
        let resolved = resolve_imports(&imports, MACOS, &available).unwrap();
        assert_eq!(resolved.len(), 2);
        assert_eq!(
            resolved["builtin:native_package"],
            ResolvedImport::Package { library: "builtin".into(), version: pin }
        );
        match &resolved["System:shared_library_only"] {
            ResolvedImport::Native { linkage, .. } => assert_eq!(*linkage, Linkage::Shared),
            other => panic!("unexpected resolution: {other:?}"),
        }

        // An unselected package pin fails closed naming the exact slot.
        let unselected = vec![slot("builtin", ImportType::NativePackage, None)];
        let error = resolve_imports(&unselected, MACOS, &available).unwrap_err().to_string();
        assert!(error.contains("package import builtin has no selected version"), "{error}");
    }

    #[test]
    fn artifact_selection_is_reproducible_and_ordered() {
        use ArtifactProvenance::*;
        // System providers exist only on macOS aarch64, so the ordering
        // environments run on that target.
        let shared = |provenance: ArtifactProvenance, version: Option<&str>, identity: &str| {
            artifact("libc", MACOS, ArtifactForm::SharedLibrary, provenance, version, identity)
        };
        let available = vec![
            shared(Staged, Some("1.0"), "libc-shared-a"),
            shared(System, Some("2.0"), "libc-shared-z"),
            shared(Staged, None, "libc-shared-m"),
            artifact("libc", MACOS, ArtifactForm::StaticArchive, Staged, Some("1.0"), "libc-static"),
        ];
        let eligible = eligible_candidates(&slot("libc", ImportType::SharedLibraryFirst, None), MACOS, &available).unwrap();

        // The fixed rule: greatest reported version, then staged over
        // system, then greatest identity. The same set selects the same
        // artifact in repeated calls.
        let chosen = eligible.select_artifact(Linkage::Shared).unwrap();
        assert_eq!(chosen.identity, "libc-shared-z");
        for _ in 0..2 {
            assert_eq!(eligible.select_artifact(Linkage::Shared).unwrap(), chosen);
        }

        // The choice is independent of the environment report order.
        let mut reordered = available.clone();
        reordered.reverse();
        let eligible = eligible_candidates(&slot("libc", ImportType::SharedLibraryFirst, None), MACOS, &reordered).unwrap();
        assert_eq!(eligible.select_artifact(Linkage::Shared).unwrap(), chosen);

        // Equal versions prefer staged over system.
        let equal = vec![
            shared(Staged, Some("2.0"), "libc-shared-a"),
            shared(System, Some("2.0"), "libc-shared-z"),
        ];
        let eligible = eligible_candidates(&slot("libc", ImportType::SharedLibraryFirst, None), MACOS, &equal).unwrap();
        assert_eq!(eligible.select_artifact(Linkage::Shared).unwrap().identity, "libc-shared-a");

        // Equal version and provenance prefer the greater artifact identity.
        let tie = vec![
            shared(Staged, Some("2.0"), "libc-shared-a"),
            shared(Staged, Some("2.0"), "libc-shared-z"),
        ];
        let eligible = eligible_candidates(&slot("libc", ImportType::SharedLibraryFirst, None), MACOS, &tie).unwrap();
        assert_eq!(eligible.select_artifact(Linkage::Shared).unwrap().identity, "libc-shared-z");

        // The static form selects its own candidates.
        assert_eq!(
            eligible_candidates(&slot("libc", ImportType::StaticLibraryOnly, None), MACOS, &available)
                .unwrap()
                .select_artifact(Linkage::Static)
                .unwrap()
                .identity,
            "libc-static"
        );

        // A form with no eligible candidate fails closed naming slot, form
        // and target.
        let error = eligible_candidates(&slot("libc", ImportType::StaticLibraryOnly, None), MACOS, &tie)
            .unwrap()
            .select_artifact(Linkage::Static)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("no eligible static candidate for libc:static_library_only on macos-aarch64-c"),
            "{error}"
        );
    }

    #[test]
    fn validation_failure_blocks_without_fallback() {
        use ArtifactProvenance::*;
        let available = vec![
            artifact("libc", MACOS, ArtifactForm::SharedLibrary, Staged, Some("2.0"), "libc-shared"),
            artifact("libc", MACOS, ArtifactForm::SharedLibrary, Staged, Some("1.0"), "libc-shared-old"),
            artifact("libc", MACOS, ArtifactForm::StaticArchive, Staged, Some("1.0"), "libc-static"),
        ];
        let eligible = eligible_candidates(&slot("libc", ImportType::SharedLibraryFirst, None), MACOS, &available).unwrap();

        // The selected shared artifact fails the mandatory post-selection
        // validation: the resolution fails and never retries the second
        // shared candidate nor falls back to the static form.
        let error = eligible
            .resolve_artifact(|artifact| {
                if artifact.identity == "libc-shared" {
                    Err(invalid("machine validation rejected the selected artifact"))
                } else {
                    Ok(())
                }
            })
            .unwrap_err()
            .to_string();
        assert!(error.contains("machine validation rejected the selected artifact"), "{error}");

        // Exercise the opposite preference with both forms available.
        let preferred = eligible_candidates(&slot("libc", ImportType::StaticLibraryFirst, None), MACOS, &available).unwrap();
        let error = preferred.resolve_artifact(|artifact| {
            assert_eq!(artifact.identity, "libc-static");
            Err(invalid("missing callback symbol"))
        }).unwrap_err();
        assert!(error.to_string().contains("missing callback symbol"));

        // A static-only policy fails the same way with no other form to
        // fall back to.
        let only = eligible_candidates(&slot("libc", ImportType::StaticLibraryOnly, None), MACOS, &available).unwrap();
        let error = only
            .resolve_artifact(|artifact| {
                assert_eq!(artifact.identity, "libc-static");
                Err(invalid("static artifact unreadable"))
            })
            .unwrap_err()
            .to_string();
        assert!(error.contains("static artifact unreadable"), "{error}");

        // A passing validation resolves the selected artifact with its
        // actual linkage.
        let resolved = eligible.resolve_artifact(|artifact| {
            assert_eq!(artifact.identity, "libc-shared");
            Ok(())
        }).unwrap();
        assert_eq!(resolved.linkage, Linkage::Shared);
        assert_eq!(resolved.artifact.identity, "libc-shared");
        assert_eq!(resolved.artifact.provenance, Staged);
    }
}
