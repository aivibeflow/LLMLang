//! Check the assembled ordinary wrapper against the reviewed word projection.
use super::{
    native::{self, source_symbol, CallBindings},
    obligations::CallsByCaller,
    validation, Package, Result,
};
use crate::dependent_syscall::{resolved_scoped_call, Call, Operand};
use llmlang_spg::canonical_ast::{AstEnvelope, BodyType, BorrowRole, ScalarType};
use quote::{quote, ToTokens};
use std::collections::BTreeSet;
use syn::parse_quote;
use syn::{File, Item, ItemFn};

pub(super) fn unique<'a>(file: &'a File, id: &str) -> Result<&'a ItemFn> {
    let symbol = source_symbol(id);
    let mut found = None;
    for item in &file.items {
        let items = match item {
            Item::Mod(m) => m
                .content
                .as_ref()
                .map_or(&[][..], |(_, items)| items.as_slice()),
            _ => std::slice::from_ref(item),
        };
        for item in items {
            if let Item::Fn(f) = item {
                if f.sig.ident == symbol && found.replace(f).is_some() {
                    return Err(validation("duplicate selected function emission"));
                }
            }
        }
    }
    found.ok_or_else(|| validation("missing selected function emission"))
}

/// Validate the selected ordinary calls on the final server build path,
/// after native lowering and before replacing transient graph obligations.
pub(super) fn check_output(
    package: &Package,
    bindings: &CallBindings,
    output: &native::Output,
) -> Result<()> {
    let mut parsed = None;
    for (id, calls) in &output.calls {
        if let Some(plan) = bindings.errno_adapters.get(id) {
            if calls != &plan.calls.iter().cloned().collect::<BTreeSet<_>>() {
                return Err(validation("changed assembled errno provider selection"));
            }
        }
        let Some(row) = package.tables["functions"].get(id) else {
            continue;
        };
        if llmlang_spg::canonical_ast::dependent_call::scoped_abi_reference(&row["canonical_body"])
            .is_none()
        {
            continue;
        }
        let file = match &parsed {
            Some(file) => file,
            None => parsed.insert(syn::parse_file(&output.source).map_err(validation)?),
        };
        check(file, package, id, bindings, &output.calls)?;
    }
    Ok(())
}
fn check(
    file: &File,
    package: &Package,
    id: &str,
    bindings: &CallBindings,
    calls: &CallsByCaller,
) -> Result<()> {
    let row = &package.tables["functions"][id];
    let ast: AstEnvelope = serde_json::from_value(row["canonical_body"].clone())?;
    let call = Call::from_ordinary(&ast)?;
    let edge = resolved_scoped_call(package, row, call.requirement, bindings)?;
    if calls.get(id) != Some(&BTreeSet::from([edge.clone()])) {
        return Err(validation(
            "assembled wrapper has a different primitive binding",
        ));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing wrapper parameters"))?;
    let names = parameters
        .iter()
        .map(|p| syn::parse_str::<syn::Ident>(p["name"].as_str().unwrap_or("")).map_err(validation))
        .collect::<Result<Vec<_>>>()?;
    compare(
        unique(file, id)?,
        &edge.callee_impl_hash,
        &names,
        &ast.body.parameters,
        call.arguments,
    )
}

// Derive declarations and call expressions from the reviewed parameter slots.
// Do not re-use the emitter's Rust types, expression tree or argument zip.
fn compare(
    item: &ItemFn,
    primitive: &str,
    names: &[syn::Ident],
    types: &[BodyType],
    operands: [Operand; 7],
) -> Result<()> {
    if names.len() != types.len() {
        return Err(validation("wrong wrapper arity"));
    }
    let mut params = Vec::new();
    for (name, ty) in names.iter().zip(types) {
        let ty = match ty {
            BodyType::Scalar(ScalarType::U16) => quote!(u16),
            BodyType::Scalar(ScalarType::U32) => quote!(u32),
            BodyType::Scalar(ScalarType::Usize | ScalarType::U64) => quote!(u64),
            BodyType::Scalar(ScalarType::I32) => quote!(i32),
            BodyType::Scalar(ScalarType::I64) => quote!(i64),
            BodyType::DependentBytes {
                role: BorrowRole::Shared,
                ..
            } => quote!(&[u8]),
            BodyType::DependentBytes {
                role: BorrowRole::Exclusive,
                ..
            } => quote!(&mut [u8]),
            BodyType::ScopedStatOutput => quote!(&mut [u64; 18]),
            BodyType::ScopedCString => quote!(&core::ffi::CStr),
            _ => return Err(validation("unsupported reviewed syscall slot")),
        };
        params.push(quote!(#name:#ty));
    }
    let slot = |n: u8| {
        names
            .get(usize::from(n))
            .ok_or_else(|| validation("unknown syscall slot"))
    };
    let mut guards = Vec::new();
    let mut words = Vec::new();
    for operand in operands {
        use Operand::*;
        words.push(match operand {
            Literal { value } => {
                let n = u64::from(value);
                quote!(#n as usize)
            }
            Unsigned { parameter, .. } | SignedI64 { parameter } => {
                let v = slot(parameter)?;
                quote!(#v as usize)
            }
            SignedI32 { parameter } => {
                let v = slot(parameter)?;
                quote!(#v as isize as usize)
            }
            StatOutputAddress { parameter } => {
                let v = slot(parameter)?;
                quote!(#v.as_mut_ptr().cast::<u8>() as usize)
            }
            CStringAddress { parameter } => {
                let v = slot(parameter)?;
                quote!(#v.as_ptr() as usize)
            }
            BufferAddress {
                parameter,
                extent_parameter,
                writable,
            } => {
                let v = slot(parameter)?;
                let count = slot(extent_parameter)?;
                guards.push(quote!(assert!(#count<=#v.len() as u64);));
                if writable {
                    quote!(#v.as_mut_ptr() as usize)
                } else {
                    quote!(#v.as_ptr() as usize)
                }
            }
        });
    }
    let raw = source_symbol(primitive);
    let name = &item.sig.ident;
    let expected: ItemFn = parse_quote!(fn #name(#(#params),*)->core::result::Result<i64,LlmlangError>{
        #(#guards)*
        core::result::Result::Ok(unsafe{#raw(#(#words),*)})
    });
    if !item.attrs.is_empty()
        || item.sig.to_token_stream().to_string() != expected.sig.to_token_stream().to_string()
        || item.block.to_token_stream().to_string() != expected.block.to_token_stream().to_string()
    {
        return Err(validation(
            "changed assembled scoped syscall signature, guard or argument vector",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native::LINUX_X86_64, Server, StateStore};
    use serde_json::json;
    use std::{collections::BTreeMap, path::Path};
    #[test]
    fn current_io_declarations_guards_words_and_pins() -> Result<()> {
        let profiles =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/profiles/linux-framing");
        for store in [StateStore::File, StateStore::Sqlite] {
            let dir = crate::tests::private_state_directory();
            let mut server = Server::open_with_store(dir.path(), store)?;
            for name in ["builtin", "syscalls"] {
                server.call("import_package", json!({"path":profiles.join(name)}))?;
            }
            let (_, p) = server.active_unified("syscalls")?.unwrap();
            let mut package = server.validate(p)?;
            let output = server.native_output(p, &mut package, LINUX_X86_64)?;
            let unit = syn::parse_file(&output.source).map_err(validation)?;
            let mut seen = BTreeSet::new();
            for (name, export) in output.exports.as_object().unwrap() {
                let id = export
                    .as_str()
                    .unwrap()
                    .strip_prefix("llmlang_source_")
                    .unwrap();
                let members = crate::publication::verification_members(
                    &server,
                    p,
                    LINUX_X86_64,
                    &BTreeSet::from([id]),
                )?;
                let bindings = CallBindings {
                    package_links: members.links,
                    dependent_bindings: members.dependent_bindings,
                    ..Default::default()
                };
                let f = unique(&unit, id)?;
                let single: File = parse_quote!(#f);
                check(&single, &package, id, &bindings, &output.calls)?;
                let text = f.to_token_stream().to_string();
                let refuse = |before: &str, after: &str| {
                    let changed = text.replacen(before, after, 1);
                    assert_ne!(changed, text, "{name}: {before}");
                    let changed = syn::parse_file(&changed).unwrap();
                    assert!(
                        check(&changed, &package, id, &bindings, &output.calls).is_err(),
                        "{name}: {before}"
                    );
                };
                let role = name.strip_prefix("syscalls.").unwrap();
                seen.insert(role);
                match role {
                    "read" | "write" => {
                        refuse("count <=", "count <");
                        refuse("count as usize", "fd as usize");
                        refuse("count : u64", "count : u32");
                        if role == "read" {
                            refuse("as_mut_ptr", "as_ptr");
                            refuse(
                                "buf . as_mut_ptr () as usize , count as usize",
                                "count as usize , buf . as_mut_ptr () as usize",
                            );
                        } else {
                            refuse(
                                "buf . as_ptr () as usize , count as usize",
                                "count as usize , buf . as_ptr () as usize",
                            );
                        }
                    }
                    "openat" => refuse(
                        "dfd : i32 , path : & core :: ffi :: CStr , flags : i32",
                        "flags : i32 , path : & core :: ffi :: CStr , dfd : i32",
                    ),
                    "open" => refuse("flags as isize", "flags as u32"),
                    "close" => refuse("3u64", "4u64"),
                    "fcntl" => refuse("fd : u32 , cmd : u32", "cmd : u32 , fd : u32"),
                    "lseek" => {
                        refuse(
                            "fd : u32 , offset : i64 , whence : u32",
                            "whence : u32 , offset : i64 , fd : u32",
                        );
                        refuse("offset as usize", "offset as u32 as usize");
                    }
                    "stat" | "fstat" => {
                        refuse("u64 ; 18", "u64 ; 17");
                        refuse("as_mut_ptr", "as_ptr");
                    }
                    _ => panic!("{name}"),
                }
                refuse(
                    "0u64 as usize , 0u64 as usize",
                    "1u64 as usize , 0u64 as usize",
                );
                let mut edge = output.calls[id].first().unwrap().clone();
                refuse(&edge.callee_impl_hash, &"a".repeat(64));
                edge.required_contract_hash = "f".repeat(64);
                let stale = BTreeMap::from([(id.to_owned(), BTreeSet::from([edge]))]);
                assert!(check(&single, &package, id, &bindings, &stale).is_err());
                assert!(check(
                    &single,
                    &package,
                    id,
                    &CallBindings::default(),
                    &output.calls
                )
                .is_err());
            }
            assert_eq!(seen.len(), 9);
        }
        Ok(())
    }
}
