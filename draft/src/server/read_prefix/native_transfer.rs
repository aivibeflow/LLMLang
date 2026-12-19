//! Compare Linux File transfer lowering against the checked source and selected wrapper.

use crate::{hash, native, native_constant, native_record, obligations::ResolvedCall, validation, Result};
use llmlang_spg::canonical_ast::file_transfer::{FileTransfer, Mode};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Ident, ItemFn};

/// Recheck the actual caller in its File owner and the actual syscall wrapper in the output.
pub(crate) fn check_assembled(
    file: &syn::File,
    implementation: &str,
    operation: &FileTransfer,
    plan: &super::NativeFileTransfer,
) -> Result<()> {
    let resource = quote::format_ident!("llmlang_resource_{}", operation.record_impl_hash);
    let name = native::source_symbol(implementation);
    let provider = native::source_symbol(&plan.call.callee_impl_hash);
    let mut read = None;
    let mut wrapper = None;
    for item in &file.items {
        let (items, owns_resource) = match item {
            syn::Item::Mod(module) => {
                let Some((_, children)) = &module.content else {
                    continue;
                };
                (
                    children.as_slice(),
                    children
                        .iter()
                        .any(|item| matches!(item, syn::Item::Mod(module) if module.ident == resource)),
                )
            }
            _ => (std::slice::from_ref(item), false),
        };
        for item in items {
            let syn::Item::Fn(function) = item else { continue };
            if function.sig.ident == name && (!owns_resource || read.replace(function).is_some()) {
                return Err(validation("native File transfer has no unique record owner"));
            }
            if function.sig.ident == provider && wrapper.replace(function).is_some() {
                return Err(validation("native File transfer emitted ambiguous syscall wrapper"));
            }
        }
    }
    let mut read = read
        .ok_or_else(|| validation("missing assembled File transfer"))?
        .clone();
    read.sig.ident = plan.item.sig.ident.clone();
    read.vis = plan.item.vis.clone();
    check_item(operation, &plan.call.callee_impl_hash, &read)?;
    let wrapper = wrapper.ok_or_else(|| validation("missing assembled transfer syscall wrapper"))?;
    if plan.native["wrapper_hash"]
        != check_wrapper(operation.mode(), &wrapper.block, &plan.primitive.callee_impl_hash)?
    {
        return Err(validation(
            "assembled File transfer changed the selected syscall wrapper",
        ));
    }
    Ok(())
}

/// Compile a checked transfer operation and bind the exact Rust blocks to the source query.
pub(super) fn comparison(
    read: &FileTransfer,
    call: &ResolvedCall,
    primitive: &ResolvedCall,
    wrapper: &Block,
    source: &Value,
) -> Result<(Value, ItemFn)> {
    let wrapper_hash = check_wrapper(read.mode(), wrapper, &primitive.callee_impl_hash)?;
    let item = emit(read, &call.callee_impl_hash)?;
    check_item(read, &call.callee_impl_hash, &item)?;
    let mut evidence = json!({"status": "CHECKED_RUST_COMPARISON", "source_query_hash": source["query_hash"],
        "caller_impl_hash": source["caller_impl_hash"], "provider_impl_hash": call.callee_impl_hash,
        "wrapper_hash": wrapper_hash, "rust_source": item.to_token_stream().to_string()});
    let domain = match read.mode() {
        Mode::Read => "llmlang-file-read-rust/v1",
        Mode::Write => "llmlang-file-write-rust/v1",
    };
    evidence["query_hash"] = json!(hash(&(domain, call, primitive, &evidence))?);
    Ok((evidence, item))
}

/// Require the bounds guard, exclusive buffer address, ordered ABI words and exact raw result.
pub(crate) fn check_wrapper(mode: Mode, body: &Block, primitive: &str) -> Result<String> {
    llmlang_spg::check_hash(primitive).map_err(validation)?;
    let raw = native::source_symbol(primitive);
    let zero = 0_u64;
    let (number, pointer) = match mode {
        Mode::Read => (0_u64, quote!(buf.as_mut_ptr())),
        Mode::Write => (1_u64, quote!(buf.as_ptr())),
    };
    let expected: Block = parse_quote!({
        assert!(count <= buf.len() as u64);
        core::result::Result::Ok(unsafe { #raw(#number as usize, fd as usize, #pointer as usize,
            count as usize, #zero as usize, #zero as usize, #zero as usize) })
    });
    same_tokens(
        body,
        &expected,
        "emitted transfer syscall differs from the checked buffer and result channel",
    )?;
    let domain = match mode {
        Mode::Read => "llmlang-read-rust-result/v1",
        Mode::Write => "llmlang-write-rust-result/v1",
    };
    hash(&(
        domain,
        native::LINUX_X86_64,
        primitive,
        body.to_token_stream().to_string(),
    ))
}

/// Lower the typed transfer using the live borrowed File and the checked slice access mode.
fn emit(read: &FileTransfer, implementation: &str) -> Result<ItemFn> {
    let record = native_record::symbol(&read.record_impl_hash);
    let access = native_constant::symbol(&read.access_constant_hash);
    let error = native_constant::symbol(&read.error_constant_hash);
    let call = native::source_symbol(implementation);
    let arms = read
        .errno
        .iter()
        .map(|arm| {
            let variant: Ident = syn::parse_str(&arm.variant).map_err(validation)?;
            let values = &arm.values;
            Ok(quote!(#(#values)|* => #error::#variant,))
        })
        .collect::<Result<Vec<_>>>()?;
    let fallback: Ident = syn::parse_str(&read.otherwise).map_err(validation)?;
    let (name, buffer, view, denial, output, empty, zero, success): (Ident, Ident, _, Ident, _, _, _, _) =
        if let Some(outcome) = &read.outcome_constant_hash {
            let outcome = native_constant::symbol(outcome);
            (
                parse_quote!(checked_file_read),
                parse_quote!(dst),
                quote!(&mut [u8]),
                parse_quote!(WriteOnly),
                quote!(#outcome),
                quote!(Ok(#outcome::EmptyRequest)),
                quote!(Ok(#outcome::Eof)),
                quote!(#outcome::Bytes(result as u64)),
            )
        } else {
            (
                parse_quote!(checked_file_write),
                parse_quote!(src),
                quote!(&[u8]),
                parse_quote!(ReadOnly),
                quote!(u64),
                quote!(Ok(0u64)),
                quote!(Err(#error::WriteZero)),
                quote!(result as u64),
            )
        };
    Ok(parse_quote! {
        pub(crate) fn #name(file: &mut #record, #buffer: #view)
            -> core::result::Result<core::result::Result<#output, #error>, LlmlangError>
        {
            let count = #buffer.len() as u64;
            if count == 0 { return Ok(#empty); }
            if file.access == #access::#denial { return Ok(Err(#error::InvalidAccess)); }
            let result = #call(file.__llmlang_resource_get() as u32, #buffer, count)?;
            if result < 0i64 { return Ok(Err(match result { #(#arms)* _ => #error::#fallback, })); }
            if result == 0i64 { return Ok(#zero); }
            Ok(Ok(#success))
        }
    })
}

/// Independently compare the complete emitted signature, order, operands and result mapping.
pub(crate) fn check_item(read: &FileTransfer, implementation: &str, item: &ItemFn) -> Result<()> {
    let error = native_constant::symbol(&read.error_constant_hash);
    let arms = read
        .errno
        .iter()
        .map(|arm| {
            let pattern = arm
                .values
                .iter()
                .map(|value| format!("{value}i64"))
                .collect::<Vec<_>>()
                .join(" | ");
            format!("{pattern} => {error}::{},", arm.variant)
        })
        .collect::<Vec<_>>()
        .join(" ");
    let (name, buffer, view, access, output, empty, zero, success) = match &read.outcome_constant_hash {
        Some(outcome) => {
            let outcome = format!("Constant_{outcome}");
            (
                "checked_file_read",
                "dst",
                "&mut [u8]",
                "WriteOnly",
                outcome.clone(),
                format!("Ok({outcome}::EmptyRequest)"),
                format!("Ok({outcome}::Eof)"),
                format!("{outcome}::Bytes(result as u64)"),
            )
        }
        None => (
            "checked_file_write",
            "src",
            "&[u8]",
            "ReadOnly",
            "u64".into(),
            "Ok(0u64)".into(),
            format!("Err({error}::WriteZero)"),
            "result as u64".into(),
        ),
    };
    let expected: ItemFn = syn::parse_str(&format!(r#"
        pub(crate) fn {name}(file: &mut Record_{record}, {buffer}: {view})
            -> core::result::Result<core::result::Result<{output}, {error}>, LlmlangError>
        {{
            let count = {buffer}.len() as u64;
            if count == 0 {{ return Ok({empty}); }}
            if file.access == Constant_{access_pin}::{access} {{ return Ok(Err({error}::InvalidAccess)); }}
            let result = llmlang_source_{implementation}(file.__llmlang_resource_get() as u32, {buffer}, count)?;
            if result < 0i64 {{ return Ok(Err(match result {{ {arms} _ => {error}::{fallback}, }})); }}
            if result == 0i64 {{ return Ok({zero}); }}
            Ok(Ok({success}))
        }}
    "#, record = read.record_impl_hash, access_pin = read.access_constant_hash, fallback = read.otherwise)).map_err(validation)?;
    same_tokens(
        item,
        &expected,
        "emitted File transfer differs from its checked Rust translation",
    )
}

/// Compare parsed Rust tokens independent of whitespace in the emitted artifact.
fn same_tokens(actual: &impl ToTokens, expected: &impl ToTokens, message: &str) -> Result<()> {
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(message));
    }
    Ok(())
}
