//! Check the assembled scalar caller and selected wrapper together. Comparing
//! a block alone misses a parameter swap with unchanged references in the body.
use super::*;
use crate::scoped_emission::unique;
use quote::quote;
use syn::{File, ItemFn};

pub(super) fn check(plan: &Plan, caller: &ItemFn, file: &File) -> Result<()> {
    // Independent of the scoped ABI emitter. Each triple fixes the caller
    // slots, provider slots and all six LP64 words after the syscall number.
    let zero = quote!(0u64 as usize);
    let (input, params, words) = match plan.op {
        Op::Dup => (
            quote!(fd:I32),
            quote!(fildes:u32),
            quote!(32u64 as usize,fildes as usize,#zero,#zero,#zero,#zero,#zero),
        ),
        Op::Dup3 => (
            quote!(oldfd:I32,newfd:I32,flags:I32),
            quote!(oldfd:u32,newfd:u32,flags:i32),
            quote!(292u64 as usize,oldfd as usize,newfd as usize,flags as isize as usize,#zero,#zero,#zero),
        ),
        Op::Fchmod => (
            quote!(fd:I32,mode:u32),
            quote!(fd:u32,mode:u16),
            quote!(91u64 as usize,fd as usize,mode as usize,#zero,#zero,#zero,#zero),
        ),
        Op::Fsync => (
            quote!(fd:I32),
            quote!(fd:u32),
            quote!(74u64 as usize,fd as usize,#zero,#zero,#zero,#zero,#zero),
        ),
        Op::Ftruncate => (
            quote!(fd:I32,length:i64),
            quote!(fd:u32,length:i64),
            quote!(77u64 as usize,fd as usize,length as usize,#zero,#zero,#zero,#zero),
        ),
        Op::Close | Op::Seek => {
            let name = &caller.sig.ident;
            let expected: syn::Signature = if plan.op == Op::Close {
                parse_quote!(fn #name(fd:I32)->core::result::Result<I32,LlmlangError>)
            } else {
                parse_quote!(fn #name(fd:I32,offset:i64,whence:I32)->core::result::Result<i64,LlmlangError>)
            };
            if !caller.attrs.is_empty()
                || caller.sig.to_token_stream().to_string()
                    != expected.to_token_stream().to_string()
            {
                return Err(validation("changed descriptor errno declaration"));
            }
            return Ok(());
        }
        Op::Location | Op::Get | Op::Set => return Ok(()),
    };
    let [wrapper, _, _] = plan.calls.as_slice() else {
        return Err(validation("incomplete scalar errno selection"));
    };
    let review = &plan.proof["providers"][0];
    let rule = &review["conditional_scalar"]["rule"];
    let pin = rule["primitive_implementation_hash"]
        .as_str()
        .ok_or_else(|| validation("missing reviewed scalar primitive"))?;
    if review["ordinary_implementation_hash"] != wrapper.callee_impl_hash
        || rule["syscall"].as_str() != plan.op.syscall().and_then(|s| s.strip_prefix("syscalls."))
    {
        return Err(validation("changed scalar errno provider"));
    }
    let selected = unique(file, &wrapper.callee_impl_hash)?;
    let name = &caller.sig.ident;
    let symbol = &selected.sig.ident;
    let raw = native::source_symbol(pin);
    let signature: syn::Signature =
        parse_quote!(fn #name(#input)->core::result::Result<I32,LlmlangError>);
    let expected: ItemFn = parse_quote!(fn #symbol(#params)->core::result::Result<i64,LlmlangError>{
        core::result::Result::Ok(unsafe{ #raw(#words) })
    });
    if !caller.attrs.is_empty()
        || !selected.attrs.is_empty()
        || caller.sig.to_token_stream().to_string() != signature.to_token_stream().to_string()
        || selected.sig.to_token_stream().to_string() != expected.sig.to_token_stream().to_string()
        || selected.block.to_token_stream().to_string()
            != expected.block.to_token_stream().to_string()
    {
        return Err(validation(
            "changed scalar errno signature or syscall operands",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn selected_scalar_callers_bind_parameter_order_and_every_word() -> Result<()> {
        let profiles = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/profiles");
        let directory = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(directory.path(), crate::StateStore::File)?;
        for path in [
            "linux-framing/builtin",
            "linux-descriptors/syscalls",
            "linux-descriptors/libc",
        ] {
            server.call("import_package", json!({"path":profiles.join(path)}))?;
        }
        let (_, libc) = server.active_unified("libc")?.unwrap();
        let mut package = server.validate(libc)?;
        let output = server.native_output(libc, &mut package, TARGET)?;
        let unit = syn::parse_file(&output.source).map_err(validation)?;
        for op in [
            Op::Close,
            Op::Seek,
            Op::Dup,
            Op::Dup3,
            Op::Fsync,
            Op::Ftruncate,
            Op::Fchmod,
        ] {
            let id = output.exports[op.name()]
                .as_str()
                .unwrap()
                .strip_prefix("llmlang_source_")
                .unwrap();
            let row = &libc.tables["functions"][id];
            let plan = derive(&server, libc, id, row, true)?;
            assert_eq!(plan.op, op);
            plan.check_assembled(id, &unit)?;
            let caller = unique(&unit, id)?;
            let provider = unique(&unit, &plan.calls[0].callee_impl_hash)?;
            let caller_text = caller.to_token_stream().to_string();
            let provider_text = provider.to_token_stream().to_string();
            let mutate = |text: &str, old: &str, new: &str| -> ItemFn {
                let changed = text.replacen(old, new, 1);
                assert_ne!(changed, text, "{op:?}: {old}");
                syn::parse_str(&changed).unwrap()
            };
            let reject = |a: &ItemFn, b: &ItemFn| {
                let changed: File = parse_quote!(#a #b);
                assert!(plan.check_assembled(id, &changed).is_err(), "{op:?}");
            };
            if op == Op::Seek {
                reject(
                    &mutate(
                        &caller_text,
                        "fd : I32 , offset : i64 , whence : I32",
                        "whence : I32 , offset : i64 , fd : I32",
                    ),
                    provider,
                );
                reject(
                    &mutate(&caller_text, "Result < i64", "Result < I32"),
                    provider,
                );
                reject(
                    &mutate(
                        &caller_text,
                        "offset , whence as u32",
                        "0i64 , whence as u32",
                    ),
                    provider,
                );
                continue;
            }
            if op == Op::Close {
                reject(&mutate(&caller_text, "fd : I32", "fd : u32"), provider);
                reject(&mutate(&caller_text, "4095i64", "4094i64"), provider);
                continue;
            }
            // Keep both blocks byte-identical while changing the effective
            // binding of oldfd and newfd at one boundary at a time.
            if op == Op::Dup3 {
                reject(
                    &mutate(
                        &caller_text,
                        "oldfd : I32 , newfd : I32",
                        "newfd : I32 , oldfd : I32",
                    ),
                    provider,
                );
                reject(
                    caller,
                    &mutate(
                        &provider_text,
                        "oldfd : u32 , newfd : u32",
                        "newfd : u32 , oldfd : u32",
                    ),
                );
            }
            reject(&mutate(&caller_text, "4095i64", "4094i64"), provider);
            reject(
                &mutate(&caller_text, "Result < I32", "Result < i64"),
                provider,
            );
            reject(
                caller,
                &mutate(&provider_text, "0u64 as usize", "1u64 as usize"),
            );
            let (old, new) = match op {
                Op::Dup => ("32u64", "74u64"),
                Op::Dup3 => ("flags as isize", "flags as u32"),
                Op::Fsync => ("74u64", "32u64"),
                Op::Ftruncate => ("length as usize", "length as u32 as usize"),
                Op::Fchmod => ("mode as usize", "mode as u8 as usize"),
                _ => unreachable!(),
            };
            reject(caller, &mutate(&provider_text, old, new));
            assert!(plan.check_assembled(id, &parse_quote!(#caller)).is_err());
            assert!(plan
                .check_assembled(id, &parse_quote!(#caller #provider #provider))
                .is_err());
            let mut broken = libc.clone();
            let id_to_remove = plan.edges.keys().next().unwrap();
            broken
                .tables
                .get_mut("verification_obligations")
                .unwrap()
                .remove(id_to_remove);
            assert!(derive(&server, &broken, id, row, true).is_err());
        }
        Ok(())
    }
}
