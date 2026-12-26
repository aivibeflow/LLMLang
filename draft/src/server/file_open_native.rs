//! Exact Linux File.open source, selection, storage and cleanup replay.
mod scoped_path;
use crate::{
    dependent_syscall, hash, native, native_constant, native_record,
    native_resource::stdio_shape,
    obligations::{self, ResolvedCall},
    owned_c_string, publication, validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{file_open_active as open, PackageCall},
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block, Item, ItemFn};

pub(crate) struct Plan {
    pub item: ItemFn,
    pub options: llmlang_spg::structure_layout::ExactLayout,
    pub cleanup: String,
    pub raw: ResolvedCall,
    pub calls: BTreeSet<ResolvedCall>,
    pub providers: Vec<(PackageCall, ResolvedCall)>,
    pub obligations: BTreeMap<String, Value>,
    pub evidence: Value,
    scoped_path: bool,
    wrappers: Vec<Block>,
}

/// Derive all edges in caller order, replaying the provider's stored raw
/// obligation and its conditional status domain before lowering the caller.
pub(crate) fn derive(
    server: &Server,
    owner: &Program,
    id: &str,
    row: &Value,
    staged: bool,
) -> Result<Plan> {
    let local = owner.package();
    let candidate = SemanticFunction::from_row(id, row).map_err(validation)?;
    let refs = open::references(&candidate.canonical_body).map_err(validation)?;
    let signature = local.function_signature(row).map_err(validation)?;
    let named = candidate
        .named_text
        .as_ref()
        .ok_or_else(|| validation("missing named File open"))?;
    let target = native::LINUX_X86_64;
    if owner.name != "stdlib"
        || !owner.unified
        || (candidate.arch.as_str(), candidate.os.as_str()) != target
        || candidate.provided_contract_hash != open::EMPTY
        || open::project(&named.text, &signature, &refs).map_err(validation)?
            != candidate.canonical_body
        || named.package_references != refs
        || !local.tables["structures"].contains_key(open::OPTIONS)
        || !local.tables["constants"].contains_key(open::CREATION)
    {
        return Err(validation(
            "File open differs from its exact Linux declarations or source",
        ));
    }
    use llmlang_spg::structure_layout::{unit_enum_geometry, ExactLayout, TargetAbiProfile};
    let options = ExactLayout::derive_record_with_enums(
        open::OPTIONS,
        &native_record::declaration(&local, open::OPTIONS)?,
        TargetAbiProfile {
            abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
            version: 1,
        },
        Default::default(),
        |_| None,
        |pin| {
            local.tables["constants"]
                .get(pin)
                .map(|row| unit_enum_geometry(pin, row))
                .transpose()
        },
    )
    .map_err(validation)?;
    let key = options.type_hash().map_err(validation)?;
    if local.tables["structure_types"]
        .get(&key)
        .and_then(|row| row["layout_hash"].as_str())
        != Some(options.layout_hash())
        || crate::changes::exact_layouts(&local, &[])?.get(options.layout_hash()) != Some(&options)
    {
        return Err(validation(
            "File open requires its exact Linux OpenOptions layout",
        ));
    }
    let catalog = Server::native_catalog(owner)?;
    let select = |name: &str| -> Result<String> {
        let (_, pin) = catalog
            .get(name)
            .ok_or_else(|| validation(format!("missing {name}")))?
            .select(target, &local.tables["functions"])?;
        Ok(pin.to_owned())
    };
    let path = select("stdlib.cstring_from_bytes")?;
    if path != open::PATH {
        return Err(validation(
            "File open requires the checked owned C-string conversion",
        ));
    }
    owned_c_string::checked_row(&local, &local.tables["functions"][&path])?;
    let cleanup = select("stdlib.File.dispose")?;
    let Some((proof, Some(release))) = stdio_shape::replay_staged(
        server,
        owner,
        &local,
        &cleanup,
        &local.tables["functions"][&cleanup],
    )?
    else {
        return Err(validation("missing File open release"));
    };
    if staged {
        stdio_shape::check_staged_obligation(&local, &cleanup, &proof)?;
    }
    if release.layout.declaration_hash() != open::FILE {
        return Err(validation("File open selected a different resource"));
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, "syscalls", ImportType::NativePackage)
        .map_err(validation)?;
    let mut pins = crate::unified_resolution::RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, import)?
        .ok_or_else(|| validation("missing File open syscall publication"))?;
    let linked = server.combined_package(provider)?;
    let inputs = provider.publication_inputs()?;
    let mut wrappers = Vec::new();
    let mut providers = Vec::new();
    let mut premises = BTreeMap::new();
    let mut calls = BTreeSet::from([ResolvedCall {
        callee_impl_hash: path,
        required_contract_hash: open::PATH_CONTRACT.into(),
        binding: None,
    }]);
    for (role, reference) in open::ROLES.into_iter().zip(refs) {
        let selected = publication::select_package_binding(
            provider,
            &reference,
            &reference.qualified_interface,
            target,
        )?;
        let pin = selected.implementation_hash;
        let wrapper = &provider.tables["functions"][pin];
        let function = SemanticFunction::from_row(pin, wrapper).map_err(validation)?;
        let binding = selected.resolved_dependent_binding(target, &inputs)?;
        if binding.interface.interface_hash != reference.required_interface_hash
            || binding.interface.required_contract_hash != open::EMPTY
            || function.provided_contract_hash != open::EMPTY
        {
            return Err(validation(
                "changed File open syscall interface or contract",
            ));
        }
        let members =
            publication::verification_members(server, provider, target, &BTreeSet::from([pin]))?;
        let bindings = native::CallBindings {
            package_links: members.links,
            dependent_bindings: members.dependent_bindings,
            ..Default::default()
        };
        let (block, edges) = native::dependent_tail::lower(&linked, wrapper, &bindings, target)?;
        if edges != BTreeSet::from([release.raw.clone()]) {
            return Err(validation(
                "File open and cleanup require one primitive selection",
            ));
        }
        let premise = dependent_syscall::ordinary_review(&linked, &function, &release.raw)?
            .ok_or_else(|| validation("missing File open provider premise"))?;
        let actual = if role == "openat" {
            &premise["conditional_descriptor"]["syscall"]
        } else {
            &premise["conditional_metadata"]["rule"]["syscall"]
        };
        if actual != role || premise["status"] != "CONDITIONAL" {
            return Err(validation("wrong File open provider role"));
        }
        let (key, expected) = obligations::compatibility_row(
            &provider.manifest,
            pin,
            open::EMPTY,
            &release.raw.required_contract_hash,
            &release.raw,
        )?;
        let mut stored = provider.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == pin
            });
        if stored.next() != Some((&key, &expected)) || stored.next().is_some() {
            return Err(validation(
                "File open provider primitive obligation changed",
            ));
        }
        let call = ResolvedCall {
            callee_impl_hash: pin.into(),
            required_contract_hash: open::EMPTY.into(),
            binding: Some(binding),
        };
        calls.insert(call.clone());
        providers.push((reference, call));
        check_wrapper(role, &release.raw, &block)?;
        wrappers.push(block);
        premises.insert(role, premise);
    }
    let obligations = calls
        .iter()
        .map(|call| {
            obligations::compatibility_row(
                &owner.manifest,
                id,
                open::EMPTY,
                &call.required_contract_hash,
                call,
            )
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    if staged {
        let stored = local.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == id
            });
        if !stored.eq(obligations.iter()) {
            return Err(validation(
                "File open differs from its four exact caller obligations",
            ));
        }
    }
    let item = emit(id, &providers);
    check_loans(&item, &providers)?;
    let mut evidence = json!({"status": "CHECKED_CONDITIONAL", "caller_impl_hash": id,
        "source": named, "obligations": obligations, "provider_inputs": inputs, "providers": premises,
        "cleanup": cleanup, "release": proof, "rust": item.to_token_stream().to_string()});
    evidence["query_hash"] = json!(hash(&("llmlang-linux-file-open/v1", &evidence))?);
    Ok(Plan {
        item,
        options,
        cleanup,
        raw: release.raw,
        calls,
        providers,
        obligations,
        evidence,
        scoped_path: false,
        wrappers,
    })
}

/// Keep the existing path allocation alive across acquisition and the ENXIO
/// fallback. The File owner drops on every early return after acquisition.
fn emit(id: &str, calls: &[(PackageCall, ResolvedCall)]) -> ItemFn {
    let name = native::source_symbol(id);
    let path = native::source_symbol(open::PATH);
    let [openat, stat, fstat] =
        [0, 1, 2].map(|i| native::source_symbol(&calls[i].1.callee_impl_hash));
    let file = native_record::symbol(open::FILE);
    let options = native_record::symbol(open::OPTIONS);
    let [access, creation, error] =
        [open::ACCESS, open::CREATION, open::ERROR].map(native_constant::symbol);
    parse_quote! {
        pub(crate) fn #name(path: &[u8], options: #options) -> Result<Result<#file, #error>, LlmlangError> {
            if options.access == #access::ReadOnly
                && (options.creation != #creation::OpenExisting || options.truncate || options.append)
            { return Ok(Err(#error::InvalidInput)); }
            let native_path = match #path(path)? {
                Ok(value) => value,
                Err(_) => return Ok(Err(#error::InvalidInput)),
            };
            let access_mode = match options.access {
                #access::ReadOnly => 0i32, #access::WriteOnly => 1i32, #access::ReadWrite => 2i32,
            };
            let creation = match options.creation {
                #creation::OpenExisting => 0i32, #creation::OpenOrCreate => 64i32, #creation::CreateNew => 192i32,
            };
            let truncate = if options.truncate { 512i32 } else { 0i32 };
            let append = if options.append { 1024i32 } else { 0i32 };
            let flags = 524288i32 | 2048i32 | 256i32 | access_mode | creation | truncate | append;
            let other = |status: i64| match status {
                -1 | -13 | -30 => #error::PermissionDenied,
                -4 => #error::Interrupted,
                -28 | -122 => #error::StorageFull,
                -38 | -95 => #error::Unsupported,
                _ => #error::Other,
            };
            let opened = #openat(-100i32, &native_path, flags, 438u16)?;
            let file = match #file::__llmlang_resource_acquire(options.access, opened as isize) {
                Ok(file) => file,
                Err(code) => return Ok(Err(match code {
                    -2 => #error::NotFound,
                    -17 if options.creation == #creation::CreateNew => #error::AlreadyExists,
                    -21 => #error::NotRegularFile,
                    -36 => #error::InvalidInput,
                    -6 => {
                        let mut metadata = [0u64; 18];
                        let status = #stat(&native_path, &mut metadata)?;
                        if status == 0 && metadata[3] & 0o170000u64 != 0o100000u64 {
                            #error::NotRegularFile
                        } else { #error::Other }
                    },
                    _ => other(code),
                })),
            };
            let mut metadata = [0u64; 18];
            let status = #fstat(file.__llmlang_resource_get() as u32, &mut metadata)?;
            if status != 0 { return Ok(Err(other(status))); }
            if metadata[3] & 0o170000u64 != 0o100000u64 { return Ok(Err(#error::NotRegularFile)); }
            Ok(Ok(file))
        }
    }
}

impl Plan {
    /// Match the final owner module and all three native syscall bodies.
    pub fn check_assembled(&self, file: &syn::File) -> Result<Value> {
        let resource = format_ident!("llmlang_resource_{}", open::FILE);
        let mut caller = None;
        let mut found = BTreeSet::new();
        for node in &file.items {
            let items = match node {
                Item::Mod(module) if module.content.is_some() => {
                    module.content.as_ref().unwrap().1.as_slice()
                }
                _ => std::slice::from_ref(node),
            };
            for item in items {
                let Item::Fn(function) = item else { continue };
                if function.sig.ident == self.item.sig.ident {
                    if !items
                        .iter()
                        .any(|i| matches!(i, Item::Mod(m) if m.ident == resource))
                        || caller.replace(function).is_some()
                    {
                        return Err(validation("ambiguous native File open owner"));
                    }
                }
                for ((_, call), expected) in self.providers.iter().zip(&self.wrappers) {
                    if function.sig.ident == native::source_symbol(&call.callee_impl_hash)
                        && (!found.insert(&call.callee_impl_hash)
                            || function.block.to_token_stream().to_string()
                                != expected.to_token_stream().to_string())
                    {
                        return Err(validation("changed assembled File open syscall"));
                    }
                }
            }
        }
        let mut actual = caller
            .ok_or_else(|| validation("missing assembled File open"))?
            .clone();
        actual.vis = self.item.vis.clone();
        if self.scoped_path {
            self.check_scoped_loans(&actual)?;
        } else {
            check_loans(&actual, &self.providers)?;
        }
        if found.len() != 3
            || actual.to_token_stream().to_string() != self.item.to_token_stream().to_string()
        {
            return Err(validation("changed assembled File open operation"));
        }
        Ok(self.evidence.clone())
    }
}

/// Decode the emitted acquisition match and both loan sites independently.
/// The exact lexical regions exclude alias creation, early reads and escape.
fn check_loans(item: &ItemFn, providers: &[(PackageCall, ResolvedCall)]) -> Result<()> {
    use syn::{Expr, Stmt};
    let bad = || validation("File open changed the acquisition, exclusive loans or mode guards");
    let [_, _, _, _, _, _, _, _, opened, Stmt::Local(owner), tail @ ..] =
        item.block.stmts.as_slice()
    else {
        return Err(bad());
    };
    let [openat, stat, fstat] =
        [0, 1, 2].map(|i| native::source_symbol(&providers[i].1.callee_impl_hash));
    let file = native_record::symbol(open::FILE);
    let error = native_constant::symbol(open::ERROR);
    let expected: Stmt = parse_quote!(let opened = #openat(-100i32, &native_path, flags, 438u16)?;);
    if tokens(opened) != tokens(&expected) {
        return Err(bad());
    }
    let Expr::Match(acquire) = owner.init.as_ref().ok_or_else(bad)?.expr.as_ref() else {
        return Err(bad());
    };
    let [success, failure] = acquire.arms.as_slice() else {
        return Err(bad());
    };
    let expected: Expr =
        parse_quote!(#file::__llmlang_resource_acquire(options.access, opened as isize));
    let moved: syn::Arm = parse_quote!(Ok(file) => file,);
    if tokens(&acquire.expr) != tokens(&expected) || tokens(success) != tokens(&moved) {
        return Err(bad());
    }
    let Expr::Return(ret) = &*failure.body else {
        return Err(bad());
    };
    let Expr::Call(ok) = ret.expr.as_deref().ok_or_else(bad)? else {
        return Err(bad());
    };
    let Some(Expr::Call(err)) = ok.args.first() else {
        return Err(bad());
    };
    let Some(Expr::Match(status)) = err.args.first() else {
        return Err(bad());
    };
    let [_, _, _, _, fallback, _] = status.arms.as_slice() else {
        return Err(bad());
    };
    let expected: syn::Arm = parse_quote!(-6 => {
        let mut metadata = [0u64; 18];
        let status = #stat(&native_path, &mut metadata)?;
        if status == 0 && metadata[3] & 0o170000u64 != 0o100000u64 {
            #error::NotRegularFile
        } else { #error::Other }
    },);
    let held: Block = parse_quote!({
        let mut metadata = [0u64; 18];
        let status = #fstat(file.__llmlang_resource_get() as u32, &mut metadata)?;
        if status != 0 { return Ok(Err(other(status))); }
        if metadata[3] & 0o170000u64 != 0o100000u64 { return Ok(Err(#error::NotRegularFile)); }
        Ok(Ok(file))
    });
    if tokens(fallback) != tokens(&expected)
        || !tail.iter().map(tokens).eq(held.stmts.iter().map(tokens))
    {
        return Err(bad());
    }
    Ok(())
}

/// Replay register assignment against the selected raw symbol separately
/// from the generic seven-word emitter.
fn check_wrapper(role: &str, raw: &ResolvedCall, block: &Block) -> Result<()> {
    let symbol = native::source_symbol(&raw.callee_impl_hash);
    let expected: Block = match role {
        "openat" => parse_quote!({
            core::result::Result::Ok(unsafe { #symbol(257u64 as usize, dfd as isize as usize,
                path.as_ptr() as usize, flags as isize as usize, mode as usize, 0u64 as usize, 0u64 as usize) })
        }),
        "stat" => parse_quote!({
            core::result::Result::Ok(unsafe { #symbol(4u64 as usize, filename.as_ptr() as usize,
                statbuf.as_mut_ptr().cast::<u8>() as usize, 0u64 as usize, 0u64 as usize, 0u64 as usize, 0u64 as usize) })
        }),
        "fstat" => parse_quote!({
            core::result::Result::Ok(unsafe { #symbol(5u64 as usize, fd as usize,
                statbuf.as_mut_ptr().cast::<u8>() as usize, 0u64 as usize, 0u64 as usize, 0u64 as usize, 0u64 as usize) })
        }),
        _ => return Err(validation("unknown File open provider")),
    };
    if tokens(block) != tokens(&expected) {
        return Err(validation("changed File open syscall words"));
    }
    Ok(())
}

fn tokens(node: &impl ToTokens) -> String {
    node.to_token_stream().to_string()
}
