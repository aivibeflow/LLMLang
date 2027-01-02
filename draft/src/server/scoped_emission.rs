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
    let names = parameter_names(&signature)?;
    compare(
        unique(file, id)?,
        &edge.callee_impl_hash,
        &names,
        &ast.body.parameters,
        call.arguments,
    )
}

fn parameter_names(signature: &llmlang_spg::FunctionSignature) -> Result<Vec<syn::Ident>> {
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing wrapper parameters"))?;
    parameters
        .iter()
        .map(|p| syn::parse_str::<syn::Ident>(p["name"].as_str().unwrap_or("")).map_err(validation))
        .collect::<Result<Vec<_>>>()
}

/// Check an intermediate wrapper before it is embedded in a caller's plan.
/// The caller has already resolved the exact primitive and its evidence.
#[cfg(test)]
pub(super) fn check_block(
    package: &Package,
    row: &serde_json::Value,
    role: &str,
    primitive: &str,
    block: &syn::Block,
) -> Result<()> {
    projection(package, row, role, primitive)?.check_block(block)
}

/// Keep the resolved slots and word projection together across assembly.
pub(super) struct Projection {
    names: Vec<syn::Ident>,
    types: Vec<BodyType>,
    operands: [Operand; 7],
    primitive: String,
}

impl Projection {
    /// Derive the operation identity from the same words used to check assembly.
    pub(super) fn number(&self) -> Result<u16> {
        match self.operands[0] {
            Operand::Literal { value } => Ok(value),
            _ => Err(validation("missing projected syscall number")),
        }
    }

    /// Attach the evidence to the very same byte range and access that
    /// the selected wrapper passes to the primitive. Result bounds remain
    /// a separate obligation at each caller.
    pub(super) fn check_transfer(
        &self,
        mode: llmlang_spg::canonical_ast::file_transfer::Mode,
        premise: &crate::dependent_syscall::OrdinaryTransfer,
    ) -> Result<()> {
        use crate::dependent_buffer_source::ForwardedFrame;
        let required = mode.descriptor_use();
        let loan = required.ordered_transfer_loan(&self.types, &self.operands).map_err(validation)?;
        let prefix = required.requires_returned_prefix();
        let writable = loan.access == llmlang_spg::ByteBufferAccess::Write;
        let frame = prefix.then_some(ForwardedFrame::PreserveReadSuffix {
            buffer_parameter: loan.parameter,
            count_parameter: loan.length_parameter,
        });
        if premise.requires_writable_buffer != writable
            || premise.buffer_parameter != loan.parameter
            || premise.count_parameter != loan.length_parameter
            || premise.successful_read_frame != frame
        {
            return Err(validation("transfer evidence differs from the projected loan or frame"));
        }
        Ok(())
    }

    pub(super) fn check_block(&self, block: &syn::Block) -> Result<()> {
        compare_block(block, &self.primitive, &self.names, self.operands)
    }

    /// Rebuild private wrapper parameters from the same resolved slots as the
    /// assembly check. Do not copy signature tokens from the emitted item.
    pub(super) fn parameters(&self) -> Result<Vec<proc_macro2::TokenStream>> {
        parameter_declarations(&self.names, &self.types)
    }

    /// Bind an existing result receipt to the actual primitive and the entire
    /// checked lowering, including the return channel and all padding words.
    pub(super) fn checked_result_hash(
        &self, domain: &str, primitive: &str, block: &syn::Block,
    ) -> Result<String> {
        llmlang_spg::check_hash(primitive).map_err(validation)?;
        if primitive != self.primitive {
            return Err(validation("different primitive in projected result"));
        }
        self.check_block(block)?;
        crate::hash(&(domain, native::LINUX_X86_64, primitive, block.to_token_stream().to_string()))
    }

    pub(super) fn check_item(&self, item: &ItemFn) -> Result<()> {
        compare(item, &self.primitive, &self.names, &self.types, self.operands)
    }
}

/// Require a single descriptor slot and a declared release transition.
/// The selected provider still needs a separate checked close effect.
pub(super) fn release_projection(
    package: &Package,
    row: &serde_json::Value,
    interface: &str,
    primitive: &str,
) -> Result<Projection> {
    use crate::dependent_syscall::Width;
    use llmlang_spg::canonical_ast::scoped_syscall::{self, Family, ResourcePolicy};
    let role = scoped_syscall::interface_role(interface, Family::Descriptor)
        .ok_or_else(|| validation("missing descriptor provider"))?;
    let plan = projection(package, row, role, primitive)?;
    let [Operand::Literal { value: number }, Operand::Unsigned {
        parameter: 0, width: Width::U32,
    }, tail @ ..] = &plan.operands else {
        return Err(validation("release requires an unsigned descriptor"));
    };
    if scoped_syscall::resource_policy(*number, role) != Some(ResourcePolicy::Release)
        || plan.types != [BodyType::Scalar(ScalarType::U32)]
        || tail.iter().any(|word| !matches!(word, Operand::Literal { value: 0 }))
    {
        return Err(validation("release has an incompatible descriptor policy or operands"));
    }
    Ok(plan)
}

pub(super) fn projection(
    package: &Package,
    row: &serde_json::Value,
    role: &str,
    primitive: &str,
) -> Result<Projection> {
    use llmlang_spg::canonical_ast::{dependent_call, scoped_syscall};
    let ast: AstEnvelope = serde_json::from_value(row["canonical_body"].clone())?;
    let call = Call::from_ordinary(&ast)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let prototype = dependent_call::scoped_abi_prototype(&signature).map_err(validation)?
        .ok_or_else(|| validation("missing scoped ABI prototype"))?;
    let Operand::Literal { value: number } = call.arguments[0] else {
        return Err(validation("missing scoped ABI number"));
    };
    if scoped_syscall::role(number) != Some(role)
        || prototype.parameters != ast.body.parameters
        || prototype.result != ScalarType::I64
        || ast.body.result != BodyType::Scalar(ScalarType::I64)
    {
        return Err(validation("wrong scoped ABI role or prototype"));
    }
    Ok(Projection {
        names: parameter_names(&signature)?,
        types: ast.body.parameters,
        operands: call.arguments,
        primitive: primitive.into(),
    })
}

// Derive declarations and call expressions from the reviewed parameter slots.
// Do not re-use the emitter's Rust types, expression tree or argument zip.
fn parameter_declarations(
    names: &[syn::Ident],
    types: &[BodyType],
) -> Result<Vec<proc_macro2::TokenStream>> {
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
            BodyType::ScopedStatOutput => {
                let length = native::fixed_output_address::StatWords::current().map_err(validation)?.length();
                quote!(&mut [u64; #length])
            }
            BodyType::ScopedCString => quote!(&core::ffi::CStr),
            _ => return Err(validation("unsupported reviewed syscall slot")),
        };
        params.push(quote!(#name:#ty));
    }
    Ok(params)
}

fn compare(
    item: &ItemFn,
    primitive: &str,
    names: &[syn::Ident],
    types: &[BodyType],
    operands: [Operand; 7],
) -> Result<()> {
    let params = parameter_declarations(names, types)?;
    let name = &item.sig.ident;
    let expected: syn::Signature = parse_quote!(fn #name(#(#params),*)->core::result::Result<i64,LlmlangError>);
    if !item.attrs.is_empty()
        || item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation("changed assembled scoped syscall signature"));
    }
    compare_block(&item.block, primitive, names, operands)
}

fn compare_block(
    block: &syn::Block,
    primitive: &str,
    names: &[syn::Ident],
    operands: [Operand; 7],
) -> Result<()> {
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
    let expected: syn::Block = parse_quote!({
        #(#guards)*
        core::result::Result::Ok(unsafe{#raw(#(#words),*)})
    });
    if block.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed assembled scoped syscall guard or argument vector"));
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
    fn intermediate_words_use_lexical_slots_and_exact_signed_extension() -> Result<()> {
        let pin = "a".repeat(64);
        let raw = source_symbol(&pin);
        let block = parse_quote!({
            core::result::Result::Ok(unsafe {
                #raw(721u64 as usize, base as isize as usize, key.as_ptr() as usize,
                     0u64 as usize, 0u64 as usize, 0u64 as usize, 0u64 as usize)
            })
        });
        let mut words = [Operand::Literal { value: 0 }; 7];
        words[0] = Operand::Literal { value: 721 };
        words[1] = Operand::SignedI32 { parameter: 1 };
        words[2] = Operand::CStringAddress { parameter: 0 };
        let slots = [parse_quote!(key), parse_quote!(base)];
        compare_block(&block, &pin, &slots, words)?;
        assert!(compare_block(&block, &pin, &slots[..1], words).is_err());
        words[1] = Operand::SignedI64 { parameter: 1 };
        assert!(compare_block(&block, &pin, &slots, words).is_err());
        Ok(())
    }

    #[test]
    fn transfer_projection_binds_extent_and_access_after_renaming() -> Result<()> {
        use crate::dependent_syscall::Width;
        let pin = "b".repeat(64);
        let raw = source_symbol(&pin);
        let mut words = [Operand::Literal { value: 0 }; 7];
        words[1] = Operand::Unsigned { parameter: 2, width: Width::U32 };
        words[2] = Operand::BufferAddress {
            parameter: 0, extent_parameter: 1, writable: true,
        };
        words[3] = Operand::Unsigned { parameter: 1, width: Width::USize };
        let slots = [parse_quote!(region), parse_quote!(limit), parse_quote!(handle)];
        let block: syn::Block = parse_quote!({
            assert!(limit <= region.len() as u64);
            core::result::Result::Ok(unsafe {
                #raw(0u64 as usize, handle as usize, region.as_mut_ptr() as usize,
                     limit as usize, 0u64 as usize, 0u64 as usize, 0u64 as usize)
            })
        });
        compare_block(&block, &pin, &slots, words)?;
        for (extent_parameter, writable) in [(2, true), (1, false)] {
            words[2] = Operand::BufferAddress { parameter: 0, extent_parameter, writable };
            assert!(compare_block(&block, &pin, &slots, words).is_err());
        }
        Ok(())
    }

    #[test]
    fn transfer_evidence_binds_the_complete_loan_and_success_frame() -> Result<()> {
        use crate::{dependent_buffer_source::ForwardedFrame::PreserveReadSuffix, dependent_syscall::Width};
        use llmlang_spg::canonical_ast::file_transfer::Mode;
        let mut plan = Projection {
            primitive: "b".repeat(64),
            names: vec![parse_quote!(channel), parse_quote!(area), parse_quote!(size)],
            types: vec![
                BodyType::Scalar(ScalarType::U32),
                BodyType::DependentBytes { extent_parameter: 2, role: BorrowRole::Exclusive },
                BodyType::Scalar(ScalarType::Usize),
            ],
            operands: [
                Operand::Literal { value: 0 },
                Operand::Unsigned { parameter: 0, width: Width::U32 },
                Operand::BufferAddress { parameter: 1, extent_parameter: 2, writable: true },
                Operand::Unsigned { parameter: 2, width: Width::USize },
                Operand::Literal { value: 0 }, Operand::Literal { value: 0 }, Operand::Literal { value: 0 },
            ],
        };
        let mut premise = crate::dependent_syscall::OrdinaryTransfer {
            buffer_parameter: 1, count_parameter: 2, requires_writable_buffer: true,
            result: serde_json::from_value(json!({"success_cap":4096,"errno_range":[-4095,-1]}))?,
            successful_read_frame: Some(PreserveReadSuffix { buffer_parameter: 1, count_parameter: 2 }),
        };
        plan.check_transfer(Mode::Read, &premise)?;
        assert!(plan.check_transfer(Mode::Write, &premise).is_err());
        for number in [1, 3, u16::MAX] {
            plan.operands[0] = Operand::Literal { value: number };
            assert!(plan.check_transfer(Mode::Read, &premise).is_err());
        }
        plan.operands[0] = Operand::Literal { value: 0 };
        let original = premise.successful_read_frame;
        for changed in [None, Some(PreserveReadSuffix { buffer_parameter: 1, count_parameter: 0 }),
                        Some(PreserveReadSuffix { buffer_parameter: 0, count_parameter: 2 })] {
            premise.successful_read_frame = changed;
            assert!(plan.check_transfer(Mode::Read, &premise).is_err());
        }
        premise.successful_read_frame = original;
        premise.requires_writable_buffer = false;
        assert!(plan.check_transfer(Mode::Read, &premise).is_err());
        premise.requires_writable_buffer = true;
        plan.operands[6] = Operand::Literal { value: 1 };
        assert!(plan.check_transfer(Mode::Read, &premise).is_err());
        plan.operands[6] = Operand::Literal { value: 0 };
        plan.operands.swap(2, 3);
        assert!(plan.check_transfer(Mode::Read, &premise).is_err());
        Ok(())
    }

    #[test]
    fn status_projection_binds_parameter_order_padding_and_return() -> Result<()> {
        use crate::dependent_syscall::Width;
        use Operand::{Literal, Unsigned};
        let primitive = "c".repeat(64);
        let raw = source_symbol(&primitive);
        let mut operands = [Literal { value: 0 }; 7];
        operands[0] = Literal { value: 811 };
        operands[1] = Unsigned { parameter: 0, width: Width::U32 };
        operands[2] = Unsigned { parameter: 1, width: Width::U32 };
        operands[3] = Unsigned { parameter: 2, width: Width::U64 };
        let plan = Projection {
            names: vec![parse_quote!(handle), parse_quote!(selector), parse_quote!(flags)],
            types: vec![ScalarType::U32, ScalarType::U32, ScalarType::U64]
                .into_iter().map(BodyType::Scalar).collect(),
            operands, primitive: primitive.clone(),
        };
        let item: ItemFn = parse_quote! {
            fn operation(handle: u32, selector: u32, flags: u64) -> core::result::Result<i64, LlmlangError> {
                core::result::Result::Ok(unsafe {
                    #raw(811u64 as usize, handle as usize, selector as usize, flags as usize,
                         0u64 as usize, 0u64 as usize, 0u64 as usize)
                })
            }
        };
        plan.check_item(&item)?;
        let digest = plan.checked_result_hash("test", &primitive, &item.block)?;
        assert_eq!(digest, crate::hash(&("test", LINUX_X86_64, &primitive, item.block.to_token_stream().to_string()))?);
        assert!(plan.checked_result_hash("test", &"d".repeat(64), &item.block).is_err());
        let text = item.to_token_stream().to_string();
        for (from, to) in [
            ("handle : u32 , selector : u32", "selector : u32 , handle : u32"),
            ("handle as usize , selector as usize", "selector as usize , handle as usize"),
            ("811u64", "812u64"), ("0u64", "1u64"), ("Result :: Ok", "Result :: Err"),
        ] {
            let changed = text.replacen(from, to, 1);
            assert_ne!(changed, text);
            let altered: ItemFn = syn::parse_str(&changed).map_err(validation)?;
            assert!(plan.check_item(&altered).is_err(), "{from}");
        }
        Ok(())
    }

    #[test]
    fn current_io_declarations_guards_words_and_pins() -> Result<()> {
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        {
            let dir = crate::tests::private_state_directory();
            let mut server = Server::open_with_store(dir.path(), StateStore::Memory)?;
            for name in ["builtin", "syscalls"] {
                server.call("import_package", json!({"path":packages.join(name)}))?;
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
                let role = name.strip_prefix("syscalls.").unwrap();
                let row = &package.tables["functions"][id];
                let raw = &output.calls[id].first().unwrap().callee_impl_hash;
                check_block(&package, row, role, raw, &f.block)?;
                assert!(check_block(&package, row, "other", raw, &f.block).is_err());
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
                    "dup" => refuse("32u64", "33u64"),
                    "dup3" => refuse("oldfd as usize", "newfd as usize"),
                    "fsync" => refuse("74u64", "75u64"),
                    "ftruncate" => refuse("length as usize", "length as u32 as usize"),
                    "fchmod" => refuse("mode as usize", "fd as usize"),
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
                let changed = text.replacen("0u64 as usize", "77u64 as usize", 1);
                let changed = syn::parse_str::<ItemFn>(&changed).unwrap();
                assert!(check_block(&package, row, role, raw, &changed.block).is_err());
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
            assert_eq!(seen.len(), 14);
        }
        Ok(())
    }
}
