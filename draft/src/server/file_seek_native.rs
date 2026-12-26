//! Native comparison of the typed File.seek caller and its exact Linux resource closure.

pub(super) mod admission;
pub(super) mod authoring;
mod return_proof;
mod staged;

use crate::{
    dependent_syscall, hash, native, native_constant, native_record,
    native_resource::stdio_shape,
    obligations::{self, ResolvedCall},
    publication, validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        file_seek_active::{self, FileSeek},
        file_transfer::ErrnoArm,
    },
    semantic_identity::SemanticFunction,
    structure_layout::ExactLayout,
    unified_imports::{self, ImportType},
    FunctionSignature,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use syn::{parse_quote, Block, File, ImplItem, Item, ItemFn, ItemMod};

/// Checked inputs to a native caller comparison. No function row is staged by this plan.
pub(super) struct NativeFileSeek {
    candidate: SemanticFunction,
    operation: FileSeek,
    pub item: ItemFn,
    pub call: ResolvedCall,
    pub primitive: ResolvedCall,
    pub cleanup: String,
    pub layout: ExactLayout,
    pub evidence: Value,
}

/// Re-derive the typed source, exact active provider and selected File resource before lowering.
pub(super) fn derive(
    server: &Server,
    owner: &Program,
    candidate: &SemanticFunction,
    signature: &FunctionSignature,
    source: &str,
) -> Result<NativeFileSeek> {
    candidate.validate().map_err(validation)?;
    let target = native::LINUX_X86_64;
    if owner.name != "stdlib"
        || (candidate.arch.as_str(), candidate.os.as_str()) != target
        || owner.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(validation(
            "typed File seek lowering requires its Linux callable-effects owner",
        ));
    }
    let operation = FileSeek::from_body(&candidate.canonical_body).map_err(validation)?;
    operation.check_signature(signature).map_err(validation)?;
    let text = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    llmlang_spg::resolve_function_signature(
        &owner.manifest,
        &candidate.function_signature_hash,
        &text,
    )
    .map_err(validation)?;
    let source_body = file_seek_active::project(source, signature, operation.lseek.clone(), target)
        .map_err(validation)?;
    let empty = crate::changes::contract_identity(
        &owner.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if source_body != candidate.canonical_body
        || candidate.provided_contract_hash != empty
        || operation.lseek.required_contract_hash != empty
    {
        return Err(validation(
            "typed File seek differs from its checked source or rule-free contracts",
        ));
    }

    let local = owner.package();
    let seek_from = pin(&source_body["body"]["from"]["constant_hash"])?;
    let error = pin(&source_body["body"]["error"]["constant_hash"])?;
    if local.tables["constants"]
        .get(seek_from)
        .is_none_or(|row| row["name"] != "stdlib.SeekFrom")
        || local.tables["constants"]
            .get(error)
            .is_none_or(|row| row["name"] != "stdlib.IoError")
    {
        return Err(validation(
            "typed File seek requires its retained nominal result and origin declarations",
        ));
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, "syscalls", ImportType::NativePackage)
        .map_err(validation)?;
    let mut pins = crate::unified_resolution::RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, &import)?.ok_or_else(|| {
        pins.missing
            .unwrap_or_else(|| validation("missing selected lseek publication"))
    })?;
    let selected =
        publication::select_package_binding(provider, &operation.lseek, "syscalls.lseek", target)?;
    let implementation = selected.implementation_hash;
    let inputs = provider.publication_inputs()?;
    let binding = selected.resolved_dependent_binding(target, &inputs)?;
    let call = ResolvedCall {
        callee_impl_hash: implementation.into(),
        required_contract_hash: empty,
        binding: Some(binding),
    };
    let row = provider.tables["functions"]
        .get(implementation)
        .ok_or_else(|| validation("missing selected lseek"))?;
    let raw_requirement = dependent_syscall::scoped_requirement(&row["canonical_body"])?
        .ok_or_else(|| validation("selected lseek has no ordinary scoped ABI body"))?;
    let linked = server.combined_package(provider)?;
    let members = publication::verification_members(
        server,
        provider,
        target,
        &BTreeSet::from([implementation]),
    )?;
    let bindings = native::CallBindings {
        package_links: members.links,
        dependent_bindings: members.dependent_bindings,
        ..Default::default()
    };
    let primitive =
        dependent_syscall::resolved_scoped_call(&linked, row, raw_requirement, &bindings)?;
    let wrapper = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let premise = dependent_syscall::ordinary_review(&linked, &wrapper, &primitive)?
        .filter(|evidence| {
            evidence["status"] == "CONDITIONAL"
                && evidence["conditional_seek"]["rule"]["syscall"] == "lseek"
        })
        .ok_or_else(|| {
            validation("typed File seek requires the reviewed conditional lseek premise")
        })?;
    let (_, stored) = obligations::compatibility_row(
        &provider.manifest,
        implementation,
        &wrapper.provided_contract_hash,
        &primitive.required_contract_hash,
        &primitive,
    )?;
    let mut existing = provider.tables["verification_obligations"]
        .values()
        .filter(|row| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
        });
    if existing.next() != Some(&stored) || existing.next().is_some() {
        return Err(validation(
            "typed File seek differs from the selected lseek primitive obligation",
        ));
    }
    let (emitted_wrapper, calls) = native::dependent_tail::lower(&linked, row, &bindings, target)?;
    if calls != BTreeSet::from([primitive.clone()]) {
        return Err(validation(
            "emitted lseek wrapper changed the selected primitive edge",
        ));
    }
    let wrapper_hash = check_wrapper(&primitive, &emitted_wrapper)?;

    let catalog = Server::native_catalog(owner)?;
    let (_, cleanup) = catalog
        .get("stdlib.File.dispose")
        .ok_or_else(|| validation("missing selected File cleanup"))?
        .select(target, &local.tables["functions"])?;
    let cleanup_row = &local.tables["functions"][cleanup];
    let Some((checked_cleanup, Some(release))) =
        stdio_shape::replay_staged(server, owner, &local, cleanup, cleanup_row)?
    else {
        return Err(validation("missing checked Linux File layout and cleanup"));
    };
    stdio_shape::check_staged_obligation(&local, cleanup, &checked_cleanup)?;
    if release.layout.declaration_hash() != operation.record_impl_hash
        || release.raw != primitive
        || checked_cleanup["retained_import"] != serde_json::to_value(&import)?
    {
        return Err(validation(
            "typed File seek changed its File revision, cleanup or exact syscall closure",
        ));
    }

    let item = emit(candidate, &operation, &call)?;
    check_item(candidate, &operation, &call, &item)?;
    let (_, caller_obligation) = obligations::compatibility_row(
        &owner.manifest,
        &candidate.impl_hash,
        &candidate.provided_contract_hash,
        &wrapper.provided_contract_hash,
        &call,
    )?;
    let mut evidence = json!({
        "status": "CHECKED_NATIVE_CALLER_COMPARISON", "caller_impl_hash": candidate.impl_hash,
        "caller_body_hash": candidate.body_hash, "function_signature_hash": candidate.function_signature_hash,
        "source_hash": hash(&("llmlang-typed-file-seek-source/v1", &owner.manifest, &signature.typed, source))?,
        "record_impl_hash": operation.record_impl_hash, "layout_hash": release.layout.layout_hash(),
        "cleanup_implementation": cleanup, "selected_cleanup": checked_cleanup["selected_cleanup"],
        "lseek": call, "primitive": primitive, "provider_inputs": inputs, "provider_premise": premise,
        "primitive_obligation": stored, "candidate_call_compatibility": caller_obligation,
        "provider_lowering_hash": wrapper_hash, "caller_rust": item.to_token_stream().to_string(),
        "returning_paths": [
            {"case": "oversized_start", "calls": 0, "outcome": "InvalidInput", "descriptor": "preserved"},
            {"case": "checked_provider_error", "calls": 1, "outcome": "propagated", "descriptor": "preserved"},
            {"case": "negative_word", "calls": 1, "outcome": "ordered_domain_error", "descriptor": "preserved"},
            {"case": "nonnegative_word", "calls": 1, "outcome": "U64", "descriptor": "preserved"},
        ],
        "kernel_effect_scope": "shared_open_file_description_only_under_the_provider_premise",
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-typed-file-seek-native-comparison/v1",
        &evidence
    ))?);
    Ok(NativeFileSeek {
        candidate: candidate.clone(),
        operation,
        item,
        call,
        primitive,
        cleanup: cleanup.into(),
        layout: release.layout,
        evidence,
    })
}

fn pin(field: &Value) -> Result<&str> {
    let pin = field
        .as_str()
        .ok_or_else(|| validation("missing exact File seek declaration"))?;
    llmlang_spg::check_hash(pin).map_err(validation)?;
    Ok(pin)
}

fn check_wrapper(primitive: &ResolvedCall, actual: &Block) -> Result<String> {
    let raw = native::source_symbol(&primitive.callee_impl_hash);
    let expected: Block = parse_quote!({
        core::result::Result::Ok(unsafe { #raw(8u64 as usize, fd as usize, offset as usize,
            whence as usize, 0u64 as usize, 0u64 as usize, 0u64 as usize) })
    });
    let tokens = actual.to_token_stream().to_string();
    if tokens != expected.to_token_stream().to_string() {
        return Err(validation(
            "emitted lseek differs from its exact signed primitive call",
        ));
    }
    hash(&(
        "llmlang-file-seek-checked-provider-emission/v1",
        primitive,
        tokens,
    ))
}

fn emit(candidate: &SemanticFunction, operation: &FileSeek, call: &ResolvedCall) -> Result<ItemFn> {
    let body = &candidate.canonical_body["body"];
    let name = native::source_symbol(&candidate.impl_hash);
    let file = native_record::symbol(&operation.record_impl_hash);
    let from = native_constant::symbol(pin(&body["from"]["constant_hash"])?);
    let error = native_constant::symbol(pin(&body["error"]["constant_hash"])?);
    let provider = native::source_symbol(&call.callee_impl_hash);
    let origins = body["origins"]
        .as_array()
        .ok_or_else(|| validation("missing typed seek origins"))?;
    let origins = origins
        .iter()
        .map(|arm| -> Result<_> {
            let variant: syn::Ident = syn::parse_str(
                arm["from"]
                    .as_str()
                    .ok_or_else(|| validation("missing seek origin"))?,
            )
            .map_err(validation)?;
            let word = arm["word"]
                .as_u64()
                .and_then(|word| u32::try_from(word).ok())
                .ok_or_else(|| validation("missing seek origin word"))?;
            if let Some(maximum) = arm["maximum"].as_u64() {
                let rejected: syn::Ident = syn::parse_str(
                    arm["above_maximum"]
                        .as_str()
                        .ok_or_else(|| validation("missing rejected seek origin"))?,
                )
                .map_err(validation)?;
                Ok(quote!(#from::#variant(offset) => {
                if offset > #maximum { return Ok(Err(#error::#rejected)); }
                (offset as i64, #word)
            },))
            } else {
                Ok(quote!(#from::#variant(offset) => (offset, #word),))
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let arms: Vec<ErrnoArm> = serde_json::from_value(body["errno"].clone())?;
    let errors = arms.iter().map(|arm| {
        let variant = format_ident!("{}", arm.variant);
        let values = &arm.values;
        quote!(#(#values)|* => #error::#variant,)
    });
    let otherwise = format_ident!(
        "{}",
        body["otherwise"]
            .as_str()
            .ok_or_else(|| validation("missing seek error fallback"))?
    );
    Ok(parse_quote! {
        pub(crate) fn #name(file: &mut #file, from: #from) -> Result<Result<u64, #error>, LlmlangError> {
            let (offset, origin) = match from { #(#origins)* };
            let position = #provider(file.__llmlang_resource_get() as u32, offset, origin)?;
            if position < 0i64 {
                return Ok(Err(match position { #(#errors)* _ => #error::#otherwise, }));
            }
            Ok(Ok(position as u64))
        }
    })
}

/// Compare the full emitted item independently of the typed branch iteration used to lower it.
fn check_item(
    candidate: &SemanticFunction,
    operation: &FileSeek,
    call: &ResolvedCall,
    item: &ItemFn,
) -> Result<()> {
    let body = &candidate.canonical_body["body"];
    let name = native::source_symbol(&candidate.impl_hash);
    let file = native_record::symbol(&operation.record_impl_hash);
    let from = native_constant::symbol(pin(&body["from"]["constant_hash"])?);
    let error = native_constant::symbol(pin(&body["error"]["constant_hash"])?);
    let provider = native::source_symbol(&call.callee_impl_hash);
    let expected: ItemFn = parse_quote! {
        pub(crate) fn #name(file: &mut #file, from: #from) -> Result<Result<u64, #error>, LlmlangError> {
            let (offset, origin) = match from {
                #from::Start(offset) => {
                    if offset > 9223372036854775807u64 { return Ok(Err(#error::InvalidInput)); }
                    (offset as i64, 0u32)
                },
                #from::Current(offset) => (offset, 1u32),
                #from::End(offset) => (offset, 2u32),
            };
            let position = #provider(file.__llmlang_resource_get() as u32, offset, origin)?;
            if position < 0i64 {
                return Ok(Err(match position {
                    -22i64 | -75i64 => #error::InvalidInput,
                    -29i64 => #error::Unsupported,
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                }));
            }
            Ok(Ok(position as u64))
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "emitted File seek changed the borrowed receiver, no-call guard or signed outcomes",
        ));
    }
    Ok(())
}

fn contents(module: &ItemMod) -> &[Item] {
    module.content.as_ref().map_or(&[], |(_, items)| items)
}

impl NativeFileSeek {
    /// Check the actual assembled caller in the File owner and recheck its exact syscall wrapper.
    pub(super) fn check_assembled(&self, file: &File) -> Result<Value> {
        let resource_name = format_ident!("llmlang_resource_{}", self.operation.record_impl_hash);
        let mut caller = None;
        let mut resource = None;
        let mut wrapper = None;
        let name = &self.item.sig.ident;
        let provider = native::source_symbol(&self.call.callee_impl_hash);
        for node in &file.items {
            let (items, owns_resource) = if let Item::Mod(module) = node {
                let items = contents(module);
                let mut owns_resource = false;
                for item in items {
                    if let Item::Mod(child) = item {
                        if child.ident == resource_name {
                            if resource.replace(child).is_some() {
                                return Err(validation("ambiguous assembled seek File resource"));
                            }
                            owns_resource = true;
                        }
                    }
                }
                (items, owns_resource)
            } else {
                (std::slice::from_ref(node), false)
            };
            for item in items {
                let Item::Fn(function) = item else { continue };
                if function.sig.ident == *name
                    && (!owns_resource || caller.replace(function).is_some())
                {
                    return Err(validation(
                        "assembled seek caller has no unique matching File owner",
                    ));
                }
                if function.sig.ident == provider && wrapper.replace(function).is_some() {
                    return Err(validation("ambiguous assembled lseek wrapper"));
                }
            }
        }
        let mut caller = caller
            .ok_or_else(|| validation("missing assembled seek caller"))?
            .clone();
        if !matches!(
            caller.vis,
            syn::Visibility::Public(_) | syn::Visibility::Restricted(_)
        ) {
            return Err(validation(
                "assembled seek caller has no checked visibility",
            ));
        }
        caller.vis = self.item.vis.clone();
        check_item(&self.candidate, &self.operation, &self.call, &caller)?;
        let wrapper = wrapper.ok_or_else(|| validation("missing assembled lseek wrapper"))?;
        let signature: syn::Signature = parse_quote!(
            fn #provider(fd: u32, offset: i64, whence: u32) -> core::result::Result<i64, LlmlangError>
        );
        let expected = signature.to_token_stream().to_string();
        let actual = wrapper.sig.to_token_stream().to_string();
        if expected != actual {
            return Err(validation(format!(
                "assembled lseek signature differs: expected {expected}, found {actual}"
            )));
        }
        if self.evidence["provider_lowering_hash"]
            != check_wrapper(&self.primitive, &wrapper.block)?
        {
            return Err(validation(
                "assembled seek changed the selected lseek wrapper hash",
            ));
        }
        let resource =
            resource.ok_or_else(|| validation("missing assembled seek File resource"))?;
        let record = native_record::symbol(self.layout.declaration_hash());
        let getter = contents(resource)
            .iter()
            .filter_map(|item| match item {
                Item::Impl(item)
                    if item.trait_.is_none()
                        && item.self_ty.to_token_stream().to_string() == record.to_string() =>
                {
                    Some(item)
                }
                _ => None,
            })
            .flat_map(|item| &item.items)
            .filter_map(|item| match item {
                ImplItem::Fn(method) if method.sig.ident == "__llmlang_resource_get" => {
                    Some(method)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let expected: syn::ImplItemFn = parse_quote!(
            pub fn __llmlang_resource_get(&self) -> i32 {
                self.fd
            }
        );
        if getter.len() != 1
            || getter[0].to_token_stream().to_string() != expected.to_token_stream().to_string()
        {
            return Err(validation(
                "assembled File seek must borrow exactly the selected descriptor field",
            ));
        }
        Ok(
            json!({"status": "CHECKED_ASSEMBLED_NATIVE_COMPARISON", "caller_query_hash": self.evidence["query_hash"],
            "layout_hash": self.layout.layout_hash(), "cleanup_implementation": self.cleanup,
            "query_hash": hash(&("llmlang-file-seek-assembled-comparison/v1", &self.evidence["query_hash"],
                &self.cleanup, getter[0].to_token_stream().to_string(), caller.to_token_stream().to_string(),
                wrapper.to_token_stream().to_string()))?}),
        )
    }
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{Seek, SeekFrom, Write},
        path::PathBuf,
        process::{Command, Stdio},
    };

    const FROM: &str = "588c24721a1c1577df8dd71a2d227cbb0db45b07af1ed09f2e10cbd8f5f7c64a";
    const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";

    fn typed_candidate(
        server: &mut Server,
        stdlib: &Program,
        packet: &Value,
    ) -> Result<(Program, SemanticFunction, FunctionSignature, String)> {
        let file = stdlib.tables["structures"]
            .iter()
            .find(|(_, row)| row["canonical_declaration"]["name"] == "stdlib.File")
            .expect("active File")
            .0
            .clone();
        let original = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/stdlib/functions.json");
        let rows: Vec<Value> = serde_json::from_slice(&fs::read(original)?)?;
        let source = rows
            .iter()
            .find(|row| {
                row["implHash"]
                    == "c729fde85a2014c8083955aa860635cf91685dfdb42578f348a30796bae0e174"
            })
            .and_then(|row| row["canonicalBody"].as_str())
            .expect("archived seek source")
            .to_owned();
        let wrapper = &packet["wrapper"];
        let contract = pin(&wrapper["provided_contract_hash"])?;
        let opened = server.call("open_workspace", json!({"package_name": "stdlib"}))?;
        let staged = server.call("apply_change_set", json!({
            "workspace_id": opened["workspace_id"], "expected_revision": opened["revision"], "idempotency_key": "seek-native-types",
            "operations": [{"op": "put_enum", "id": "SeekFrom", "name": "stdlib.SeekFrom", "copy_policy": "copyable",
                "variants": [{"name": "Start", "payload": ["U64"]}, {"name": "Current", "payload": ["I64"]},
                             {"name": "End", "payload": ["I64"]}]},
                {"op": "put_interface", "id": "lseek", "name": "syscalls.lseek",
                 "signature": wrapper["signature"], "public_contract": contract}],
        }))?;
        assert_eq!(staged["identities"]["SeekFrom"], FROM);
        assert_eq!(staged["identities"]["lseek"], wrapper["interface_hash"]);
        let owner = server
            .workspace(staged["workspace_id"].as_str().unwrap())?
            .program
            .clone();
        let mut package = owner.package();
        let signature = FunctionSignature {
            typed: json!({"safety": "safe", "parameters": [
                {"name": "file", "type": {"borrow": "exclusive", "type": {"struct_impl_hash": file}}},
                {"name": "from", "type": {"constant_hash": FROM}}],
                "result": {"result": ["U64", {"constant_hash": ERROR}]},
            }),
        };
        let requirement = llmlang_spg::canonical_ast::PackageCall {
            package_slot: "syscalls".into(),
            qualified_interface: "syscalls.lseek".into(),
            required_interface_hash: pin(&wrapper["interface_hash"])?.into(),
            required_contract_hash: contract.into(),
            function_signature_hash: pin(&wrapper["signature_hash"])?.into(),
        };
        let target = native::LINUX_X86_64;
        let body = file_seek_active::project(&source, &signature, requirement, target)
            .map_err(validation)?;
        let hash = package
            .stage_function_signature(&signature.typed)
            .map_err(validation)?;
        let candidate =
            SemanticFunction::new(&hash, body, contract, target.0, target.1).map_err(validation)?;
        Ok((owner, candidate, signature, source))
    }

    #[test]
    #[ignore = "requires LLMLANG_ACTIVE_FILE_SEEK_PACKAGES from regenerate_linux_io.py"]
    fn checks_typed_seek_in_the_actual_native_file_owner() -> Result<()> {
        let packages = PathBuf::from(
            std::env::var_os("LLMLANG_ACTIVE_FILE_SEEK_PACKAGES").expect(
                "set LLMLANG_ACTIVE_FILE_SEEK_PACKAGES to the regenerated packages directory",
            ),
        );
        let receipt: Value = serde_json::from_slice(&fs::read(packages.join("../replay.json"))?)?;
        let packet: Value = serde_json::from_str(include_str!(
            "../../reports/implementation-073-075-linux-lseek-review.json"
        ))?;
        let work = crate::tests::private_state_directory();
        let mut server = Server::open(&work.path().join("state"))?;
        for library in ["builtin", "syscalls", "stdlib"] {
            let imported =
                server.call("import_package", json!({"path": packages.join(library)}))?;
            assert_eq!(
                imported["version_hash"],
                receipt["publications"][library]["version_hash"]
            );
            assert_eq!(
                imported["imports"],
                receipt["publications"][library]["imports"]
            );
        }
        let stdlib = server
            .active_unified("stdlib")?
            .expect("active stdlib")
            .1
            .clone();
        let (owner, candidate, signature, source) = typed_candidate(&mut server, &stdlib, &packet)?;
        let plan = derive(&server, &owner, &candidate, &signature, &source)?;
        authoring::check_fixture(&server, &owner, &candidate, &signature, &source)?;
        assert_eq!(
            plan.evidence["primitive_obligation"],
            packet["wrapper"]["ordinary"]["primitive_obligation"]
        );
        assert_eq!(plan.evidence["returning_paths"][0]["calls"], 0);
        let changed_source = source.replace("(offset , 1u32)", "(offset , 0u32)");
        assert_ne!(source, changed_source);
        assert!(derive(&server, &owner, &candidate, &signature, &changed_source).is_err());
        let row = candidate.to_row().map_err(validation)?;
        let local_package = owner.package();
        assert_eq!(
            crate::unified_source::reference_ir(&local_package, &row)?,
            json!({"package_call": plan.operation.lseek})
        );
        assert!(!crate::unified_source::is_total_row(&local_package, &row)?);
        assert!(llmlang_spg::unified_record_proto_json(
            &owner.manifest,
            "functions",
            &candidate.impl_hash,
            &row
        )
        .is_err());

        let target = native::LINUX_X86_64;
        let active = server.native_output(&stdlib, &mut server.validate(&stdlib)?, target)?;
        let mut file = syn::parse_file(&active.source).map_err(validation)?;
        let current_provider = server
            .active_unified("syscalls")?
            .expect("active syscalls")
            .1;
        let provider_output = server.native_output(
            current_provider,
            &mut server.validate(current_provider)?,
            target,
        )?;
        let provider_output = syn::parse_file(&provider_output.source).map_err(validation)?;
        let lseek = native::source_symbol(&plan.call.callee_impl_hash);
        let selected = provider_output
            .items
            .iter()
            .find(|item| matches!(item, Item::Fn(item) if item.sig.ident == lseek))
            .ok_or_else(|| validation("missing compiler-emitted active lseek function"))?;
        if !file
            .items
            .iter()
            .any(|item| matches!(item, Item::Fn(item) if item.sig.ident == lseek))
        {
            file.items.push(selected.clone());
        }
        let origin = native_constant::emit(&owner.package(), FROM)?;
        file.items
            .extend(syn::parse2::<File>(origin).map_err(validation)?.items);
        crate::native_resource::affine::owned_close::assemble(
            &mut file,
            plan.layout.declaration_hash(),
            plan.item.clone(),
        )?;
        let evidence = plan.check_assembled(&file)?;
        admission::check_fixture(&server, &owner, &candidate, &signature, &source, &file)?;
        let proof = return_proof::prove(&plan, &file)?;
        return_proof::check(&plan, &file, &proof)?;
        let mut wrong_origin = proof.clone();
        wrong_origin["paths"][0]["origin_word"] = json!(1);
        assert!(return_proof::check(&plan, &file, &wrong_origin).is_err());

        let name = &plan.item.sig.ident;
        let mut changed = file.clone();
        let wrong_call = plan
            .item
            .to_token_stream()
            .to_string()
            .replace("file . __llmlang_resource_get ()", "0i32");
        assert_ne!(wrong_call, plan.item.to_token_stream().to_string());
        let wrong_call: ItemFn = syn::parse_str(&wrong_call).map_err(validation)?;
        for item in &mut changed.items {
            let Item::Mod(module) = item else { continue };
            let Some((_, items)) = &mut module.content else {
                continue;
            };
            for item in items {
                if matches!(item, Item::Fn(function) if function.sig.ident == *name) {
                    *item = Item::Fn(wrong_call.clone());
                }
            }
        }
        assert!(plan.check_assembled(&changed).is_err());
        assert!(return_proof::prove(&plan, &changed).is_err());

        let resource_name = format_ident!("llmlang_resource_{}", plan.layout.declaration_hash());
        let owner_module = file.items.iter().find_map(|item| match item {
            Item::Mod(module) if contents(module).iter().any(|item| matches!(item, Item::Mod(resource) if resource.ident == resource_name)) => Some(&module.ident),
            _ => None,
        }).expect("checked File owner");
        let seek_from = native_constant::symbol(FROM);
        let io_error = native_constant::symbol(ERROR);
        let stdin = syn::parse_str::<syn::Ident>(
            active.exports["stdlib.io.stdin"]
                .as_str()
                .ok_or_else(|| validation("missing compiled stdin export"))?,
        )
        .map_err(validation)?;
        file.items.push(parse_quote! {
            fn main() {
                use #owner_module::#name as seek;
                let mut file = #stdin().unwrap().unwrap();
                let descriptor = file.__llmlang_resource_get();
                assert!(descriptor > 2);
                assert!(matches!(seek(&mut file, #seek_from::Start(3)), Ok(Ok(3))));
                assert_eq!(#lseek(0, 0, 1).unwrap(), 3);
                assert!(matches!(seek(&mut file, #seek_from::Current(-2)), Ok(Ok(1))));
                assert_eq!(#lseek(0, 0, 1).unwrap(), 1);
                assert!(matches!(seek(&mut file, #seek_from::Start(u64::MAX)), Ok(Err(#io_error::InvalidInput))));
                assert!(matches!(seek(&mut file, #seek_from::Current(i64::MIN)), Ok(Err(#io_error::InvalidInput))));
                assert_eq!(#lseek(0, 0, 1).unwrap(), 1);
                assert!(matches!(seek(&mut file, #seek_from::End(-1)), Ok(Ok(7))));
                assert!(matches!(seek(&mut file, #seek_from::Start(64)), Ok(Ok(64))));
                assert_eq!(#lseek(0, 0, 1).unwrap(), 64);
                assert_eq!(file.__llmlang_resource_get(), descriptor);
                drop(file);
                assert_eq!(#lseek(descriptor as u32, 0, 0).unwrap(), -9);
                assert_eq!(#lseek(0, 0, 1).unwrap(), 64);
            }
        });
        let rust_source = work.path().join("seek.rs");
        fs::write(&rust_source, file.to_token_stream().to_string())?;
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        for level in [0, 3] {
            let binary = work.path().join(format!("seek-O{level}"));
            let compiled = Command::new(&rustc)
                .args(["--edition=2021", "-C", &format!("opt-level={level}")])
                .arg(&rust_source)
                .arg("-o")
                .arg(&binary)
                .output()?;
            assert!(compiled.status.success(), "{:?}", compiled);
            let path = work.path().join(format!("file-O{level}"));
            let mut input = fs::OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .open(&path)?;
            input.write_all(b"12345678")?;
            input.seek(SeekFrom::Start(0))?;
            let observed = Command::new(binary).stdin(Stdio::from(input)).output()?;
            assert!(observed.status.success(), "{:?}", observed);
            assert_eq!(fs::metadata(path)?.len(), 8);
        }
        println!(
            "Typed seek caller query {}, assembled File query {}, returning paths query {}",
            plan.evidence["query_hash"], evidence["query_hash"], proof["query_hash"]
        );
        Ok(())
    }
}
