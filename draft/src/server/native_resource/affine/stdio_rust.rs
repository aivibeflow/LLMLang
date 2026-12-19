//! Emit and compare the Rust fragment for checked Linux standard-stream acquisition.

use crate::{hash, native, native_constant, native_record, validation, Result};
use quote::{format_ident, ToTokens};
use serde::Deserialize;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Ident, ItemFn};

/// Check the assembled acquisition in its record owner and the real fcntl implementation.
pub(crate) fn check_assembled(file: &syn::File, implementation: &str,
    plan: &super::super::stdio_shape::NativeAcquisition,
) -> Result<()> {
    let record = plan.source["record_impl_hash"].as_str().ok_or_else(|| validation("missing acquisition record"))?;
    let resource = format_ident!("llmlang_resource_{}", record);
    let name = native::source_symbol(implementation);
    let fcntl = native::source_symbol(&plan.call.callee_impl_hash);
    let mut acquired = None;
    let mut wrapper = None;
    for item in &file.items {
        let (items, owns_resource) = match item {
            syn::Item::Mod(module) => {
                let Some((_, children)) = &module.content else { continue };
                (children.as_slice(), children.iter().any(|item| matches!(item,
                    syn::Item::Mod(module) if module.ident == resource)))
            }
            _ => (std::slice::from_ref(item), false),
        };
        for item in items {
            let syn::Item::Fn(function) = item else { continue };
            if function.sig.ident == name && (!owns_resource || acquired.replace(function).is_some()) {
                return Err(validation("native File acquisition has no unique record owner"));
            }
            if function.sig.ident == fcntl && wrapper.replace(function).is_some() {
                return Err(validation("native File acquisition emitted ambiguous fcntl"));
            }
        }
    }
    let mut acquired = acquired.ok_or_else(|| validation("missing assembled File acquisition"))?.clone();
    acquired.sig.ident = plan.item.sig.ident.clone();
    acquired.vis = plan.item.vis.clone();
    let wrapper = wrapper.ok_or_else(|| validation("missing assembled File fcntl"))?;
    if acquired.to_token_stream().to_string() != plan.item.to_token_stream().to_string()
        || check_fcntl_status(&wrapper.block, &plan.raw.callee_impl_hash)? != plan.checked_return_hash
    {
        return Err(validation("assembled File acquisition differs from the checked Rust and fcntl result"));
    }
    Ok(())
}

#[derive(Deserialize)]
struct Source {
    record_impl_hash: String,
    access_constant_hash: String,
    error_constant_hash: String,
    duplicate_operands: [u32; 3],
    requested_access: u32,
}

/// Compare the selected ordinary fcntl wrapper with its reviewed raw return channel.
pub(crate) fn check_fcntl_status(body: &Block, primitive: &str) -> Result<String> {
    llmlang_spg::check_hash(primitive).map_err(validation)?;
    let raw = format_ident!("llmlang_source_{}", primitive);
    let number = 72_u64;
    let padding = [0_u64; 3];
    let expected: Block = parse_quote!({
        core::result::Result::Ok(unsafe { #raw(#number as usize, fd as usize, cmd as usize,
            arg as usize, #(#padding as usize),*) })
    });
    let emitted = body.to_token_stream().to_string();
    if emitted != expected.into_token_stream().to_string() {
        return Err(validation("emitted fcntl must return the exact raw status through Ok"));
    }
    hash(&("llmlang-fcntl-rust-result/v1", native::LINUX_X86_64, primitive, emitted))
}

/// Build the Rust fragment and bind the independent syntax check to the ownership evidence.
pub(in crate::native_resource) fn comparison(request: &Value, provider: &Value, ownership: &Value) -> Result<Value> {
    let source: Source = serde_json::from_value(request["source"].clone())?;
    let fcntl = provider["fcntl"]["callee_impl_hash"].as_str().ok_or_else(|| validation("missing selected fcntl"))?;
    for pin in [source.record_impl_hash.as_str(), &source.access_constant_hash, &source.error_constant_hash, fcntl] {
        llmlang_spg::check_hash(pin).map_err(validation)?;
    }
    let [descriptor, duplicate, minimum] = source.duplicate_operands;
    let checked_return = provider["checked_return_hash"].as_str().ok_or_else(|| validation("missing checked fcntl return"))?;
    if descriptor > 2 || duplicate != 1030 || minimum != 3 || source.requested_access != u32::from(descriptor != 0)
        || ownership["status"] != "CHECKED_CONDITIONAL" || ownership["fcntl_query_hash"] != provider["query_hash"]
        || ownership["source_hash"] != request["source"]["source_hash"]
        || ownership["record_impl_hash"] != source.record_impl_hash
    {
        return Err(validation("stdio Rust lowering requires the exact source and ownership exits"));
    }
    let item = emit(&source, fcntl);
    check_item(&request["source"], fcntl, &item)?;
    let mut evidence = json!({
        "status": "CHECKED_RUST_COMPARISON", "source_hash": request["source"]["source_hash"],
        "ownership_query_hash": ownership["query_hash"], "fcntl_query_hash": provider["query_hash"],
        "fcntl_return_hash": checked_return, "rust_source": item.to_token_stream().to_string(),
    });
    evidence["query_hash"] = json!(hash(&("llmlang-stdio-rust-acquisition/v1", &evidence))?);
    Ok(evidence)
}

/// Generate a move-only File result using the ordinary private resource constructor and Drop.
fn emit(source: &Source, fcntl: &str) -> ItemFn {
    let descriptor = source.duplicate_operands[0];
    let name = format_ident!("checked_stdio_{}", descriptor);
    let call = native::source_symbol(fcntl);
    let record = native_record::symbol(&source.record_impl_hash);
    let access = native_constant::symbol(&source.access_constant_hash);
    let error = native_constant::symbol(&source.error_constant_hash);
    let variant = if source.requested_access == 0 { format_ident!("ReadOnly") } else { format_ident!("WriteOnly") };
    let wanted = i64::from(source.requested_access);
    let status: Ident = parse_quote!(status);
    let flags: Ident = parse_quote!(flags);
    let duplicate_error = llmlang_spg::canonical_ast::file_acquisition::errno_projection(&status, &error);
    let flags_error = llmlang_spg::canonical_ast::file_acquisition::errno_projection(&flags, &error);
    parse_quote! {
        pub(crate) fn #name() -> core::result::Result<core::result::Result<#record, #error>, LlmlangError> {
            let duplicate = #call(#descriptor, 1030u32, 3u64)?;
            let stream = match #record::__llmlang_resource_acquire(#access::#variant, duplicate as isize) {
                Ok(owner) => owner,
                Err(status) => return Ok(Err(#duplicate_error)),
            };
            let flags = #call(stream.__llmlang_resource_get() as u32, 3u32, 0u64)?;
            if flags < 0i64 { return Ok(Err(#flags_error)); }
            let mode = flags & 3i64;
            if flags & 0x200000i64 != 0i64 || (mode != #wanted && mode != 2i64) {
                return Ok(Err(#error::InvalidAccess));
            }
            Ok(Ok(stream))
        }
    }
}

/// Check the complete item against independently spelled call order, operands and terminal actions.
pub(crate) fn check_item(projection: &Value, fcntl: &str, item: &ItemFn) -> Result<()> {
    let source: Source = serde_json::from_value(projection.clone())?;
    let [descriptor, cmd, minimum] = source.duplicate_operands;
    let minimum = u64::from(minimum);
    let name = format_ident!("checked_stdio_{}", descriptor);
    let call = format_ident!("llmlang_source_{}", fcntl);
    let record = format_ident!("Record_{}", source.record_impl_hash);
    let access = format_ident!("Constant_{}", source.access_constant_hash);
    let error = format_ident!("Constant_{}", source.error_constant_hash);
    let wanted = i64::from(source.requested_access);
    let variant = if descriptor == 0 { format_ident!("ReadOnly") } else { format_ident!("WriteOnly") };
    let match_error = |name: Ident| quote::quote!(match #name {
        -9i64 => #error::InvalidAccess,
        -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
        -4i64 => #error::Interrupted,
        -28i64 | -122i64 => #error::StorageFull,
        -38i64 | -95i64 => #error::Unsupported,
        _ => #error::Other,
    });
    let duplicate_error = match_error(parse_quote!(status));
    let status_error = match_error(parse_quote!(flags));
    let expected: ItemFn = parse_quote! {
        pub(crate) fn #name() -> core::result::Result<core::result::Result<#record, #error>, LlmlangError> {
            let duplicate = #call(#descriptor, #cmd, #minimum)?;
            let stream = match #record::__llmlang_resource_acquire(#access::#variant, duplicate as isize) {
                Ok(owner) => owner,
                Err(status) => return Ok(Err(#duplicate_error)),
            };
            let flags = #call(stream.__llmlang_resource_get() as u32, 3u32, 0u64)?;
            if flags < 0i64 { return Ok(Err(#status_error)); }
            let mode = flags & 3i64;
            if flags & 0x200000i64 != 0i64 || (mode != #wanted && mode != 2i64) {
                return Ok(Err(#error::InvalidAccess));
            }
            Ok(Ok(stream))
        }
    };
    if item.to_token_stream().to_string() != expected.into_token_stream().to_string() {
        return Err(validation("emitted stdio acquisition differs from the checked Rust exit paths"));
    }
    Ok(())
}
