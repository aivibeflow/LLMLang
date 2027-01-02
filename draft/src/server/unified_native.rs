//! Unified-profile native import resolution for the production build path
//! (ADR-073 plan items 053 and 054).
//!
//! The build lowering of one unified-profile foreign declaration resolves
//! the declaration's exact `(library, type)` import slot through the
//! production chain of the candidate model — artifact discovery,
//! eligibility exclusion, linkage selection and the deterministic artifact
//! choice — and emits the resolved call with its selected calling convention.
//! Filesystem discovery and the machine-level checks
//! of the selected file live here, in the production build path; the pure
//! admission model stays in `llmlang_spg::native_candidates` (048–050) and
//! the Function ABI Contract admission stays in `llmlang_spg::abi_contract`
//! (051–052). The resolution is target-scoped by construction: only the
//! foreign declarations the lowering reaches for the selected target are
//! resolved, so a build never requires the artifacts or the SDK of another
//! target, and every resolution is recorded for the build receipt (054).

pub(super) mod inventory;

use super::{native, validation, Package, Result, ServerError};
use llmlang_spg::abi_contract::{function_abi_contract, FunctionAbiContract};
use llmlang_spg::structure_layout::{ExactLayout, TargetAbiProfile};
use llmlang_spg::native_candidates::{ArtifactForm, ArtifactProvenance, NativeCandidate};
use llmlang_spg::unified_imports::{self, ForeignDeclaration, ImportType};
use llmlang_spg::{CImport, CImportLinkage, CImportProvider, MACOS_AARCH64_C_ABI};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// One selected declaration can be reached through several packages
/// sharing the same immutable implementation. Preserve every owner.
#[derive(Debug)]
pub(super) struct ForeignSlot {
    pub slot: unified_imports::Import,
    pub owners: BTreeMap<String, String>,
}

/// One resolved unified native import, recorded in the build receipt (plan
/// item 054): the exact resolved slot, the actual linkage, the selected
/// artifact and the Function ABI Contract the emitted call was admitted
/// against. The record is derived report data: it never enters the artifact,
/// the wire identity or the VersionHash projection.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(super) struct ResolvedNativeImport {
    pub owners: BTreeMap<String, String>,
    pub impl_hash: String,
    pub assumed_contract_hash: String,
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
    /// Discovery location for this build only. A receipt identifies bytes, independent of path.
    #[serde(skip)]
    pub path: PathBuf,
    /// Where the build environment obtained the selected artifact.
    pub provenance: ArtifactProvenance,
    /// Exact version reported by the environment, never inferred.
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata_sha256: Option<String>,
    /// Only the state directory supplies version assertions. Absence there
    /// is also part of the observation that must survive staging.
    #[serde(skip)]
    pub watches_metadata: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_inventory: Option<inventory::Inventory>,
    /// The Function ABI Contract of the emitted call (plan item 051): the
    /// target profile's argument and result passing rules the lowering was
    /// admitted against.
    pub contract: FunctionAbiContract,
    /// The exact pins used for aggregate classification and native emission.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layouts: BTreeMap<String, ExactLayout>,
    #[serde(skip)]
    pub classified: BTreeMap<String, llmlang_spg::abi_contract::SelectedLayout>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub record_reads: BTreeMap<String, Vec<super::foreign_tail::RecordRead>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub record_callbacks: BTreeMap<String, BTreeMap<usize, llmlang_spg::canonical_ast::DirectCall>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pointer_callbacks: BTreeMap<String, BTreeMap<usize, llmlang_spg::canonical_ast::DirectCall>>,
}

impl ResolvedNativeImport {
    /// Check the wrapper prototype before emitting the foreign call. The
    /// enclosing ABI sees only a pointer word, so compare the exact slot
    /// types as well as the pointed-to calling convention and passing rules.
    pub(super) fn check_callbacks(
        &self, import: &CImport, version: &str, signature: &llmlang_spg::FunctionSignature,
    ) -> Result<()> {
        use llmlang_spg::abi_contract::{function_pointer_contract_with_layouts, require_callback_compatibility, CallbackSlot};
        let typed = &signature.typed;
        let parameters = typed["parameters"].as_array().ok_or_else(|| validation("missing parameters"))?;
        let mut expected = self.contract.callbacks.iter();
        for (slot, kind) in parameters.iter().enumerate()
            .map(|(i, parameter)| (CallbackSlot::Parameter(i), &parameter["type"]))
            .chain([(CallbackSlot::Result, &typed["result"])])
        {
            let Some(spelling) = kind.as_str().filter(|s| llmlang_spg::c_function_type(version, s).is_some())
                else { continue };
            let callback = expected.next().filter(|c| c.slot == slot && c.spelling == spelling)
                .ok_or_else(|| validation("callback type or position differs from selected ABI"))?;
            for (pin, hash) in llmlang_spg::callback_records(kind) {
                if !self.layouts.get(pin).is_some_and(|layout| layout.layout_hash() == hash) {
                    return Err(validation("missing or stale callback layout"));
                }
            }
            let actual = function_pointer_contract_with_layouts(&import.abi, "C", version, spelling,
                &self.classified).map_err(validation)?;
            require_callback_compatibility(&callback.contract, "C", &actual).map_err(validation)?;
        }
        if expected.next().is_some() {
            return Err(validation("missing callback in emitted signature"));
        }
        if !self.contract.callbacks.is_empty() {
            if self.contract.calling_convention != "C" || self.contract.target_abi != import.abi
                || self.abi != import.abi || self.symbol != import.symbol || self.library != import.library
                || self.contract.attributes != import.call_abi.clone().unwrap_or_default()
            {
                return Err(validation("callback import differs from selected foreign declaration"));
            }
            if typed["safety"] == "safe" || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
                || typed.get("type_parameters").is_some()
            {
                return Err(validation("callback imports require a concrete synchronous unsafe boundary"));
            }
        }
        Ok(())
    }
}

/// The build failure of one foreign declaration's native resolution: the
/// environment cannot satisfy the declared slot, so the build stops with the
/// production resolver's own diagnostic (the historical build failures of a
/// missing C import archive use the same code).
fn resolution_failure(
    declaration: &ForeignDeclaration, abi: &str, error: llmlang_spg::Error,
) -> ServerError {
    ServerError::new(
        "BuildFailed",
        format!(
            "unified foreign declaration {}:{} symbol {} on {}: {error}",
            declaration.library, declaration.kind.as_str(), declaration.symbol, abi,
        ),
    )
}

/// ABI inputs determined by the exact source graph. No native library has
/// been selected or loaded at this point.
pub(super) struct DeclarationAbi {
    pub declaration: ForeignDeclaration,
    pub slot: unified_imports::Import,
    pub provided: String,
    pub effect: Option<llmlang_spg::CImportEffect>,
    pub call_abi: Option<llmlang_spg::CImportCallAbi>,
    pub contract: FunctionAbiContract,
    layouts: llmlang_spg::abi_contract::ForeignLayouts,
}

impl DeclarationAbi {
    /// Validate the signature and effect rules for a linkage fixed by the
    /// macOS slot. A preference may still resolve either way at build time.
    /// This checks no artifact and grants no external premise.
    pub(super) fn check_fixed_macos_signature(
        &self, package: &Package, row: &Value,
    ) -> Result<Option<llmlang_spg::CImportEffect>> {
        if (self.contract.arch, self.contract.os) != native::MACOS_AARCH64 {
            return Err(validation("expected a macOS AArch64 declaration"));
        }
        let linkage = match self.slot.kind {
            ImportType::StaticLibraryOnly => CImportLinkage::StaticArchive,
            ImportType::SharedLibraryOnly => CImportLinkage::SystemLibrary,
            ImportType::StaticLibraryFirst | ImportType::SharedLibraryFirst => return Ok(None),
            ImportType::NativePackage => return Err(validation("expected a native library slot")),
        };
        let signature = package.function_signature(row).map_err(validation)?;
        let import = self.import(package, native::MACOS_AARCH64, linkage)?;
        import.check_signature(&signature).map_err(validation)?;
        Ok(import.effect)
    }

    /// Apply the emitted C import rules without identifying a native artifact.
    fn import(
        &self, package: &Package, target: native::Target<'_>, linkage: CImportLinkage,
    ) -> Result<CImport> {
        CImport::resolve(
            &package.manifest,
            CImportProvider {
                abi: self.contract.target_abi.to_owned(), linkage, library: self.slot.library.clone(),
            },
            self.declaration.symbol.clone(),
            self.effect,
            self.call_abi.clone(),
            target,
        ).map_err(validation)
    }
}

/// Check a target-specific declaration before either a conditional source
/// obligation or the mandatory artifact discovery and validation at build.
pub(super) fn declaration_abi(
    package: &Package, row: &Value, target: native::Target<'_>, scoped: Option<&ForeignSlot>,
) -> Result<DeclarationAbi> {
    let declaration = ForeignDeclaration::from_body(&row["canonical_body"]).map_err(validation)?;
    let local;
    let imports = if let Some(binding) = scoped {
        std::slice::from_ref(&binding.slot)
    } else {
        local = unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
        local.as_slice()
    };
    let slot = declaration.resolve(imports).map_err(validation)?;
    let profile = TargetAbiProfile::for_native_target(target).map_err(validation)?;
    // Exact foreign layout selection still reads the version-1 structure profile.
    if profile.version != 1 {
        return Err(validation("unified foreign layouts require target ABI profile version 1"));
    }
    let abi = profile.abi.as_str();
    // The recorded foreign contract rules of the provided contract, read
    // with the same `{contract_hash}:{rule}` prefix scan the historical
    // C-import machinery applies (`Package::foreign_effect`,
    // `Package::foreign_call_abi`). A rule that is not canonical refuses
    // here like it refuses on the historical path.
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing provided contract"))?;
    let effect = package.foreign_effect(provided).map_err(validation)?;
    let call_abi = package.foreign_call_abi(provided).map_err(validation)?;
    // The Function ABI Contract admission of the emitted call (plan item
    // 051): the contract is computed from the requested target profile, the
    // declared calling convention, the exact signature and the recorded
    // foreign ABI attributes — the default attributes when the provided
    // contract records none; the host ABI never participates, and an
    // unsupported combination fails closed before any artifact environment
    // is probed. The emitted wrapper passes the same registry types the
    // contract classified, so the historical C-import mechanism and the
    // contract agree by construction.
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters: Vec<serde_json::Value> = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing foreign signature parameters"))?
        .iter()
        .map(|parameter| parameter["type"].clone())
        .collect();
    let layouts = package.foreign_layouts(
        abi, parameters.iter().chain([&signature.typed["result"]]),
    ).map_err(validation)?;
    let contract = function_abi_contract(
        abi,
        &declaration.calling_convention,
        &package.manifest.language_version,
        &parameters,
        &signature.typed["result"],
        &layouts.classified,
        &call_abi.clone().unwrap_or_default(),
    )
    .map_err(validation)?;
    llmlang_spg::native_candidates::validate_discovery_name(abi, &slot.library)
        .map_err(|error| resolution_failure(&declaration, abi, error))?;
    Ok(DeclarationAbi {
        slot: slot.clone(), declaration, provided: provided.into(), effect, call_abi, contract, layouts,
    })
}

/// Resolve one unified-profile foreign declaration for the build target
/// (plan item 053): the exact `(library, type)` slot resolution in the
/// package's own IMPORTS table (047), the production artifact discovery,
/// eligibility exclusion and linkage selection (048–049), the deterministic
/// artifact choice with the mandatory machine-level validation of the
/// selected file (050), and the Function ABI Contract admission of the
/// emitted call (051). The recorded foreign contract rules of the provided
/// contract — the CONTRACT_RULES table the historical profile stores
/// unchanged — are consumed exactly like the historical build of a ruled
/// declaration (owner decision of 2026-12-15): the same prefix scan feeds
/// the ownership effect and the explicit call ABI options into the
/// classification and into the emitted import, whose full historical
/// admission `CImport::resolve` runs over the resolved provider. Returns the
/// historical C import the lowering emits — its linkage is the resolved
/// one, so the historical staging machinery links exactly the selected
/// artifact — together with the receipt record of the resolution.
pub(super) fn resolve_scoped_declaration(
    package: &Package, row: &Value, target: native::Target<'_>, state_root: Option<&Path>,
    scoped: Option<&ForeignSlot>,
) -> Result<(CImport, ResolvedNativeImport)> {
    let classified = declaration_abi(package, row, target, scoped)?;
    let declaration = &classified.declaration;
    let slot = &classified.slot;
    let abi = classified.contract.target_abi;
    let (available, paths, metadata) = discover_artifacts(state_root, target, abi, slot)?;
    let candidates = llmlang_spg::native_candidates::eligible_candidates(slot, abi, &available)
        .map_err(|error| resolution_failure(declaration, abi, error))?;
    let resolved = candidates
        .resolve_artifact(|candidate| validate_artifact(&paths, candidate))
        .map_err(|error| resolution_failure(declaration, abi, error))?;
    // Availability was fixed before selection. A staging or linking failure
    // cannot authorize retrying another provider (ADR-073).
    let linkage = match (resolved.artifact.form, resolved.artifact.provenance) {
        (ArtifactForm::StaticArchive, _) => CImportLinkage::StaticArchive,
        (ArtifactForm::SharedLibrary, ArtifactProvenance::System) => CImportLinkage::SystemLibrary,
        (ArtifactForm::SharedLibrary, ArtifactProvenance::Staged)
            if target == native::LINUX_X86_64 => CImportLinkage::StagedShared,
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
    // The historical admission of the emitted call over the resolved
    // provider (CImport::resolve): the exact target scope, the macOS
    // aarch64-only ownership effect and call ABI surface, and the system
    // SDK effect registry of the resolved shared linkage validate exactly
    // like the historical build of a ruled declaration.
    let import = classified.import(package, target, linkage)?;
    let DeclarationAbi { declaration, provided, contract, layouts, .. } = classified;
    let receipt = ResolvedNativeImport {
        record_reads: BTreeMap::new(),
        record_callbacks: BTreeMap::new(),
        pointer_callbacks: BTreeMap::new(),
        owners: scoped.map(|binding| binding.owners.clone()).unwrap_or_default(),
        impl_hash: row["impl_hash"].as_str().ok_or_else(|| validation("missing foreign implementation"))?.to_owned(),
        assumed_contract_hash: provided,
        symbol: declaration.symbol,
        library: slot.library.clone(),
        kind: slot.kind,
        abi: contract.target_abi,
        linkage: match linkage {
            CImportLinkage::StaticArchive => "static",
            CImportLinkage::SystemLibrary | CImportLinkage::StagedShared => "shared",
        },
        identity: resolved.artifact.identity.clone(),
        path: paths[&resolved.artifact.identity].clone(),
        provenance: resolved.artifact.provenance,
        version: resolved.artifact.version.clone(),
        watches_metadata: target == native::LINUX_X86_64 && state_root.is_some_and(|root|
            paths[&resolved.artifact.identity].parent() == Some(root.join("native-libraries/linux-x86_64").as_path())),
        metadata_sha256: metadata.get(&resolved.artifact.identity).cloned(),
        shared_inventory: if linkage == CImportLinkage::StagedShared {
            Some(inventory::discover(&paths[&resolved.artifact.identity], &resolved.artifact.identity)?)
        } else { None },
        contract,
        layouts: layouts.exact,
        classified: layouts.classified,
    };
    Ok((import, receipt))
}

#[cfg(test)]
fn resolve_foreign_declaration(
    package: &Package, row: &Value, target: native::Target<'_>, state_root: Option<&Path>,
) -> Result<(CImport, ResolvedNativeImport)> {
    resolve_scoped_declaration(package, row, target, state_root, None)
}

// A failed lookup cannot establish absence. Otherwise a transient I/O
// error could silently change the linkage or the winning artifact of a
// given form, even during replay of a previous fallback selection.
fn read_provider(path: &Path, allowed: bool) -> Result<Option<Vec<u8>>> {
    let read = || -> std::io::Result<Option<Vec<u8>>> {
        let entry = match fs::symlink_metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        // A present symlink must resolve. A dangling link or disappearance
        // after lookup is a discovery error, even when reported as ENOENT.
        let file = if entry.is_symlink() { fs::metadata(path)? } else { entry };
        if !file.is_file() {
            return Err(std::io::Error::other("not a regular file"));
        }
        fs::read(path).map(Some)
    };
    match read() {
        Ok(content) => Ok(content),
        // Still report readable excluded forms for identity conflict checks.
        Err(_) if !allowed => Ok(None),
        Err(error) => Err(ServerError::new(
            "BuildFailed",
            format!("cannot inspect native provider {}: {error}", path.display()),
        )),
    }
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
    abi: &str,
    slot: &unified_imports::Import,
) -> Result<(Vec<llmlang_spg::native_candidates::NativeArtifact>, BTreeMap<String, PathBuf>, BTreeMap<String,String>)> {
    let library = &slot.library;
    let mut metadata = BTreeMap::new();
    let (arch, os) = target;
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
        let allowed = !matches!((slot.kind, *form),
            (ImportType::StaticLibraryOnly, ArtifactForm::SharedLibrary)
            | (ImportType::SharedLibraryOnly, ArtifactForm::StaticArchive));
        for path in staged_locations(filename) {
            let Some(content) = read_provider(&path, allowed)? else { continue };
            let identity = format!("{:x}", Sha256::digest(&content));
            // Report every form. Deduplicating by digest here would hide
            // an archive masquerading as a preferred shared provider.
            let mut artifact = llmlang_spg::native_candidates::NativeArtifact {
                library: library.to_owned(),
                abi: abi.to_owned(),
                form: *form,
                provenance: ArtifactProvenance::Staged,
                version: None,
                identity: identity.clone(),
            };
            if target == native::LINUX_X86_64 && state_root.is_some_and(|root|
                path == root.join("native-libraries/linux-x86_64").join(filename))
                && allowed
            {
                if let Some((version, digest)) = inventory::metadata(&path, &artifact)? {
                    artifact.version = Some(version);
                    metadata.insert(identity.clone(), digest);
                }
            }
            artifacts.push(artifact);
            paths.entry(identity).or_insert(path);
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
                    let allowed = slot.kind != ImportType::StaticLibraryOnly;
                    let Some(content) = read_provider(&path, allowed)? else { continue };
                    let identity = format!("{:x}", Sha256::digest(&content));
                    artifacts.push(llmlang_spg::native_candidates::NativeArtifact {
                        library: library.to_owned(),
                        abi: abi.to_owned(),
                        form: ArtifactForm::SharedLibrary,
                        provenance: ArtifactProvenance::System,
                        version: None,
                        identity: identity.clone(),
                    });
                    paths.entry(identity).or_insert(path);
                    break;
                }
            }
        }
    }
    Ok((artifacts, paths, metadata))
}

fn linux_shared_header(bytes: &[u8]) -> bool {
    // ELF64, little endian, current version, Linux OS ABI, ET_DYN, EM_X86_64.
    bytes.starts_with(b"\x7fELF\x02\x01\x01")
        && bytes.get(7).copied().is_some_and(super::c_abi::linux_elf_osabi)
        && bytes.get(16..20) == Some(&[3, 0, 62, 0])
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
    let mut magic = Vec::with_capacity(20);
    fs::File::open(path)
        .and_then(|file| file.take(20).read_to_end(&mut magic))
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
                if !magic.starts_with(b"!<arch>\n") {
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
                    linux_shared_header(&magic)
                };
                if valid {
                    Ok(())
                } else {
                    Err(llmlang_spg::Error::Invalid(
                        "staged shared native artifact must be a shared library of its target ABI".into(),
                    ))
                }
            }
        },
    }
}

/// Match lowered declarations before emitting a receipt or allowing the
/// legacy archive staging code to look up providers by library name.
pub(super) fn check_slots(
    output: &native::Output,
    target: Option<native::Target<'_>>,
) -> Result<()> {
    if !output
        .native_slots
        .keys()
        .eq(output.native_resolutions.keys())
    {
        return Err(ServerError::new(
            "BuildFailed",
            "missing or unexpected unified native resolution",
        ));
    }
    let mut conventions = BTreeMap::new();
    for (id, slot) in &output.native_slots {
        let kind = slot.kind;
        let r = &output.native_resolutions[id];
        let import = output
            .imports
            .get(id)
            .ok_or_else(|| validation("missing lowered native import"))?;
        let (linkage, provenance, allowed) = match import.linkage {
            CImportLinkage::StaticArchive => (
                "static",
                ArtifactProvenance::Staged,
                matches!(
                    kind,
                    ImportType::StaticLibraryOnly
                        | ImportType::StaticLibraryFirst
                        | ImportType::SharedLibraryFirst
                ),
            ),
            CImportLinkage::SystemLibrary | CImportLinkage::StagedShared => (
                "shared",
                if import.linkage == CImportLinkage::SystemLibrary {
                    ArtifactProvenance::System
                } else {
                    ArtifactProvenance::Staged
                },
                matches!(
                    kind,
                    ImportType::SharedLibraryOnly
                        | ImportType::SharedLibraryFirst
                        | ImportType::StaticLibraryFirst
                ),
            ),
        };
        if !allowed
            || r.kind != kind
            || r.library != slot.library
            || r.symbol != slot.symbol
            || r.impl_hash != *id
            || r.library != import.library
            || r.symbol != import.symbol
            || r.linkage != linkage
            || r.provenance != provenance
            || r.abi != import.abi
            || r.contract.target_abi != r.abi
            || r.contract.calling_convention != slot.calling_convention
            || llmlang_spg::abi_contract::rust_calling_convention(r.abi, &slot.calling_convention)
                .is_err()
            || (r.contract.calling_convention != llmlang_spg::abi_contract::C_CALLING_CONVENTION
                && !r.contract.callbacks.is_empty())
            || r.contract
                .callbacks
                .iter()
                .any(|cb| cb.contract.target_abi != r.abi || cb.contract.calling_convention != "C")
            || r.contract.attributes != import.call_abi.clone().unwrap_or_default()
            || target.is_some_and(|t| t != (r.contract.arch, r.contract.os))
        {
            return Err(ServerError::new(
                "BuildFailed",
                format!("inconsistent native resolution for {id}"),
            ));
        }
        // A staged artifact can be discovered under two library names.
        // Both names may resolve to the same entry point in one ELF file.
        if r.provenance == ArtifactProvenance::Staged
            && conventions
                .insert((&r.identity, &r.symbol), r.contract.calling_convention)
                .is_some_and(|prior| prior != r.contract.calling_convention)
        {
            return Err(validation(format!(
                "conflicting C import signatures for {}",
                r.symbol
            )));
        }
    }
    Ok(())
}

pub(super) fn receipt(output: &native::Output) -> Result<Value> {
    check_slots(output, None)?;
    Ok(serde_json::to_value(output.native_resolutions.values().collect::<Vec<_>>())?)
}

/// Path-independent input to scoped proof generation. A verified caller
/// never upgrades an external implementation's contract into a proved fact.
pub(super) fn verification_context(output: &native::Output) -> Result<Option<Value>> {
    if output.native_resolutions.is_empty() {
        check_slots(output, None)?;
        return Ok(None);
    }
    Ok(Some(serde_json::json!({
        "native_resolutions_digest": super::hash(&receipt(output)?)?,
        "foreign_assumptions": "ASSUMED",
    })))
}

pub(super) fn shared_filename(identity: &str) -> String {
    format!("libllmlang_native_{identity}.so")
}

/// Check the exact copy the wrapper will load. A dependency's symbol, an
/// undefined reference, a data export or a non-default symbol version cannot
/// satisfy a function declaration. Never execute the provider during a build.
fn dynamic_exports(path: &Path, dependencies: &[PathBuf]) -> Result<std::collections::BTreeSet<String>> {
    let result = std::process::Command::new("readelf")
        .env("LC_ALL", "C")
        .args(["--wide", "--dynamic", "--dyn-syms"]).arg(path).output()
        .map_err(|error| ServerError::new("BuildFailed", format!("cannot inspect shared provider: {error}")))?;
    let symbols = String::from_utf8_lossy(&result.stdout);
    if !result.status.success() || !result.stderr.is_empty()
        || symbols.lines().any(|line| line.contains("(FLAGS_1)") && line.split_whitespace().any(|v| v == "PIE"))
    {
        return Err(ServerError::new("BuildFailed", "invalid staged shared native artifact"));
    }
    let mut exports = std::collections::BTreeSet::new();
    for line in symbols.lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if let [_, _, _, "FUNC", "GLOBAL" | "WEAK", "DEFAULT" | "PROTECTED", index, name, ..] = fields.as_slice() {
            if index.parse::<u32>().is_ok() {
                exports.insert(name.split_once("@@").map_or(*name, |(plain, _)| plain).to_owned());
            }
        }
    }
    // Link a throwaway consumer without loading the input. Reject unresolved
    // relocations or missing linker dependencies before publishing a wrapper.
    let probe = tempfile::tempdir_in(path.parent().expect("private build directory"))?;
    let source = probe.path().join("probe.c");
    fs::write(&source, "int main(void) { return 0; }\n")?;
    let linked = std::process::Command::new("cc")
        .arg(&source).arg("-Wl,--no-as-needed,--no-allow-shlib-undefined")
        .arg(path).args(dependencies).arg("-o").arg(probe.path().join("probe")).output()
        .map_err(|error| ServerError::new("BuildFailed", format!("cannot run shared provider linker: {error}")))?;
    if !linked.status.success() {
        return Err(ServerError::new("BuildFailed", format!(
            "cannot link staged shared native artifact: {}", String::from_utf8_lossy(&linked.stderr),
        )));
    }
    Ok(exports)
}

/// Copy a selected provider once, even when several imports use it. A change
/// between discovery and copy must not change the meaning of a build receipt.
pub(super) fn stage_shared(output: &native::Output, directory: &Path) -> Result<Vec<PathBuf>> {
    check_slots(output, None)?;
    stage_selected_shared(&output.native_resolutions, directory)
}

pub(super) fn stage_selected_shared(
    resolutions: &BTreeMap<String, ResolvedNativeImport>, directory: &Path,
) -> Result<Vec<PathBuf>> {
    let mut providers = BTreeMap::new();
    let mut companions = std::collections::BTreeSet::new();
    for resolution in resolutions.values().filter(|r|
        r.linkage == "shared" && r.provenance == ArtifactProvenance::Staged
    ) {
        inventory::recheck_metadata(resolution)?;
        let inventory = resolution.shared_inventory.as_ref()
            .ok_or_else(|| ServerError::new("BuildFailed", "missing shared provider inventory"))?;
        let dependencies = inventory.stage(&resolution.path, directory)?;
        companions.extend(dependencies.iter().cloned());
        let staged = directory.join(shared_filename(&resolution.identity));
        if !providers.contains_key(&staged) {
            fs::copy(&resolution.path, &staged)?;
            if super::verification_runs::file_digest(&staged)? != resolution.identity {
                return Err(ServerError::new("BuildFailed", "staged shared native artifact changed after selection"));
            }
            providers.insert(staged.clone(), dynamic_exports(&staged, &dependencies)?);
        }
        if inventory::discover(&staged, &resolution.identity)? != *inventory {
            return Err(ServerError::new("BuildFailed", "staged native inventory changed after selection"));
        }
        if !providers[&staged].contains(&resolution.symbol) {
            return Err(ServerError::new("BuildFailed", format!(
                "staged shared native artifact {} does not define function {}",
                resolution.identity, resolution.symbol,
            )));
        }
    }
    companions.extend(providers.into_keys());
    Ok(companions.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::private_state_directory;
    use llmlang_spg::abi_contract::SelectedMemberKind;
    use llmlang_spg::LINUX_X86_64_C_ABI;

    fn linux_declaration(package: &mut Package, policy: &str, ty: Value) -> Value {
        use serde_json::json;
        package.tables.get_mut("imports").unwrap().insert(
            format!("llmlang_probe:{policy}"), json!({"library": "llmlang_probe", "type": policy}),
        );
        let signature = package.stage_function_signature(&json!({
            "safety": "unsafe", "parameters": [{"name": "x", "type": ty}], "result": ty,
        })).unwrap();
        json!({
            "impl_hash": "21".repeat(32), "function_signature_hash": signature,
            "canonical_body": {"encoding_version": 1, "foreign": {
                "library": "llmlang_probe", "type": policy,
                "symbol": "probe", "callingConvention": "C"}},
            "provided_contract_hash": "ab".repeat(32), "arch": "x86_64", "os": "linux",
        })
    }

    fn linux_package(root: &Path) -> Package {
        let directory = root.join("native-libraries/linux-x86_64");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("libllmlang_probe.a"), b"!<arch>\n").unwrap();
        Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        }).as_unified_profile().unwrap()
    }

    #[test]
    fn callback_wrapper_checks_the_selected_prototype() {
        let state = private_state_directory();
        let mut package = linux_package(state.path());
        let row = linux_declaration(&mut package, "static_library_only",
            serde_json::json!("CFunction<CConstPtr<U8>,I32>"));
        let (import, receipt) = resolve_foreign_declaration(
            &package, &row, native::LINUX_X86_64, Some(state.path()),
        ).unwrap();
        let version = &package.manifest.language_version;
        let signature = package.function_signature(&row).unwrap();
        receipt.check_callbacks(&import, version, &signature).unwrap();
        let mut changed = signature.clone();
        changed.typed["result"] = Value::from("CFunction<CMutPtr<U8>,I32>");
        assert!(receipt.check_callbacks(&import, version, &changed).is_err());
        let mut changed = signature.clone();
        changed.typed["safety"] = Value::from("safe");
        assert!(receipt.check_callbacks(&import, version, &changed).is_err());
        // Win64 is registered for integer imports. Both callback slots
        // still require C, including the returned function pointer.
        for convention in ["SysV", llmlang_spg::abi_contract::WIN64_CALLING_CONVENTION] {
            for slot in 0..2 {
                let mut changed = receipt.clone();
                changed.contract.callbacks[slot].contract.calling_convention = convention;
                assert!(changed.check_callbacks(&import, version, &signature).is_err());
            }
        }
        let mut changed = receipt.clone();
        changed.contract.callbacks[1].contract.result = None;
        assert!(changed.check_callbacks(&import, version, &signature).is_err());
        let mut changed = import.clone();
        changed.symbol.push_str("_other");
        assert!(receipt.check_callbacks(&changed, version, &signature).is_err());
    }

    #[test]
    fn native_discovery_checks_provider_names_before_constructing_paths() {
        let state = private_state_directory();
        let mut package = linux_package(state.path());
        let policy = "static_library_only";
        let mut row = linux_declaration(&mut package, policy, serde_json::json!("I32"));
        for name in ["dir/provider", r"dir\provider", "external:provider", "lib name"] {
            row["canonical_body"]["foreign"]["library"] = serde_json::json!(name);
            let slot = llmlang_spg::unified_imports::Import {
                library: name.into(), kind: ImportType::StaticLibraryOnly, version: None,
            };
            package.tables.insert("imports".into(), unified_imports::to_rows(&[slot], true).unwrap());
            let error = resolve_foreign_declaration(
                &package, &row, native::LINUX_X86_64, Some(state.path()),
            ).unwrap_err();
            assert_eq!(error.code, "BuildFailed");
            assert!(error.message.contains("library name compatible"), "{error}");
        }
    }

    #[test]
    fn foreign_resolution_cannot_borrow_a_different_packages_import_or_policy() {
        let state = private_state_directory();
        let mut package = linux_package(state.path());
        let row = linux_declaration(&mut package, "static_library_only", serde_json::json!("I32"));
        let mut owner = ForeignSlot {
            slot: unified_imports::Import {
                library: "llmlang_probe".into(), kind: ImportType::StaticLibraryOnly, version: None,
            },
            owners: BTreeMap::from([("provider".into(), "45".repeat(32))]),
        };
        let resolve = |package: &Package, binding: &ForeignSlot| {
            resolve_scoped_declaration(package, &row, native::LINUX_X86_64, Some(state.path()), Some(binding))
        };
        // A matching combined slot cannot satisfy a different policy, a package
        // reference, another name, or an ineligible pin in the owner's table.
        for kind in [ImportType::NativePackage, ImportType::StaticLibraryFirst] {
            owner.slot.kind = kind;
            assert!(resolve(&package, &owner).is_err());
        }
        owner.slot.kind = ImportType::StaticLibraryOnly;
        owner.slot.library = "another".into();
        assert!(resolve(&package, &owner).is_err());
        owner.slot.library = "llmlang_probe".into();
        owner.slot.version = Some("unavailable".into());
        assert_eq!(resolve(&package, &owner).unwrap_err().code, "BuildFailed");
        package.tables.insert("imports".into(), unified_imports::to_rows(&[owner.slot.clone()], true).unwrap());
        owner.slot.version = None;
        let (_, receipt) = resolve(&package, &owner).unwrap();
        assert_eq!(receipt.owners, owner.owners);
        assert_eq!(receipt.linkage, "static");
    }

    #[test]
    fn selected_staged_shared_library_fails_without_retrying_the_archive() {
        let state = private_state_directory();
        let mut package = linux_package(state.path());
        fs::write(state.path().join("native-libraries/linux-x86_64/libllmlang_probe.so"),
            b"\x7fELF").unwrap();
        for policy in ["shared_library_first", "shared_library_only"] {
            let row = linux_declaration(&mut package, policy, serde_json::json!("I32"));
            let error = resolve_foreign_declaration(
                &package, &row, native::LINUX_X86_64, Some(state.path()),
            ).unwrap_err();
            assert_eq!(error.code, "BuildFailed");
            assert!(error.message.contains("staged shared native artifact"), "{error}");
        }
        let row = linux_declaration(&mut package, "static_library_first", serde_json::json!("I32"));
        let (_, receipt) = resolve_foreign_declaration(
            &package, &row, native::LINUX_X86_64, Some(state.path()),
        ).unwrap();
        assert_eq!(receipt.linkage, "static");
    }

    #[test]
    fn aggregate_import_classifies_the_selected_nested_layout_and_emits_it() {
        use llmlang_spg::structure::Declaration;
        use llmlang_spg::structure_layout::exact_declaration_row;
        use serde_json::json;
        let state = private_state_directory();
        let mut package = linux_package(state.path());
        let target = TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 };
        let inner: Declaration = serde_json::from_value(json!({
            "name": "api.Inner", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "x", "type": "F64"}],
        })).unwrap();
        let inner_row = exact_declaration_row(&inner, |_| unreachable!()).unwrap();
        let inner_pin = inner_row["struct_impl_hash"].as_str().unwrap();
        let inner_layout = ExactLayout::derive_record(
            inner_pin, &inner, target.clone(), Default::default(), |_| None,
        ).unwrap();
        let pair: Declaration = serde_json::from_value(json!({
            "name": "api.Pair", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "first", "type": {"struct_impl_hash": inner_pin}},
                       {"name": "second", "type": "U16"}],
        })).unwrap();
        let pair_row = exact_declaration_row(&pair, |_| {
            Ok(inner_row["identity_hash"].as_str().unwrap().into())
        }).unwrap();
        let pin = pair_row["struct_impl_hash"].as_str().unwrap();
        let pair_layout = ExactLayout::derive_record(
            pin, &pair, target.clone(),
            serde_json::from_value(json!({"first": {"layout_hash": inner_layout.layout_hash()}})).unwrap(),
            |_| Some(&inner_layout),
        ).unwrap();
        let tables = &mut package.tables;
        tables.get_mut("structures").unwrap().insert(inner_pin.into(), inner_row.clone());
        tables.get_mut("structures").unwrap().insert(pin.into(), pair_row.clone());
        let row = linux_declaration(&mut package, "static_library_only", json!({"struct_impl_hash": pin}));
        let resolve = |package: &Package| {
            resolve_foreign_declaration(package, &row, native::LINUX_X86_64, Some(state.path()))
        };
        assert!(resolve(&package).unwrap_err().message.contains("missing selected layout"));
        for layout in [&inner_layout, &pair_layout] {
            package.tables.get_mut("structure_layouts").unwrap()
                .insert(layout.layout_hash().into(), json!(layout));
        }
        let (import, receipt) = resolve(&package).unwrap();
        let parameter = &receipt.contract.parameters[0];
        let layout = parameter.layout.as_ref().unwrap();
        assert_eq!(layout.geometry, *pair_layout.geometry());
        assert_eq!(receipt.contract.result.as_ref().unwrap().layout.as_ref(), Some(layout));
        assert_eq!(receipt.layouts[inner_pin], inner_layout);
        assert!(matches!(layout.members[0].kind, SelectedMemberKind::Aggregate { .. }));
        let mut records = crate::native_record::Reachable::default();
        records.add_signature(&package.function_signature(&row).unwrap().typed);
        records.add_foreign_layouts(&receipt.layouts).unwrap();
        let (definitions, _) = crate::native_record::emit(&package, records, Vec::new(), &BTreeMap::new()).unwrap();
        assert!(definitions.contains(pin) && definitions.contains(inner_pin));
        crate::c_abi::emit_import(&package, &row, &import, receipt.contract.calling_convention, false).unwrap();

        // A stored alternative cannot silently replace a bound selection.
        let alternate = ExactLayout::derive_record(pin, &pair, target.clone(),
            serde_json::from_value(json!({"first": {"layout_hash": inner_layout.layout_hash()},
                "second": {"byte_order": "net"}})).unwrap(), |_| Some(&inner_layout),
        ).unwrap();
        package.tables.get_mut("structure_layouts").unwrap()
            .insert(alternate.layout_hash().into(), json!(alternate));
        assert!(resolve(&package).unwrap_err().message.contains("ambiguous selected layout"));
        let version = "ac".repeat(32);
        let ty = pair_layout.type_hash().unwrap();
        package.tables.get_mut("versions").unwrap().insert(version.clone(), json!({}));
        package.tables.get_mut("structure_types").unwrap().insert(ty.clone(), json!({
            "type_hash": ty, "layout_hash": pair_layout.layout_hash(),
        }));
        package.tables.get_mut("structure_bindings").unwrap()
            .insert(target.binding_key(&version, "api.Pair").unwrap(), json!({
                "structure_name": "api.Pair", "type_hash": ty, "version_hash": version,
                "target_abi_profile": target,
            }));
        assert_eq!(resolve(&package).unwrap().1.layouts[pin], pair_layout);
        // A linked caller retains both layouts but only the provider owns
        // this binding. Classification and wrapper emission must agree.
        let mut linked = package.clone();
        let bindings = std::mem::take(linked.tables.get_mut("structure_bindings").unwrap());
        linked.link_structure_bindings("api", &version, &bindings).unwrap();
        let (import, receipt) = resolve(&linked).unwrap();
        assert_eq!(receipt.layouts[pin], pair_layout);
        crate::c_abi::emit_import(&linked, &row, &import, receipt.contract.calling_convention, false).unwrap();
        // A callback carries the exact layout pin. Graph admission must
        // resolve it through the same owner without a local selection.
        let mut callback = package.clone();
        for table in ["imports", "versions", "structure_bindings"] {
            callback.tables.get_mut(table).unwrap().clear();
        }
        let stage = |package: &mut Package, layout: &ExactLayout| {
            let record = format!("Structure<{pin}:{}>", layout.layout_hash());
            package.stage_function_signature(&json!({
                "safety": "unsafe", "parameters": [
                    {"name": "apply", "type": format!("CFunction<{record},{record}>")}
                ], "result": "Unit",
            })).unwrap();
        };
        stage(&mut callback, &pair_layout);
        let root = llmlang_spg::graph_membership::StructureBindingRoot {
            structure_name: "api.Pair".into(), target_abi_profile: target.clone(), type_hash: ty,
        };
        let staged = |owner: &str, roots: &[llmlang_spg::graph_membership::StructureBindingRoot]| {
            llmlang_spg::Graph::from_staged_selection(&callback, owner, roots, None)
        };
        let roots = std::slice::from_ref(&root);
        let draft = staged("api", roots).unwrap();
        assert!(draft.objects().all(|node| node.object().table != "structure_bindings"));
        assert!(staged("client", roots).is_err());
        let mut wrong = root.clone();
        wrong.structure_name = "api.Inner".into();
        assert!(staged("api", &[wrong]).unwrap_err().to_string().contains("inconsistent structure binding"));
        assert!(staged("api", &[root.clone(), root.clone()]).is_err());
        assert!(staged("api", &[]).unwrap_err().to_string().contains("ambiguous selected layout"));
        callback.link_structure_bindings("api", &version, &bindings).unwrap();
        llmlang_spg::Graph::from_linked_package(&callback, Some("client")).unwrap();
        assert!(llmlang_spg::Graph::from_package(&callback).unwrap_err()
            .to_string().contains("ambiguous selected layout"));
        stage(&mut callback, &alternate);
        assert!(llmlang_spg::Graph::from_linked_package(&callback, Some("client")).unwrap_err()
            .to_string().contains("callback layout does not match"));
        for view in [&package, &linked] {
            let error = resolve_foreign_declaration(view, &row, native::MACOS_AARCH64, Some(state.path()))
                .unwrap_err();
            assert!(error.message.contains("missing selected layout"), "{error}");
        }
    }

    #[test]
    fn ruled_macos_aggregate_refuses_a_linux_layout_in_graph_and_build() {
        use llmlang_spg::semantic_identity::SemanticFunction;
        use llmlang_spg::structure::Declaration;
        use llmlang_spg::structure_layout::exact_declaration_row;
        use serde_json::json;
        let state = private_state_directory();
        let mut package = linux_package(state.path());
        crate::changes::apply("api", &mut package, &mut Default::default(), json!([
            {"op": "put_import", "library": "support", "type": "static_library_only"},
            {"op": "put_contract", "id": "surface", "rules": [
                {"kind": "foreign_abi", "predicate": {"pointer_only": [0]}}
            ]}
        ]), |_| Ok(vec![])).unwrap();
        let declaration: Declaration = serde_json::from_value(json!({
            "name": "api.Value", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "x", "type": "F64"}],
        })).unwrap();
        let record = exact_declaration_row(&declaration, |_| unreachable!()).unwrap();
        let pin = record["struct_impl_hash"].as_str().unwrap().to_owned();
        package.tables.get_mut("structures").unwrap().insert(pin.clone(), record);
        let signature = package.stage_function_signature(&json!({
            "safety": "unsafe", "parameters": [
                {"name": "data", "type": "ByteSlice"},
                {"name": "item", "type": {"struct_impl_hash": pin}},
            ], "result": {"struct_impl_hash": pin},
        })).unwrap();
        let function = SemanticFunction::new(&signature, json!({
            "encoding_version": 1, "foreign": {
                "library": "support", "type": "static_library_only",
                "symbol": "probe", "callingConvention": "C"
            }
        }), package.tables["contracts"].keys().next().unwrap(), "aarch64", "macos").unwrap();
        let row = function.to_row().unwrap();
        package.tables.get_mut("functions").unwrap().insert(function.impl_hash, row.clone());
        // The exact record model currently registers only Linux x86_64.
        // A ruled macOS declaration cannot substitute that layout.
        let linux = ExactLayout::derive_record(
            &pin, &declaration, TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 },
            Default::default(), |_| None,
        ).unwrap();
        package.tables.get_mut("structure_layouts").unwrap()
            .insert(linux.layout_hash().into(), json!(linux));
        let graph_error = llmlang_spg::Graph::from_package(&package).err().unwrap();
        let build_error = resolve_foreign_declaration(
            &package, &row, native::MACOS_AARCH64, Some(state.path()),
        ).unwrap_err();
        for error in [graph_error.to_string(), build_error.to_string()] {
            assert!(error.contains("missing selected layout"), "{error}");
            assert!(error.contains(MACOS_AARCH64_C_ABI), "{error}");
        }
    }

    #[test]
    fn target_abi_identifies_the_registered_targets() {
        for (target, abi) in [(native::LINUX_X86_64, LINUX_X86_64_C_ABI),
                              (native::MACOS_AARCH64, MACOS_AARCH64_C_ABI)] {
            let selected = TargetAbiProfile::for_native_target(target).unwrap();
            assert_eq!(selected.abi, abi);
            assert_eq!(selected.version, 1);
        }
        assert!(TargetAbiProfile::for_native_target(("i686", "linux")).is_err());
    }

    /// The unified build consumes the recorded foreign contract rules of the
    /// provided contract (owner decision of 2026-12-15): the Function ABI
    /// Contract admission runs with the explicit call ABI attributes and the
    /// emitted import carries the recorded effect and call ABI through the
    /// historical `CImport::resolve` admission, so the emission processes the
    /// same call ABI the historical build of a ruled declaration processes —
    /// the pointer-only slot passes one pointer without a length argument and
    /// the variadic tail emits the C ellipsis. A ruled declaration off its
    /// registered macOS aarch64 surface refuses fail-closed like the
    /// historical admission.
    #[test]
    fn unified_foreign_declaration_consumes_its_recorded_rules() {
        let state = private_state_directory();
        let manifest = llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let contract = "ab".repeat(32);
        let mut package = llmlang_spg::Package::with_tables(manifest, Default::default())
            .as_unified_profile()
            .unwrap();
        package.tables.get_mut("imports").unwrap().insert(
            "support:static_library_only".into(),
            serde_json::json!({"library": "support", "type": "static_library_only"}),
        );
        package.tables.get_mut("contract_rules").unwrap().insert(
            format!("{contract}:{}", "cd".repeat(32)),
            serde_json::json!({
                "kind": "foreign_abi",
                "predicate": {"pointer_only": [0], "variadic_after": 2},
            }),
        );
        let signature_hash = package
            .stage_function_signature(&serde_json::json!({
                "safety": "unsafe",
                "parameters": [
                    {"name": "path", "type": "ByteSlice"},
                    {"name": "flags", "type": "I32"},
                    {"name": "mode", "type": "I32"},
                ],
                "result": "I32",
            }))
            .unwrap();
        let row = serde_json::json!({
            "impl_hash": "11".repeat(32),
            "function_signature_hash": signature_hash,
            "canonical_body": {"encoding_version": 1, "foreign": {
                "library": "support", "type": "static_library_only",
                "symbol": "open", "callingConvention": "C"}},
            "provided_contract_hash": contract,
            "arch": "aarch64", "os": "macos",
        });
        // The staged static archive of the macOS target resolves through the
        // production chain on this host — the machine-level validation reads
        // the archive magic — so the rule consumption runs to the emitted
        // import without a macOS SDK.
        let mut abi = declaration_abi(&package, &row, native::MACOS_AARCH64, None).unwrap();
        assert_eq!(abi.check_fixed_macos_signature(&package, &row).unwrap(), None);
        // A staged acquisition requires AbiResult. The System prototype
        // returning I32 cannot gain that effect on a static import.
        abi.effect = Some(llmlang_spg::CImportEffect::AcquireDescriptor);
        let error = abi.check_fixed_macos_signature(&package, &row).unwrap_err();
        assert!(error.message.contains("signature does not match the declared effect"));
        let directory = state.path().join("native-libraries/macos-aarch64");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("libsupport.a"), b"!<arch>\n0000000").unwrap();
        let (import, receipt) = resolve_foreign_declaration(
            &package, &row, native::MACOS_AARCH64, Some(state.path()),
        )
        .unwrap();
        assert_eq!(import.effect, None);
        let call_abi = import.call_abi.as_ref().unwrap();
        assert_eq!(call_abi.pointer_only, [0]);
        assert_eq!(call_abi.variadic_after, Some(2));
        assert_eq!(import.linkage, CImportLinkage::StaticArchive);
        // The receipt's Function ABI Contract records the explicit attributes
        // the call was admitted against.
        assert_eq!(receipt.contract.attributes.pointer_only, [0]);
        assert_eq!(receipt.contract.attributes.variadic_after, Some(2));

        // The emission processes the recorded call ABI exactly like the
        // historical build of a ruled declaration.
        let source =
            crate::c_abi::emit_import(&package, &row, &import, receipt.contract.calling_convention, false).unwrap().to_string();
        assert!(source.contains("..."), "{source}");
        assert!(!source.contains("len_0"), "{source}");
        // The pointer-only slice slot passes one raw pointer.
        assert!(source.contains("as_ptr"), "{source}");

        // The recorded surface refuses off its registered macOS aarch64
        // target through the 051-052 attribute validation.
        let mut linux_row = row.clone();
        linux_row["arch"] = serde_json::json!("x86_64");
        linux_row["os"] = serde_json::json!("linux");
        let error = resolve_foreign_declaration(
            &package, &linux_row, native::LINUX_X86_64, Some(state.path()),
        )
        .unwrap_err();
        assert!(
            error.message.contains("explicit C call ABI is available on macOS aarch64"),
            "{error}"
        );
    }
}
