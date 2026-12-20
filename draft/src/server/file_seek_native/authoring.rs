//! Prepare an ordinary named File.seek candidate without writing to the workspace.

use super::{derive, validation, NativeFileSeek, Result, SemanticFunction};
use crate::{changes, native, Package, Program, Server};
use llmlang_spg::{
    named_function_text::NamedFunctionText,
    unified_imports::{self, Import, ImportType},
    FunctionSignature,
};
use serde_json::Value;

#[derive(PartialEq, Eq)]
pub(super) struct PreparedSeek {
    pub candidate: SemanticFunction,
    signature: FunctionSignature,
    retained_import: Import,
}

/// Project the already resolved PutFunction prototype and braced source against the local graph.
pub(super) fn prepare(
    owner_name: &str,
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<PreparedSeek> {
    if owner_name != "stdlib"
        || !package.is_unified_profile()
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || target != native::LINUX_X86_64
    {
        return Err(validation(
            "File seek authoring requires its Linux x86-64 callable-effects owner",
        ));
    }
    let requirement = changes::pinned_package_requirement(package, "syscalls", "syscalls.lseek")?;
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let retained_import =
        unified_imports::resolve_import(&imports, "syscalls", ImportType::NativePackage)
            .map_err(validation)?;
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if retained_import.version.is_none()
        || requirement.required_contract_hash != empty
        || provided != empty
    {
        return Err(validation(
            "File seek authoring requires its exact syscall import and rule-free contracts",
        ));
    }
    let (named, body) =
        NamedFunctionText::from_file_seek(source, signature, requirement).map_err(validation)?;
    let mut scratch = package.clone();
    let signature_hash = scratch
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let mut candidate = SemanticFunction::new(&signature_hash, body, provided, target.0, target.1)
        .map_err(validation)?;
    candidate.named_text = Some(named);
    candidate.validate().map_err(validation)?;
    Ok(PreparedSeek {
        candidate,
        signature: signature.clone(),
        retained_import: retained_import.clone(),
    })
}

impl PreparedSeek {
    /// Re-derive source and provider evidence against the candidate workspace overlay.
    pub(super) fn replay_selection(
        &self,
        server: &Server,
        owner: &Program,
    ) -> Result<NativeFileSeek> {
        let source = &self
            .candidate
            .named_text
            .as_ref()
            .ok_or_else(|| validation("missing prepared File seek named text"))?
            .text;
        let current = prepare(
            &owner.name,
            &owner.package(),
            &self.signature,
            source,
            &self.candidate.provided_contract_hash,
            (&self.candidate.arch, &self.candidate.os),
        )?;
        if current != *self {
            return Err(validation(
                "prepared File seek source or retained import changed before selection",
            ));
        }
        derive(server, owner, &self.candidate, &self.signature, source)
    }
}

/// Exercise the normal project inputs against the selected active packages and staged replay.
#[cfg(test)]
pub(super) fn check_fixture(
    server: &Server,
    owner: &Program,
    candidate: &SemanticFunction,
    signature: &FunctionSignature,
    source: &str,
) -> Result<()> {
    let package = owner.package();
    let provided = &candidate.provided_contract_hash;
    let prepared = prepare(
        &owner.name,
        &package,
        signature,
        source,
        provided,
        native::LINUX_X86_64,
    )?;
    assert_eq!(prepared.candidate.impl_hash, candidate.impl_hash);
    assert_eq!(prepared.candidate.canonical_body, candidate.canonical_body);
    let plan = prepared.replay_selection(server, owner)?;
    assert_eq!(
        plan.evidence["caller_impl_hash"],
        prepared.candidate.impl_hash
    );
    assert!(!owner.tables["functions"].contains_key(&prepared.candidate.impl_hash));

    for (owner_name, contract, target) in [
        ("client", provided.as_str(), native::LINUX_X86_64),
        ("stdlib", provided.as_str(), ("aarch64", "linux")),
        ("stdlib", provided.as_str(), ("x86_64", "windows")),
        ("stdlib", "", native::LINUX_X86_64),
    ] {
        assert!(prepare(owner_name, &package, signature, source, contract, target).is_err());
    }
    let changed_source = source.replace("lseek", "close");
    assert_ne!(changed_source, source);
    assert!(prepare(
        &owner.name,
        &package,
        signature,
        &changed_source,
        provided,
        native::LINUX_X86_64,
    )
    .is_err());

    let mut missing_prototype = package.clone();
    missing_prototype
        .tables
        .get_mut("interfaces")
        .expect("fixture interface table")
        .retain(|_, row| row["name"] != "syscalls.lseek");
    assert!(prepare(
        &owner.name,
        &missing_prototype,
        signature,
        source,
        provided,
        native::LINUX_X86_64,
    )
    .is_err());

    let mut stale = owner.clone();
    let row = stale
        .tables
        .get_mut("imports")
        .expect("fixture import table")
        .values_mut()
        .find(|row| row["library"] == "syscalls" && row["type"] == "native_package")
        .expect("exact fixture import");
    row["version"] = serde_json::json!("0f".repeat(32));
    assert!(prepared.replay_selection(server, &stale).is_err());
    super::staged::check_fixture(server, owner, &prepared.candidate, signature, source)
}
