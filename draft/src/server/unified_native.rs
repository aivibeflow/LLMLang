//! Unified-profile native import resolution for the production build path
//! (ADR-073 plan items 053 and 054).
//!
//! The build lowering of one unified-profile foreign declaration resolves
//! the declaration's exact `(library, type)` import slot through the
//! production chain of the candidate model — artifact discovery,
//! eligibility exclusion, linkage selection and the deterministic artifact
//! choice — and emits the resolved call through the historical C-import
//! machinery unchanged. Filesystem discovery and the machine-level checks
//! of the selected file live here, in the production build path; the pure
//! admission model stays in `llmlang_spg::native_candidates` (048–050) and
//! the Function ABI Contract admission stays in `llmlang_spg::abi_contract`
//! (051–052). The resolution is target-scoped by construction: only the
//! foreign declarations the lowering reaches for the selected target are
//! resolved, so a build never requires the artifacts or the SDK of another
//! target, and every resolution is recorded for the build receipt (054).

use super::{native, validation, Package, Result, ServerError};
use llmlang_spg::abi_contract::{function_abi_contract, FunctionAbiContract};
use llmlang_spg::native_candidates::{ArtifactForm, ArtifactProvenance, NativeCandidate};
use llmlang_spg::unified_imports::{self, ForeignDeclaration, ImportType};
use llmlang_spg::{CImport, CImportLinkage, LINUX_X86_64_C_ABI, MACOS_AARCH64_C_ABI};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// One resolved unified native import, recorded in the build receipt (plan
/// item 054): the exact resolved slot, the actual linkage, the selected
/// artifact and the Function ABI Contract the emitted call was admitted
/// against. The record is derived report data: it never enters the artifact,
/// the wire identity or the VersionHash projection.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(super) struct ResolvedNativeImport {
    /// The exact foreign symbol the build linked.
    pub symbol: String,
    /// The resolved import slot's library; never an alias.
    pub library: String,
    /// The resolved import slot's linkage policy.
    #[serde(rename = "type")]
    pub kind: ImportType,
    /// Canonical ABI identifier of the computing target.
    pub abi: &'static str,
    /// The actual linkage selected over the eligible artifacts.
    pub linkage: &'static str,
    /// Stable identity of the selected artifact: the SHA-256 content hash
    /// of the discovered file.
    pub identity: String,
    /// Where the build environment obtained the selected artifact.
    pub provenance: ArtifactProvenance,
    /// The artifact version when the environment reported one. Production
    /// discovery reports no versions in this increment, so a pinned
    /// native-library slot fails closed on the empty eligible set.
    pub version: Option<String>,
    /// The Function ABI Contract of the emitted call (plan item 051): the
    /// target profile's argument and result passing rules the lowering was
    /// admitted against.
    pub contract: FunctionAbiContract,
}

/// The canonical ABI identifier of one native build target.
pub(super) fn target_abi(target: native::Target<'_>) -> &'static str {
    if target == native::MACOS_AARCH64 {
        MACOS_AARCH64_C_ABI
    } else {
        LINUX_X86_64_C_ABI
    }
}

/// The build failure of one foreign declaration's native resolution: the
/// environment cannot satisfy the declared slot, so the build stops with the
/// production resolver's own diagnostic (the historical build failures of a
/// missing C import archive use the same code).
fn resolution_failure(
    declaration: &ForeignDeclaration, abi: &'static str, error: llmlang_spg::Error,
) -> ServerError {
    ServerError::new(
        "BuildFailed",
        format!(
            "unified foreign declaration {}:{} symbol {} on {}: {error}",
            declaration.library, declaration.kind.as_str(), declaration.symbol, abi,
        ),
    )
}

/// Resolve one unified-profile foreign declaration for the build target
/// (plan item 053): the exact `(library, type)` slot resolution in the
/// package's own IMPORTS table (047), the production artifact discovery,
/// eligibility exclusion and linkage selection (048–049), the deterministic
/// artifact choice with the mandatory machine-level validation of the
/// selected file (050), and the Function ABI Contract admission of the
/// emitted call (051). Returns the historical C import the lowering emits —
/// its linkage is the resolved one, so the historical staging machinery
/// links exactly the selected artifact — together with the receipt record
/// of the resolution.
pub(super) fn resolve_foreign_declaration(
    package: &Package, row: &Value, target: native::Target<'_>, state_root: Option<&Path>,
) -> Result<(CImport, ResolvedNativeImport)> {
    let declaration = ForeignDeclaration::from_body(&row["canonical_body"]).map_err(validation)?;
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let slot = declaration.resolve(&imports).map_err(validation)?;
    let abi = target_abi(target);
    let (available, paths) = discover_artifacts(state_root, target, &slot.library);
    let candidates = llmlang_spg::native_candidates::eligible_candidates(slot, abi, &available)
        .map_err(|error| resolution_failure(&declaration, abi, error))?;
    let resolved = candidates
        .resolve_artifact(|candidate| validate_artifact(&paths, candidate))
        .map_err(|error| resolution_failure(&declaration, abi, error))?;
    // The linkage the lowering emits. Staged shared artifacts have no
    // production linking in this profile and fail closed instead of falling
    // back: availability was fixed before selection (ADR-073), so a post-
    // selection linking gap is never a fallback trigger.
    let linkage = match (resolved.artifact.form, resolved.artifact.provenance) {
        (ArtifactForm::StaticArchive, _) => CImportLinkage::StaticArchive,
        (ArtifactForm::SharedLibrary, ArtifactProvenance::System) => CImportLinkage::SystemLibrary,
        (ArtifactForm::SharedLibrary, ArtifactProvenance::Staged) => {
            return Err(ServerError::new(
                "BuildFailed",
                format!(
                    "staged shared native artifact {} of {}:{} on {} has no production linking in this profile",
                    resolved.artifact.identity, slot.library, slot.kind.as_str(), abi,
                ),
            ));
        }
    };
    // The Function ABI Contract admission of the emitted call (plan item
    // 051): the contract is computed from the requested target profile, the
    // declared calling convention and the exact signature; the host ABI
    // never participates, and an unsupported combination fails closed. The
    // emitted wrapper passes the same registry types the contract
    // classified, so the historical C-import mechanism and the contract
    // agree by construction.
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters: Vec<serde_json::Value> = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing foreign signature parameters"))?
        .iter()
        .map(|parameter| parameter["type"].clone())
        .collect();
    let contract = function_abi_contract(
        abi,
        &declaration.calling_convention,
        &package.manifest.language_version,
        &parameters,
        &signature.typed["result"],
        &BTreeMap::new(),
        &llmlang_spg::CImportCallAbi::default(),
    )
    .map_err(validation)?;
    let import = CImport {
        abi: abi.to_owned(),
        symbol: declaration.symbol.clone(),
        linkage,
        library: slot.library.clone(),
        effect: None,
        call_abi: None,
        signature: None,
    };
    let receipt = ResolvedNativeImport {
        symbol: declaration.symbol,
        library: slot.library.clone(),
        kind: slot.kind,
        abi,
        linkage: match linkage {
            CImportLinkage::StaticArchive => "static",
            CImportLinkage::SystemLibrary => "shared",
        },
        identity: resolved.artifact.identity.clone(),
        provenance: resolved.artifact.provenance,
        version: resolved.artifact.version.clone(),
        contract,
    };
    Ok((import, receipt))
}

/// The artifact environment of one library on one build target (plan item
/// 053): the artifacts production discovery reports, keyed by artifact
/// identity to their file paths. Staged static archives and shared
/// providers come from the state-root native-library directories
/// (`native-libraries/{os}-{arch}`), the absolute `LIBRARY_PATH` entries and
/// the compiler default paths of the native Linux target; system SDK
/// providers come from the macOS SDK (`xcrun`). An unavailable tool or SDK
/// reports no artifacts instead of failing, so the resolution fails closed
/// on the empty eligible set with the resolver's own diagnostic — a target
/// whose backend is absent reports a missing own required dependency.
fn discover_artifacts(
    state_root: Option<&Path>,
    target: native::Target<'_>,
    library: &str,
) -> (Vec<llmlang_spg::native_candidates::NativeArtifact>, BTreeMap<String, PathBuf>) {
    let (arch, os) = target;
    let abi = target_abi(target);
    let staged_forms = [
        (format!("lib{library}.a"), ArtifactForm::StaticArchive),
        (
            if os == "linux" { format!("lib{library}.so") } else { format!("lib{library}.dylib") },
            ArtifactForm::SharedLibrary,
        ),
    ];
    // Candidate file locations of one staged form, in the historical lookup
    // order: the state root, the configured library paths, the compiler
    // default paths of the native Linux target.
    let staged_locations = |filename: &str| -> Vec<PathBuf> {
        let mut locations = Vec::new();
        if let Some(directory) =
            state_root.map(|root| root.join("native-libraries").join(format!("{os}-{arch}")))
        {
            locations.push(directory.join(filename));
        }
        let configured = std::env::var_os("LIBRARY_PATH");
        for directory in configured
            .as_ref()
            .into_iter()
            .flat_map(std::env::split_paths)
            .filter(|path| path.is_absolute())
        {
            locations.push(directory.join(filename));
        }
        // The default C compiler supplies the system archive paths on native
        // Linux, exactly like the historical archive staging.
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) && target == native::LINUX_X86_64
        {
            if let Ok(output) = std::process::Command::new("cc")
                .env_remove("LIBRARY_PATH")
                .arg(format!("-print-file-name={filename}"))
                .output()
            {
                if output.status.success() {
                    let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
                    if path.is_absolute() {
                        locations.push(path);
                    }
                }
            }
        }
        locations
    };
    let mut artifacts = Vec::new();
    let mut paths = BTreeMap::new();
    for (filename, form) in &staged_forms {
        for path in staged_locations(filename) {
            if !path.is_file() {
                continue;
            }
            let Ok(content) = fs::read(&path) else { continue };
            let identity = format!("{:x}", Sha256::digest(&content));
            if paths.contains_key(&identity) {
                continue;
            }
            artifacts.push(llmlang_spg::native_candidates::NativeArtifact {
                library: library.to_owned(),
                abi: abi.to_owned(),
                form: *form,
                provenance: ArtifactProvenance::Staged,
                version: None,
                identity: identity.clone(),
            });
            paths.insert(identity, path);
        }
    }
    // System SDK providers exist only on macOS aarch64: the SDK stub or
    // dylib of the library is a shared-library artifact of system
    // provenance. An absent `xcrun` reports nothing.
    if target == native::MACOS_AARCH64 {
        if let Ok(output) = std::process::Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
        {
            if output.status.success() {
                let sdk = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
                for filename in [format!("lib{library}.tbd"), format!("lib{library}.dylib")] {
                    let path = sdk.join("usr/lib").join(&filename);
                    if !path.is_file() {
                        continue;
                    }
                    let Ok(content) = fs::read(&path) else { continue };
                    let identity = format!("{:x}", Sha256::digest(&content));
                    artifacts.push(llmlang_spg::native_candidates::NativeArtifact {
                        library: library.to_owned(),
                        abi: abi.to_owned(),
                        form: ArtifactForm::SharedLibrary,
                        provenance: ArtifactProvenance::System,
                        version: None,
                        identity: identity.clone(),
                    });
                    paths.insert(identity, path);
                    break;
                }
            }
        }
    }
    (artifacts, paths)
}

/// The mandatory machine-level validation of the selected artifact (plan
/// item 050): the production build path checks that the selected file is a
/// readable archive of the selected form before staging. A failure is
/// terminal — the chain never retries another candidate and never falls
/// back to the other linkage form (ADR-073).
fn validate_artifact(
    paths: &BTreeMap<String, PathBuf>,
    candidate: &NativeCandidate,
) -> llmlang_spg::Result<()> {
    let path = paths.get(&candidate.identity).ok_or_else(|| {
        llmlang_spg::Error::Invalid(format!(
            "resolved native artifact {} of {}:{} on {} is absent from the discovered environment",
            candidate.identity, candidate.library, candidate.kind.as_str(), candidate.abi,
        ))
    })?;
    let mut magic = Vec::with_capacity(8);
    fs::File::open(path)
        .and_then(|mut file| file.take(8).read_to_end(&mut magic))
        .map_err(|error| {
            llmlang_spg::Error::Invalid(format!(
                "cannot read native artifact {}: {error}",
                path.display()
            ))
        })?;
    match candidate.provenance {
        // The system SDK provider is verified by the staging probe that
        // links the requested symbols.
        ArtifactProvenance::System => Ok(()),
        ArtifactProvenance::Staged => match candidate.form {
            ArtifactForm::StaticArchive => {
                if magic != *b"!<arch>\n" {
                    return Err(llmlang_spg::Error::Invalid(
                        "unified native import requires a regular static archive".into(),
                    ));
                }
                Ok(())
            }
            ArtifactForm::SharedLibrary => {
                let valid = if candidate.abi == MACOS_AARCH64_C_ABI {
                    matches!(
                        magic.as_slice(),
                        [0xcf, 0xfa, 0xed, 0xfe, ..]
                            | [0xfe, 0xed, 0xfa, 0xcf, ..]
                            | [0xca, 0xfe, 0xba, 0xbe, ..]
                            | [0xba, 0xbe, 0xfe, 0xca, ..]
                    )
                } else {
                    magic.starts_with(b"\x7fELF")
                };
                if valid {
                    Ok(())
                } else {
                    Err(llmlang_spg::Error::Invalid(
                        "unified native import requires a shared library of its target ABI".into(),
                    ))
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_abi_identifies_the_registered_targets() {
        assert_eq!(target_abi(native::LINUX_X86_64), LINUX_X86_64_C_ABI);
        assert_eq!(target_abi(native::MACOS_AARCH64), MACOS_AARCH64_C_ABI);
    }
}
