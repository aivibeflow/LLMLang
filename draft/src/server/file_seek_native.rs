//! Native comparison of the typed File.seek caller and its exact Linux resource closure.

pub(super) mod admission;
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
    wrapper: SemanticFunction,
    projection: crate::scoped_emission::Projection,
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
    if (candidate.arch.as_str(), candidate.os.as_str()) != target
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
    let local = owner.package();
    let declaration =
        crate::native_resource::linux_descriptor(&local, &operation.record_impl_hash, &owner.name)?;
    let slot = declaration
        .resource
        .ok_or_else(|| validation("missing seek descriptor slot"))?;
    let (named, source_body) =
        llmlang_spg::named_function_text::NamedFunctionText::from_file_seek_field(
            source,
            signature,
            operation.lseek.clone(),
            &slot.field,
        )
        .map_err(validation)?;
    let empty = crate::changes::contract_identity(
        &owner.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if source_body != candidate.canonical_body
        || candidate
            .named_text
            .as_ref()
            .is_some_and(|text| *text != named)
        || candidate.provided_contract_hash != empty
        || operation.lseek.required_contract_hash != empty
    {
        return Err(validation(
            "typed File seek differs from its checked source or rule-free contracts",
        ));
    }

    operation.check_types(&local).map_err(validation)?;
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, crate::syscall_contracts::descriptor_owner()?, ImportType::NativePackage)
        .map_err(validation)?;
    let mut pins = crate::unified_resolution::RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, &import)?.ok_or_else(|| {
        pins.missing
            .unwrap_or_else(|| validation("missing selected lseek publication"))
    })?;
    let role = crate::syscall_contracts::DescriptorUse::SEEK.reviewed_role(&operation.lseek.qualified_interface)
        .ok_or_else(|| validation("missing reviewed descriptor seek provider"))?;
    crate::syscall_contracts::check_descriptor(provider, &operation.lseek, role)?;
    let selected =
        publication::select_package_binding(provider, &operation.lseek, &operation.lseek.qualified_interface, target)?;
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
                && evidence["conditional_seek"]["rule"]["syscall"] == role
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
    let projection = crate::scoped_emission::projection(
        &linked, row, role, &primitive.callee_impl_hash,
    )?;
    projection.check_block(&emitted_wrapper)?;
    let wrapper_hash = wrapper_hash(&primitive, &emitted_wrapper)?;

    let catalog = Server::native_catalog(owner)?;
    let (_, cleanup) = catalog
        .get(&crate::native_resource::cleanup_name(
            &local,
            &operation.record_impl_hash,
        )?)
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
    let mut returning_paths = operation.cases.origins.iter().filter_map(|arm| {
        let outcome = arm.above_maximum.as_ref()?;
        Some(json!({"case": format!("oversized_{}", arm.from.to_ascii_lowercase()),
            "calls": 0, "outcome": outcome, "descriptor": "preserved"}))
    }).collect::<Vec<_>>();
    returning_paths.extend([
        json!({"case": "checked_provider_error", "calls": 1, "outcome": "propagated", "descriptor": "preserved"}),
        json!({"case": "negative_word", "calls": 1, "outcome": "ordered_domain_error", "descriptor": "preserved"}),
        json!({"case": "nonnegative_word", "calls": 1, "outcome": "U64", "descriptor": "preserved"}),
    ]);
    let mut evidence = json!({
        "status": "CHECKED_NATIVE_CALLER_COMPARISON", "caller_impl_hash": candidate.impl_hash,
        "caller_body_hash": candidate.body_hash, "function_signature_hash": candidate.function_signature_hash,
        "source_hash": hash(&("llmlang-typed-file-seek-source/v1", &owner.manifest, &signature.typed, source))?,
        "record_impl_hash": operation.record_impl_hash, "layout_hash": release.layout.layout_hash(),
        "cleanup_implementation": cleanup, "selected_cleanup": checked_cleanup["selected_cleanup"],
        "lseek": call, "primitive": primitive, "provider_inputs": inputs, "provider_premise": premise,
        "primitive_obligation": stored, "candidate_call_compatibility": caller_obligation,
        "provider_lowering_hash": wrapper_hash, "caller_rust": item.to_token_stream().to_string(),
        "returning_paths": returning_paths,
        "kernel_effect_scope": "shared_open_file_description_only_under_the_provider_premise",
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-typed-file-seek-native-comparison/v1",
        &evidence
    ))?);
    Ok(NativeFileSeek {
        candidate: candidate.clone(),
        wrapper,
        projection,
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

fn wrapper_hash(primitive: &ResolvedCall, actual: &Block) -> Result<String> {
    let tokens = actual.to_token_stream().to_string();
    hash(&(
        "llmlang-file-seek-checked-provider-emission/v1",
        primitive,
        tokens,
    ))
}

fn emit(candidate: &SemanticFunction, operation: &FileSeek, call: &ResolvedCall) -> Result<ItemFn> {
    let name = native::source_symbol(&candidate.impl_hash);
    let file = native_record::symbol(&operation.record_impl_hash);
    let from = native_constant::symbol(&operation.origin_type);
    let error = native_constant::symbol(&operation.error_type);
    let provider = native::source_symbol(&call.callee_impl_hash);
    let origins = operation.cases.origins.iter().map(|arm| {
        let variant = format_ident!("{}", arm.from);
        let word = arm.word;
        if let (Some(maximum), Some(rejected)) = (arm.maximum, &arm.above_maximum) {
            let rejected = format_ident!("{rejected}");
            quote!(#from::#variant(offset) => {
                if offset > #maximum { return Ok(Err(#error::#rejected)); }
                (offset as i64, #word)
            },)
        } else {
            quote!(#from::#variant(offset) => (offset, #word),)
        }
    });
    let errors = operation.cases.errno.iter().map(|arm| {
        let variant = format_ident!("{}", arm.variant);
        let values = &arm.values;
        quote!(#(#values)|* => #error::#variant,)
    });
    let otherwise = format_ident!("{}", operation.cases.otherwise);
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

/// Bind the assembled item to the selected provider and canonical cases.
fn check_item(
    candidate: &SemanticFunction,
    operation: &FileSeek,
    call: &ResolvedCall,
    item: &ItemFn,
) -> Result<()> {
    let expected = emit(candidate, operation, call)?;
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
        self.projection.check_item(wrapper)?;
        if self.evidence["provider_lowering_hash"]
            != wrapper_hash(&self.primitive, &wrapper.block)?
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
        let field = native_record::field_ident(&self.operation.descriptor_field)?;
        let expected: syn::ImplItemFn = parse_quote!(
            pub fn __llmlang_resource_get(&self) -> i32 {
                self.#field
            }
        );
        if getter.len() != 1
            || getter[0].to_token_stream().to_string() != expected.to_token_stream().to_string()
        {
            return Err(validation(
                "assembled File seek must borrow exactly the selected descriptor field",
            ));
        }
        // The assembled caller and getter establish exactly one read on
        // calling paths. The reviewed provider supplies the non-consuming effect.
        let cases = &self.operation.cases;
        let calls = cases.origins.iter().map(|_| {
            Some(llmlang_spg::structure::ReceiverMode::Shared)
        });
        let guards = cases.origins.iter().filter(|arm| arm.maximum.is_some()).map(|_| None);
        crate::native_resource::affine::check_borrowed_exits(
            self.layout.declaration_hash(), calls.chain(guards),
        )?;
        Ok(
            json!({"status": "CHECKED_ASSEMBLED_NATIVE_COMPARISON", "caller_query_hash": self.evidence["query_hash"],
            "layout_hash": self.layout.layout_hash(), "cleanup_implementation": self.cleanup,
            "query_hash": hash(&("llmlang-file-seek-assembled-comparison/v1", &self.evidence["query_hash"],
                &self.cleanup, getter[0].to_token_stream().to_string(), caller.to_token_stream().to_string(),
                wrapper.to_token_stream().to_string()))?}),
        )
    }
}
