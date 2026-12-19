//! Compare the canonical File release with its checked Rust call path.

use crate::{hash, native, native_record, obligations::ResolvedCall, validation, Result};
use llmlang_spg::{canonical_ast::file_release::FileRelease, semantic_identity::SemanticFunction};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, ImplItemFn, ItemFn};

/// Check that the selected Linux close wrapper can return only an I64 ABI status inside Ok.
pub(crate) fn check_close_status(body: &Block, primitive: &str) -> Result<String> {
    llmlang_spg::check_hash(primitive).map_err(validation)?;
    let raw = format_ident!("llmlang_source_{}", primitive);
    let number = 3_u64;
    let padding = [0_u64; 5];
    let expected: Block = parse_quote!({
        core::result::Result::Ok(unsafe { #raw(#number as usize, fd as usize, #(#padding as usize),*) })
    });
    let emitted = body.to_token_stream().to_string();
    if emitted != expected.into_token_stream().to_string() {
        return Err(validation("emitted close must return the exact raw status through Ok"));
    }
    hash(&("llmlang-close-rust-result/v1", native::LINUX_X86_64, primitive, emitted))
}

/// Emit and check the release helper and exact call site for the diagnostic.
pub(crate) fn comparison(
    candidate: &SemanticFunction, operation: &FileRelease, edge: &ResolvedCall, ownership: &Value,
) -> Result<Value> {
    let field = native_record::field_ident(&operation.field)?;
    let helper = native_record::checked_resource_release_method(&field);
    let record = native_record::symbol(&operation.record_impl_hash);
    let caller = native::source_symbol(&candidate.impl_hash);
    let body = call_body(&syn::parse_quote!(owner), edge);
    let emitted = parse_quote! {
        pub(super) fn #caller(owner: &mut #record) -> core::result::Result<(), LlmlangError> #body
    };
    check(candidate, operation, edge, ownership, &helper, &emitted)
}

/// Emit the same checked call for explicit comparison and native destruction.
pub(crate) fn call_body(owner: &syn::Ident, edge: &ResolvedCall) -> Block {
    let close = native::source_symbol(&edge.callee_impl_hash);
    parse_quote!({ #owner.__llmlang_resource_release_checked(|fd| #close(fd as u32)) })
}

/// Check the complete pair of emitted items independently of their generators.
fn check(
    candidate: &SemanticFunction, operation: &FileRelease, edge: &ResolvedCall, ownership: &Value,
    helper: &ImplItemFn, caller: &ItemFn,
) -> Result<Value> {
    candidate.validate().map_err(validation)?;
    let reference = &operation.close;
    let binding = edge.binding.as_ref().ok_or_else(|| validation("missing checked close binding"))?;
    let provider_inputs_hash = binding.provider_inputs_hash.as_deref()
        .ok_or_else(|| validation("missing checked close publication inputs"))?;
    let ownership_query = ownership["query_hash"].as_str()
        .ok_or_else(|| validation("missing checked ownership query"))?;
    llmlang_spg::check_hash(&edge.callee_impl_hash).map_err(validation)?;
    llmlang_spg::check_hash(&binding.interface.version_hash).map_err(validation)?;
    llmlang_spg::check_hash(provider_inputs_hash).map_err(validation)?;
    llmlang_spg::check_hash(ownership_query).map_err(validation)?;
    if FileRelease::from_body(&candidate.canonical_body).map_err(validation)? != *operation
        || (candidate.arch.as_str(), candidate.os.as_str()) != native::LINUX_X86_64
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
        || edge.required_contract_hash != reference.required_contract_hash
        || binding.interface.required_contract_hash != reference.required_contract_hash
        || binding.interface.interface_hash != reference.required_interface_hash
        || binding.interface.name != reference.qualified_interface
        || ownership["status"] != "CHECKED_HELPER"
        || ownership["record_impl_hash"] != operation.record_impl_hash
        || ownership["field"] != operation.field
    {
        return Err(validation("checked File release requires the exact candidate, owner and provider"));
    }
    let field = native_record::field_ident(&operation.field)?;
    let record = format_ident!("Record_{}", operation.record_impl_hash);
    let caller_name = format_ident!("llmlang_source_{}", candidate.impl_hash);
    let provider = format_ident!("llmlang_source_{}", edge.callee_impl_hash);
    let expected_helper: ImplItemFn = parse_quote! {
        pub(super) fn __llmlang_resource_release_checked<E>(
            &mut self,
            release: impl FnOnce(i32) -> core::result::Result<i64, E>,
        ) -> core::result::Result<(), E> {
            let acquired = core::mem::replace(&mut self.#field, -1);
            if acquired == -1 { return core::result::Result::Ok(()); }
            let _ = release(acquired)?;
            core::result::Result::Ok(())
        }
    };
    let expected_caller: ItemFn = parse_quote! {
        pub(super) fn #caller_name(owner: &mut #record) -> core::result::Result<(), LlmlangError> {
            owner.__llmlang_resource_release_checked(|fd| #provider(fd as u32))
        }
    };
    let helper = helper.to_token_stream().to_string();
    let caller = caller.to_token_stream().to_string();
    if helper != expected_helper.into_token_stream().to_string()
        || caller != expected_caller.into_token_stream().to_string()
    {
        return Err(validation("checked File release differs from the exact take and close call"));
    }
    let mut evidence = json!({
        "status": "CHECKED_RUST_COMPARISON",
        "caller_impl_hash": candidate.impl_hash,
        "record_impl_hash": operation.record_impl_hash,
        "release": edge,
        "ownership_query_hash": ownership_query,
        "valid_slot": "-1 or a nonnegative I32 descriptor",
        "abi_result": "discard_i64",
        "checked_error": "propagate_after_consumption",
        "rust_source": {"helper": helper, "caller": caller},
    });
    evidence["query_hash"] = json!(hash(&("llmlang-file-cleanup-rust/v1", &evidence))?);
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obligations::ResolvedBinding;
    use llmlang_spg::{canonical_ast::PackageCall, semantic_identity::interface_hash, Manifest, Package};

    /// Reject changed emitted operands and failure handling under otherwise matching inputs.
    #[test]
    fn rejects_checked_release_mutations() -> Result<()> {
        let manifest = Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let signature = llmlang_spg::parse_function_signature(&manifest, "(fd: U32) -> I64").map_err(validation)?;
        let signature = Package::empty(manifest).stage_function_signature(&signature.typed).map_err(validation)?;
        let contract = "ab".repeat(32);
        let name = "syscalls.close";
        let interface = interface_hash(name, &contract, &signature).map_err(validation)?;
        let operation = FileRelease {
            record_impl_hash: "bc".repeat(32), field: "fd".into(),
            close: PackageCall {
                package_slot: "syscalls".into(), qualified_interface: name.into(),
                required_interface_hash: interface.clone(), required_contract_hash: contract.clone(),
                function_signature_hash: signature,
            },
        };
        let candidate = SemanticFunction::new(&"cd".repeat(32), operation.canonical_body().map_err(validation)?,
            &contract, "x86_64", "linux").map_err(validation)?;
        let edge = ResolvedCall {
            callee_impl_hash: "de".repeat(32), required_contract_hash: contract.clone(),
            binding: Some(ResolvedBinding {
                target_arch: "x86_64".into(), target_os: "linux".into(),
                binding_arch: "x86_64".into(), binding_os: "linux".into(),
                interface: native::InterfacePin {
                    name: name.into(), version_hash: "ef".repeat(32), interface_hash: interface,
                    required_contract_hash: contract,
                },
                provider_inputs_hash: Some("12".repeat(32)),
            }),
        };
        let field = native_record::field_ident(&operation.field)?;
        let ownership = super::super::release::check_emitted(
            &operation.record_impl_hash, &field, &native_record::resource_release_method(&field),
        )?;
        let evidence = comparison(&candidate, &operation, &edge, &ownership)?;
        let helper = evidence["rust_source"]["helper"].as_str().unwrap();
        let caller = evidence["rust_source"]["caller"].as_str().unwrap();
        let reject = |helper: &str, caller: &str| -> Result<()> {
            let outcome = check(&candidate, &operation, &edge, &ownership,
                &syn::parse_str(helper).map_err(validation)?, &syn::parse_str(caller).map_err(validation)?);
            assert!(outcome.unwrap_err().message.contains("exact take and close call"));
            Ok(())
        };
        reject(helper, &caller.replace(&edge.callee_impl_hash, &"ff".repeat(32)))?;
        reject(helper, &caller.replace("fd as u32", "0 as u32"))?;
        reject(&helper.replace("release (acquired) ?", "release (acquired)"), caller)?;
        let mut stale = edge;
        stale.binding.as_mut().unwrap().provider_inputs_hash = None;
        assert!(comparison(&candidate, &operation, &stale, &ownership).is_err());
        Ok(())
    }
}
