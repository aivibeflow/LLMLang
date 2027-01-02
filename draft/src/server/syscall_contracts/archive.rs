//! Server correspondence checks over the same authenticated packets as SPG replay.
use super::{validation, Result};
pub(super) use llmlang_spg::linux_review::archive::Catalogs;
use llmlang_spg::linux_review::archive::{self, Archive};
#[cfg(test)]
use {super::hash, serde_json::Value, std::path::Path};

pub(crate) fn archive() -> Result<&'static Archive> {
    archive::selected().map_err(validation)
}

#[test]
fn no_manifest_or_packet_can_approve_itself() -> Result<()> {
    use archive::load;
    let approved = archive()?;
    for digest in [
        "83cc4698bcb6d70cb5e9d2392e4235a07fbb275f1e264e82de9470f0ff0fcb04",
        "bbcd8f55db79a1bcfe9d238969f7ffac1be3c322f526218b94191713ef217de6",
    ] {
        assert!(!approved.permits_registry(digest));
    }
    let root = crate::tests::private_state_directory();
    let directory = root.path();
    let grant = std::env::var("LLMLANG_LINUX_APPROVAL_DIGEST").map_err(validation)?;
    let source = &llmlang_spg::linux_review::selected()
        .map_err(validation)?
        .evidence_directory;
    for name in [
        "approvals",
        "linux_transfer",
        "linux_lseek",
        "linux_scalars",
        "linux_metadata",
    ] {
        let file = format!("{name}.json");
        std::fs::copy(source.join(&file), directory.join(&file)).map_err(validation)?;
    }
    assert!(load(directory, &"ab".repeat(32)).is_err());
    load(directory, &grant).map_err(validation)?;
    let mut altered = approved.packets.lseek.clone();
    altered["status"] = serde_json::json!("approved-from-package");
    std::fs::write(
        directory.join("linux_lseek.json"),
        serde_json::to_vec(&altered)?,
    )
    .map_err(validation)?;
    assert!(load(directory, &grant).is_err());
    let mut index: Value = serde_json::from_slice(
        &std::fs::read(directory.join("approvals.json")).map_err(validation)?,
    )?;
    index["packets"]["lseek"] = serde_json::json!(hash(&altered)?);
    std::fs::write(
        directory.join("approvals.json"),
        serde_json::to_vec(&index)?,
    )
    .map_err(validation)?;
    assert!(load(directory, &grant).is_err());
    Ok(())
}

use llmlang_spg::canonical_ast::PackageCall;

/// The approved fact applies only to this exact seven-word operation. Rebind
/// the owner of its interface, leaving its ABI, role and contract unchanged.
pub(super) fn historical_reference() -> Result<PackageCall> {
    let packet = &archive()?.packets.lseek;
    let reference: PackageCall = serde_json::from_value(
        packet["wrapper"]["ordinary"]["canonical_ast"]["body"]["statements"][0]["value"]
            ["reference"]
            .clone(),
    )?;
    reference.validate().map_err(validation)?;
    if packet[crate::receipt_fields::PRIMITIVE]["signature_hash"] != reference.function_signature_hash
        || packet[crate::receipt_fields::PRIMITIVE]["signature"] != llmlang_spg::primitive::SYSCALL_I64_SIGNATURE
        || reference.required_contract_hash != llmlang_spg::canonical_ast::empty_length_contract()
        || reference.required_interface_hash
            != llmlang_spg::semantic_identity::interface_hash(
                &reference.qualified_interface,
                &reference.required_contract_hash,
                &reference.function_signature_hash,
            )
            .map_err(validation)?
    {
        return Err(validation("invalid archived primitive reference"));
    }
    Ok(reference)
}

pub(super) fn reference_for(owner: &str) -> Result<PackageCall> {
    let mut reference = historical_reference()?;
    let suffix = reference
        .qualified_interface
        .strip_prefix(&reference.package_slot)
        .filter(|suffix| suffix.starts_with('.'))
        .ok_or_else(|| validation("invalid archived primitive path"))?;
    reference.qualified_interface = format!("{owner}{suffix}");
    reference.package_slot = owner.to_owned();
    reference.required_interface_hash = llmlang_spg::semantic_identity::interface_hash(
        &reference.qualified_interface,
        &reference.required_contract_hash,
        &reference.function_signature_hash,
    )
    .map_err(validation)?;
    reference.validate().map_err(validation)?;
    Ok(reference)
}

#[test]
fn renamed_providers_replay_the_same_seek_fact_only_for_the_checked_abi() -> Result<()> {
    use llmlang_spg::{
        linux_review,
        named_function_text::NamedFunctionText,
        semantic_identity::{interface_hash, SemanticFunction},
    };

    let path = std::env::var_os("LLMLANG_LINUX_REVIEW").unwrap();
    let mut review = linux_review::load(Path::new(&path)).map_err(validation)?;
    review.descriptor.owner = "storage.handles".into();
    review.primitive.owner = "host.kernel".into();
    let packet = &archive()?.packets.lseek["wrapper"];
    let signature = packet["signature_hash"].as_str().unwrap();
    let contract = packet["provided_contract_hash"].as_str().unwrap();
    let mut call = PackageCall {
        package_slot: review.descriptor.owner.clone(),
        qualified_interface: review.interface("lseek").map_err(validation)?,
        required_interface_hash: interface_hash("storage.handles.lseek", contract, signature)
            .map_err(validation)?,
        required_contract_hash: contract.into(),
        function_signature_hash: signature.into(),
    };
    call.validate().map_err(validation)?;
    assert!(review.matches(&call, "lseek"));
    assert!(!review.matches(&call, "read"));
    call.package_slot = "unrelated".into();
    assert!(!review.matches(&call, "lseek"));

    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let prototype = llmlang_spg::resolve_function_signature(
        &manifest,
        signature,
        packet["signature"].as_str().unwrap(),
    )
    .map_err(validation)?;
    let reference = reference_for(&review.primitive.owner)?;
    let tail =
        syn::parse_str("{ host::kernel::syscall(8, fd, offset, whence) }").map_err(validation)?;
    let build =
        |reference| NamedFunctionText::from_ordinary_scoped_syscall(&tail, &prototype, reference);
    let (text, ast) = build(reference.clone()).map_err(validation)?;
    let live = SemanticFunction::from_projection(
        signature,
        serde_json::to_value(ast)?,
        contract,
        "x86_64",
        "linux",
        Some(text),
    )
    .map_err(validation)?;
    let expected = &packet["ordinary"]["impl_hash"];
    assert_ne!(expected, &serde_json::json!(live.impl_hash));
    assert_eq!(
        *expected,
        super::normalized_ordinary(&live, &review.primitive.owner)?.impl_hash
    );
    assert_ne!(
        *expected,
        super::normalized_ordinary(&live, "unrelated")?.impl_hash
    );
    for field in [
        "required_interface_hash",
        "required_contract_hash",
        "function_signature_hash",
    ] {
        let mut changed = serde_json::to_value(&reference)?;
        changed[field] = serde_json::json!("ab".repeat(32));
        assert!(build(serde_json::from_value(changed)?).is_err(), "{field}");
    }
    Ok(())
}
