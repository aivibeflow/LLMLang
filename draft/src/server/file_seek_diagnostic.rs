//! Fail-closed comparison of the exact Linux File seek source and selected provider.

use crate::{
    dependent_syscall, hash, native, native_constant, native_record, native_resource::stdio_shape,
    obligations::{self, ResolvedCall}, publication, validation, Package, Program, Result, Server,
    ServerError,
};
use llmlang_spg::{
    canonical_ast::{file_seek, DirectCall, PackageCall},
    constant::Declaration,
    semantic_identity::SemanticFunction,
    structure::{receiver_type, CopyPolicy, MemberType, ReceiverMode, ResourceProfile},
    unified_imports::{Import, ImportType},
    FunctionSignature,
};
use quote::ToTokens;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const ARCHIVED_LSEEK: &str = "56adfcfbc610b734123b587eb3fb78282a89952f48e0f524e094be86da5e8263";
const SEEK_FROM: &str = "588c24721a1c1577df8dd71a2d227cbb0db45b07af1ed09f2e10cbd8f5f7c64a";
const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const LSEEK_SIGNATURE: &str = "(fd: U32, offset: I64, whence: U32) -> I64";

fn record_pin(signature: &Value) -> Option<&str> {
    let [file, from] = signature["parameters"].as_array()?.as_slice() else { return None };
    let (record, ReceiverMode::Exclusive) = receiver_type(&file["type"])? else { return None };
    (signature["safety"] == "safe" && signature.get("callable_kind").is_none()
        && signature.get("type_parameters").is_none() && file["name"] == "file" && from["name"] == "from"
        && from["type"] == json!({"constant_hash": SEEK_FROM})
        && signature["result"] == json!({"result": ["U64", {"constant_hash": IO_ERROR}]}))
        .then_some(record)
}

/// Identify only the archived seek prototype and its lseek source path.
pub(super) fn covers(signature: &Value, source: &str) -> bool {
    record_pin(signature).is_some() && source.contains("lseek")
}

fn checked_source(package: &Package, signature: &FunctionSignature, source: &str, contract: &str) -> Result<Value> {
    let record = record_pin(&signature.typed).ok_or_else(|| validation("File seek requires its exact borrowed File prototype"))?;
    let declaration = native_record::declaration(package, record)?;
    if declaration.name != "stdlib.File" || declaration.copy_policy != CopyPolicy::Forbidden
        || declaration.cleanup.as_deref() != Some("dispose")
        || !declaration.parents.is_empty()
        || !declaration.resource.is_some_and(|resource| resource.field == "fd" && resource.profile == ResourceProfile::LinuxFileDescriptor)
        || !declaration.fields.iter().any(|field| field.name == "fd"
            && matches!(&field.kind, MemberType::Scalar(scalar) if scalar == "I32"))
    {
        return Err(validation("File seek requires the selected noncopyable Linux descriptor record"));
    }
    let Declaration::Enum { variants, copy_policy: CopyPolicy::Copyable } = native_constant::declaration(package, SEEK_FROM)? else {
        return Err(validation("File seek requires the exact SeekFrom enumeration"));
    };
    let cases = [("Start", "U64"), ("Current", "I64"), ("End", "I64")];
    if variants.len() != cases.len()
        || !variants.iter().zip(cases).all(|(variant, (name, payload))|
            variant.name == name && variant.payload.as_slice() == [payload])
        || package.tables["constants"][SEEK_FROM]["name"] != "stdlib.SeekFrom"
        || package.tables["constants"].get(IO_ERROR).is_none_or(|row| row["name"] != "stdlib.IoError")
    {
        return Err(validation("File seek requires the archived SeekFrom and IoError declarations"));
    }
    let archive = file_seek::project(source, &DirectCall {
        impl_hash: ARCHIVED_LSEEK.into(), required_contract_hash: contract.into(),
    }).map_err(validation)?;
    let text = syn::parse_str::<syn::Block>(source).map_err(validation)?.into_token_stream().to_string();
    Ok(json!({
        "record_impl_hash": record, "receiver": "exclusive", "descriptor_field": "fd",
        "seek_from": SEEK_FROM, "io_error": IO_ERROR,
        "signature": &signature.typed,
        "source_hash": hash(&("llmlang-file-seek-source/v1", &package.manifest, &signature.typed, text))?,
        "archive_body_hash": llmlang_spg::semantic_identity::body_hash(&archive).map_err(validation)?,
        "origins": archive["body"]["origins"], "operands": archive["body"]["operands"],
        "result": archive["body"]["result"], "errno": archive["body"]["errno"],
        "otherwise": archive["body"]["otherwise"],
    }))
}

/// Check the exact source and retain its proposal without constructing a function row.
pub(super) fn refusal(
    package: &Package, signature: &FunctionSignature, source: &str, provided: &str,
    target: native::Target<'_>, requirement: PackageCall, import: Import,
) -> Result<ServerError> {
    let empty = crate::changes::contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty())?;
    if target != native::LINUX_X86_64 || import.library != "syscalls" || import.kind != ImportType::NativePackage
        || import.version.is_none() || requirement.package_slot != import.library
        || requirement.qualified_interface != "syscalls.lseek"
        || provided != empty || requirement.required_contract_hash != empty
    {
        return Err(validation("File seek requires its Linux target, exact syscall import and rule-free contracts"));
    }
    requirement.validate().map_err(validation)?;
    llmlang_spg::resolve_function_signature(&package.manifest, &requirement.function_signature_hash, LSEEK_SIGNATURE)
        .map_err(validation)?;
    let source = checked_source(package, signature, source, provided)?;
    Ok(validation("File seek requires checked caller lowering and ownership evidence")
        .with_verification(json!({"file_seek": {
            "status": "REQUIRES_PROVIDER_AND_CALLER_CHECKS", "target": target,
            "provided_contract_hash": provided, "source": source,
            "required_lseek": requirement, "retained_import": import,
        }})))
}

/// Attach the exact provider replay while preserving the authoring refusal.
pub(super) fn with_provider(server: &Server, caller: &Program, mut error: ServerError) -> ServerError {
    let Some(report) = error.verification.as_deref_mut().and_then(|value| value.get_mut("file_seek")) else { return error };
    match provider(server, caller, report) {
        Ok(evidence) => {
            report["status"] = json!("REQUIRES_CHECKED_NATIVE_CALLER");
            report["provider"] = evidence;
            report["remaining"] = json!({
                "kind": "linked_caller_source_ownership_correspondence",
                "requires": ["checked emitted caller", "same exclusive receiver and descriptor preserved on all returning paths",
                             "zero calls for oversized Start and one exact lseek call on other paths",
                             "unchanged ordered negative-result mapping and nonnegative conversion"],
            });
        }
        Err(reason) => report["provider"] = json!({"status": "REJECTED", "code": reason.code, "message": reason.message}),
    }
    error
}

fn provider(server: &Server, caller: &Program, request: &Value) -> Result<Value> {
    let requirement: PackageCall = serde_json::from_value(request["required_lseek"].clone())?;
    let import: Import = serde_json::from_value(request["retained_import"].clone())?;
    if caller.name != "stdlib" || request["target"] != json!(native::LINUX_X86_64)
        || import.library != requirement.package_slot || import.kind != ImportType::NativePackage
        || requirement.qualified_interface != "syscalls.lseek" || import.version.is_none()
    {
        return Err(validation("File seek requires its exact Linux owner and retained syscall import"));
    }
    let mut pins = crate::unified_resolution::RequiredPins::default();
    pins.path.push(caller.name.clone());
    let Some((_, selected_provider)) = pins.select(server, caller, &import)? else {
        return Err(pins.missing.unwrap_or_else(|| validation("missing selected lseek publication")));
    };
    let target = native::LINUX_X86_64;
    let selected = publication::select_package_binding(selected_provider, &requirement, "syscalls.lseek", target)?;
    let implementation = selected.implementation_hash;
    let inputs = selected_provider.publication_inputs()?;
    let binding = selected.resolved_dependent_binding(target, &inputs)?;
    let row = selected_provider.tables["functions"].get(implementation)
        .ok_or_else(|| validation("missing selected lseek implementation"))?;
    let raw_requirement = dependent_syscall::scoped_requirement(&row["canonical_body"])?
        .ok_or_else(|| validation("selected lseek has no ordinary scoped ABI"))?;
    let members = publication::verification_members(server, selected_provider, target, &BTreeSet::from([implementation]))?;
    let linked = server.combined_package(selected_provider)?;
    let bindings = native::CallBindings { package_links: members.links, dependent_bindings: members.dependent_bindings, ..Default::default() };
    let raw = dependent_syscall::resolved_scoped_call(&linked, row, raw_requirement, &bindings)?;
    let (wrapper, lowered_calls) = native::dependent_tail::lower(&linked, row, &bindings, target)?;
    let raw_symbol = native::source_symbol(&raw.callee_impl_hash);
    let expected: syn::Block = syn::parse_quote!({
        core::result::Result::Ok(unsafe { #raw_symbol(8u64 as usize, fd as usize, offset as usize,
            whence as usize, 0u64 as usize, 0u64 as usize, 0u64 as usize) })
    });
    let wrapper = wrapper.into_token_stream().to_string();
    if lowered_calls != BTreeSet::from([raw.clone()]) || wrapper != expected.into_token_stream().to_string() {
        return Err(validation("selected lseek emits a different primitive call or signed offset word"));
    }
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let proof = dependent_syscall::ordinary_review(&linked, &function, &raw)?
        .filter(|evidence| evidence["status"] == "CONDITIONAL" && evidence["conditional_seek"]["rule"]["syscall"] == "lseek")
        .ok_or_else(|| validation("File seek requires the reviewed conditional lseek premise"))?;
    let (_, obligation) = obligations::compatibility_row(&selected_provider.manifest, implementation,
        &function.provided_contract_hash, &raw.required_contract_hash, &raw)?;
    let mut stored = selected_provider.tables["verification_obligations"].values().filter(|row|
        row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation);
    if stored.next() != Some(&obligation) || stored.next().is_some() {
        return Err(validation("selected lseek differs from its stored raw primitive obligation"));
    }

    let local = caller.package();
    let catalog = Server::native_catalog(caller)?;
    let (_, cleanup) = catalog.get("stdlib.File.dispose").ok_or_else(|| validation("missing selected File cleanup"))?
        .select(target, &local.tables["functions"])?;
    let cleanup_row = &local.tables["functions"][cleanup];
    let Some((checked_cleanup, Some(release))) = stdio_shape::replay_staged(server, caller, &local, cleanup, cleanup_row)? else {
        return Err(validation("File seek requires its selected File layout and cleanup"));
    };
    stdio_shape::check_staged_obligation(&local, cleanup, &checked_cleanup)?;
    if request["source"]["record_impl_hash"] != release.layout.declaration_hash()
        || checked_cleanup["retained_import"] != request["retained_import"] || release.raw != raw
    {
        return Err(validation("File seek differs from its selected File and syscall closure"));
    }
    let call = ResolvedCall { callee_impl_hash: implementation.into(),
        required_contract_hash: requirement.required_contract_hash, binding: Some(binding) };
    let layout = json!({"declaration_hash": release.layout.declaration_hash(), "layout_hash": release.layout.layout_hash(),
                        "cleanup_implementation": cleanup, "selected_cleanup": checked_cleanup["selected_cleanup"]});
    Ok(json!({
        "status": "CHECKED_CONDITIONAL_PROVIDER", "lseek": call, "primitive": raw,
        "publication_inputs": inputs, "primitive_obligation": obligation, "premise": proof, "file": layout,
        "provider_lowering_hash": hash(&("llmlang-file-seek-checked-provider-emission/v1", &raw, &wrapper))?,
        "caller_compatibility": {"status": "PENDING_SOURCE_TO_NATIVE_CORRESPONDENCE",
            "query_hash": hash(&("llmlang-file-seek-caller-comparison/v1", request, &layout, &call, &raw, &obligation, &proof))?},
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_seek_diagnostic_checks_exact_source_without_admitting_it() -> Result<()> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
        let package = llmlang_spg::load(&path, crate::VERSIONS, llmlang_spg::LoadOptions::default()).map_err(validation)?;
        let row = &package.tables["functions"]["c729fde85a2014c8083955aa860635cf91685dfdb42578f348a30796bae0e174"];
        let signature = package.function_signature(row).map_err(validation)?;
        let contract = row["provided_contract_hash"].as_str().unwrap();
        let source = row["canonical_body"].as_str().unwrap();
        assert!(covers(&signature.typed, source));
        let checked = checked_source(&package, &signature, source, contract)?;
        assert_eq!(checked["receiver"], "exclusive");
        assert_eq!(checked["origins"][0]["maximum"], i64::MAX);
        assert_eq!(checked["origins"][1]["word"], 1);
        assert_eq!(checked["origins"][2]["word"], 2);
        assert_eq!(checked["errno"][1], json!({"values": [-29], "variant": "Unsupported"}));
        assert_eq!(checked["otherwise"], "Other");
        for (original, replacement) in [
            ("offset > 9223372036854775807u64", "offset >= 9223372036854775807u64"),
            ("(offset , 1u32)", "(offset , 2u32)"),
            ("as U32 , offset , origin", "as U32 , origin , offset"),
            ("- 29i64", "- 28i64"),
            ("Ok (position as U64)", "Ok (0u64)"),
        ] {
            let changed = source.replace(original, replacement);
            assert_ne!(source, changed);
            assert!(checked_source(&package, &signature, &changed, contract).is_err(), "accepted {replacement}");
        }
        let packet: Value = serde_json::from_str(include_str!("../../reports/implementation-073-075-linux-lseek-review.json"))?;
        let reference = PackageCall {
            package_slot: "syscalls".into(), qualified_interface: "syscalls.lseek".into(),
            required_interface_hash: packet["wrapper"]["interface_hash"].as_str().unwrap().into(),
            required_contract_hash: contract.into(),
            function_signature_hash: packet["wrapper"]["signature_hash"].as_str().unwrap().into(),
        };
        let import = Import { library: "syscalls".into(), kind: ImportType::NativePackage, version: Some("a1".repeat(32)) };
        let err = refusal(&package, &signature, source, contract, native::LINUX_X86_64, reference, import)?;
        let report = &err.verification.as_deref().unwrap()["file_seek"];
        assert_eq!(report["status"], "REQUIRES_PROVIDER_AND_CALLER_CHECKS");
        assert_eq!(report["source"], checked);
        assert!(report.get("caller_impl_hash").is_none());
        Ok(())
    }
}
