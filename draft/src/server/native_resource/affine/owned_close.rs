//! Conditional call evidence for the privately emitted owned Linux File close.

use super::{checked_release, AcquisitionOutcome, AdmittedAcquisition, Checker, Error};
use crate::{
    changes, hash, native,
    native_resource::stdio_shape,
    obligations::{self, ResolvedCall},
    primitive_contracts, publication, syscall_contracts, validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{file_release::FileRelease, owned_file_close_requirement, PackageCall},
    semantic_identity::SemanticFunction,
    structure_layout::ExactLayout,
    unified_imports::{self, ImportType},
    Manifest,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, File, Ident, Item, ItemFn, ItemMod};

/// Exact File cleanup and syscall selections replayed for the owned caller.
pub(crate) struct NativeClose {
    candidate: SemanticFunction,
    manifest: Manifest,
    pub call: ResolvedCall,
    pub cleanup: String,
    pub release: stdio_shape::NativeRelease,
    cleanup_body: FileRelease,
    cleanup_evidence: Value,
    provider: Value,
    publication_inputs: Value,
}

impl NativeClose {
    /// Reproduce the call obligation from the exact selected close.
    pub(crate) fn obligation(&self) -> Result<(String, Value)> {
        obligations::compatibility_row(
            &self.manifest,
            &self.candidate.impl_hash,
            &self.candidate.provided_contract_hash,
            &self.call.required_contract_hash,
            &self.call,
        )
    }

    /// Emit the owned File operation using the replayed provider.
    pub(crate) fn item(&self) -> Result<ItemFn> {
        emit(&self.candidate, &self.call.callee_impl_hash)
    }

    /// Return the exact conditional syscall catalog used by this operation.
    pub(crate) fn assumption(&self) -> Result<&str> {
        pin(&self.provider["correspondence"]["catalog_digest"])
    }

    /// Check the complete placed item against the same selections used to derive its obligation.
    pub(crate) fn check_assembled(&self, file: &File, public: bool) -> Result<Value> {
        let evidence = Evidence {
            manifest: &self.manifest,
            file,
            layout: &self.release.layout,
            selection: &self.cleanup_evidence["selected_cleanup"],
            cleanup: &self.cleanup,
            cleanup_body: &self.cleanup_body,
            resolved_close: &self.call,
            resolved_raw: &self.release.raw,
            provider: &self.cleanup_evidence["provider"],
            replayed: &self.provider,
            publication_inputs: &self.publication_inputs,
        }
        .check_assembled(&self.candidate, public)?;
        if evidence["row"] != self.obligation()?.1 {
            return Err(validation(
                "assembled owned close differs from its derived obligation",
            ));
        }
        Ok(evidence)
    }
}

/// Derive the candidate's call and exact cleanup without recursively lowering the owning package.
pub(crate) fn derive(
    server: &Server,
    owner: &Program,
    candidate: SemanticFunction,
) -> Result<NativeClose> {
    candidate.validate().map_err(validation)?;
    if (candidate.arch.as_str(), candidate.os.as_str()) != native::LINUX_X86_64 {
        return Err(validation("owned close requires its Linux x86-64 target"));
    }
    let package = owner.package();
    let record = pin(&candidate.canonical_body["body"]["receiver"]["record_impl_hash"])?;
    let declaration = crate::native_resource::linux_descriptor(&package, record, &owner.name)?;
    if declaration
        .resource
        .is_none_or(|slot| candidate.canonical_body["body"]["field"] != slot.field)
    {
        return Err(validation(
            "owned close differs from the declared descriptor slot",
        ));
    }
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, crate::syscall_contracts::descriptor_owner()?, ImportType::NativePackage)
        .map_err(validation)?;
    if import.version.is_none() {
        return Err(validation("owned close requires its exact syscall import"));
    }
    let error = pin(&candidate.canonical_body["body"]["error"]["constant_hash"])?;
    stdio_shape::require_unit_variants(
        &package,
        error,
        &[
            "PermissionDenied",
            "Interrupted",
            "StorageFull",
            "Unsupported",
            "Other",
        ],
    )?;
    let catalog = Server::native_catalog(owner)?;
    let cleanup = catalog
        .get(&crate::native_resource::cleanup_name(&package, record)?)
        .ok_or_else(|| validation("missing selected File cleanup"))?
        .select(native::LINUX_X86_64, &package.tables["functions"])?
        .1;
    let cleanup_row = &package.tables["functions"][cleanup];
    let cleanup_body =
        FileRelease::from_body(&cleanup_row["canonical_body"]).map_err(validation)?;
    let (replay, release) =
        stdio_shape::replay_staged(server, owner, &package, cleanup, cleanup_row)?
            .ok_or_else(|| validation("missing verified File cleanup"))?;
    let release = release.ok_or_else(|| validation("missing selected File cleanup layout"))?;

    let reference = owned_file_close_requirement(&candidate.canonical_body)
        .map_err(validation)?
        .ok_or_else(|| validation("missing owned close package requirement"))?;
    // Explicit close consumes the same owned descriptor as implicit cleanup.
    // Compare retained contracts before lookup as well as resolved bindings
    // below. A changed requirement cannot be repaired by selecting the same body.
    if reference != cleanup_body.close {
        return Err(validation(
            "owned close and File cleanup select different close bindings",
        ));
    }
    let proposed = stdio_shape::close_candidate(owner, &candidate, &reference, import.clone())?;
    let (direct, requirements) = obligations::from_ir(&proposed.package())?;
    if !direct.is_empty()
        || requirements
            != BTreeMap::from([(
                candidate.impl_hash.clone(),
                BTreeSet::from([reference.clone()]),
            )])
    {
        return Err(validation(
            "owned close must carry exactly one package call",
        ));
    }
    let mut members = publication::verification_requirement(
        server, owner, &proposed, native::LINUX_X86_64, &candidate.impl_hash, &reference,
    )?;
    let key = (candidate.impl_hash.clone(), reference.clone());
    let resolved = ResolvedCall {
        callee_impl_hash: members
            .links
            .remove(&key)
            .ok_or_else(|| validation("missing linked owned close"))?,
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: Some(
            members
                .dependent_bindings
                .remove(&key)
                .ok_or_else(|| validation("missing exact owned close binding"))?,
        ),
    };
    if resolved != release.close {
        return Err(validation(
            "owned close and File cleanup select different close bindings",
        ));
    }
    let (_, provider) = server
        .active_unified(&reference.package_slot)?
        .filter(|(id, _)| members.providers.contains(*id))
        .ok_or_else(|| validation("missing reached owned close publication"))?;
    let role = crate::syscall_contracts::DescriptorUse::RELEASE.call_role(&reference).map_err(validation)?;
    crate::syscall_contracts::check_descriptor(provider, &reference, role)?;
    let publication_inputs = provider.publication_inputs()?;
    if import.version.as_deref() != publication_inputs["version_hash"].as_str() {
        return Err(validation(
            "owned close requires its pinned syscall publication",
        ));
    }
    let provider_package = server.combined_package(provider)?;
    let close = resolved.callee_impl_hash.as_str();
    let raw = release.raw.callee_impl_hash.as_str();
    let reachable = BTreeSet::from([close, raw]);
    let calls = BTreeMap::from([(close, vec![raw])]);
    let boundaries =
        primitive_contracts::resolve(&provider_package, &reachable, &calls, native::LINUX_X86_64)?;
    let records = server.review_scoped_transfers(
        provider,
        &provider_package,
        &reachable,
        &boundaries.rows,
    )?;
    let replayed = records
        .get(close)
        .ok_or_else(|| validation("missing replayed owned close provider"))?;

    let empty = changes::contract_identity(
        &owner.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if candidate.provided_contract_hash != empty
        || resolved.required_contract_hash != empty
        || candidate.canonical_body["body"]["receiver"]["record_impl_hash"]
            != release.layout.declaration_hash()
    {
        return Err(validation(
            "owned close requires the selected File and its exact rule-free contract",
        ));
    }
    Ok(NativeClose {
        candidate,
        manifest: owner.manifest.clone(),
        call: resolved,
        cleanup: cleanup.to_owned(),
        release,
        cleanup_body,
        cleanup_evidence: replay,
        provider: replayed.clone(),
        publication_inputs,
    })
}

/// Replay the persisted operation, requiring exactly the freshly derived obligation.
pub(crate) fn replay_staged(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<NativeClose> {
    let candidate = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let plan = derive(server, owner, candidate)?;
    let package = owner.package();
    stdio_shape::check_staged_obligation(&package, &plan.cleanup, &plan.cleanup_evidence)?;
    let (_, obligation) = plan.obligation()?;
    stdio_shape::check_call_obligation(
        &package,
        implementation,
        &obligation,
        "owned close differs from its exact stored obligation",
    )?;
    Ok(plan)
}

/// Generate the owned close with its ordinary implementation symbol.
pub(crate) fn emit(candidate: &SemanticFunction, provider: &str) -> Result<ItemFn> {
    candidate.validate().map_err(validation)?;
    let body = &candidate.canonical_body["body"];
    if body["kind"] != "file_close" {
        return Err(validation("expected an explicit File close candidate"));
    }
    let name = native::source_symbol(&candidate.impl_hash);
    let provider = native::source_symbol(provider);
    let record = format_ident!("Record_{}", pin(&body["receiver"]["record_impl_hash"])?);
    let error = format_ident!("Constant_{}", pin(&body["error"]["constant_hash"])?);
    let arms: Vec<llmlang_spg::canonical_ast::file_transfer::ErrnoArm> =
        serde_json::from_value(body["errno"].clone())?;
    let arms = arms.iter().map(|arm| {
        let codes = arm.values.iter().map(|value| {
            syn::LitInt::new(
                &format!("{}i64", value.unsigned_abs()),
                proc_macro2::Span::call_site(),
            )
        });
        let variant = format_ident!("{}", arm.variant);
        quote::quote!(#(-#codes)|* => #error::#variant,)
    });
    Ok(parse_quote! {
        pub(crate) fn #name(mut file: #record) -> Result<Result<(), #error>, LlmlangError> {
            let mut status = 0i64;
            file.__llmlang_resource_release_checked(|fd| {
                status = #provider(fd as u32)?;
                Ok(status)
            })?;
            if status < 0i64 {
                return Ok(Err(match status { #(#arms)* _ => #error::Other, }));
            }
            Ok(Ok(()))
        }
    })
}

/// Find the unique inline module that directly owns the exact File resource.
fn record_owner(file: &File, record: &str) -> Result<usize> {
    llmlang_spg::check_hash(record).map_err(validation)?;
    let resource = format_ident!("llmlang_resource_{record}");
    let mut owner = None;
    for (index, item) in file.items.iter().enumerate() {
        let Item::Mod(ItemMod {
            content: Some((_, items)),
            ..
        }) = item
        else {
            continue;
        };
        for item in items {
            if matches!(item, Item::Mod(inner) if inner.ident == resource && inner.content.is_some())
                && owner.replace(index).is_some()
            {
                return Err(validation("ambiguous assembled File owner"));
            }
        }
    }
    owner.ok_or_else(|| validation("missing assembled File owner"))
}

/// Exact source-independent inputs from cold File cleanup and provider replay.
pub(crate) struct Evidence<'a> {
    pub manifest: &'a Manifest,
    pub file: &'a File,
    pub layout: &'a ExactLayout,
    pub selection: &'a Value,
    pub cleanup: &'a str,
    pub cleanup_body: &'a FileRelease,
    pub resolved_close: &'a ResolvedCall,
    pub resolved_raw: &'a ResolvedCall,
    pub provider: &'a Value,
    pub replayed: &'a Value,
    pub publication_inputs: &'a Value,
}

impl Evidence<'_> {
    /// Recover the exact function placed in the File module before checking the release.
    pub(crate) fn check_assembled(
        &self,
        candidate: &SemanticFunction,
        public: bool,
    ) -> Result<Value> {
        candidate.validate().map_err(validation)?;
        let owner = record_owner(self.file, self.layout.declaration_hash())?;
        let name = native::source_symbol(&candidate.impl_hash);
        let mut checked = None;
        for (index, item) in self.file.items.iter().enumerate() {
            let direct = match item {
                Item::Mod(module) => module.content.as_ref().map_or(&[][..], |(_, items)| items),
                _ => std::slice::from_ref(item),
            };
            for item in direct {
                let Item::Fn(item) = item else { continue };
                if item.sig.ident == name && (index != owner || checked.replace(item).is_some()) {
                    return Err(validation("owned close has no unique assembled File owner"));
                }
            }
        }
        let Item::Mod(module) = &self.file.items[owner] else {
            return Err(validation("missing assembled File owner"));
        };
        self.check(
            candidate,
            checked.ok_or_else(|| validation("missing assembled owned close"))?,
            &module.ident,
            public,
        )
    }

    /// Bind the separately checked owned caller and its affine exits to its own call obligation.
    fn check(
        &self,
        candidate: &SemanticFunction,
        item: &ItemFn,
        module: &Ident,
        public: bool,
    ) -> Result<Value> {
        let named = candidate
            .named_text
            .as_ref()
            .and_then(|text| text.scalar_signature.as_deref())
            .ok_or_else(|| validation("owned File close requires named source and signature"))?;
        llmlang_spg::resolve_function_signature(
            self.manifest,
            &candidate.function_signature_hash,
            named,
        )
        .map_err(validation)?;
        let node = &candidate.canonical_body["body"];
        let reference: PackageCall = serde_json::from_value(node["close"]["reference"].clone())?;
        let record = self.layout.declaration_hash();
        let type_hash = self.layout.type_hash().map_err(validation)?;
        if (candidate.arch.as_str(), candidate.os.as_str()) != native::LINUX_X86_64
            || node["kind"] != "file_close"
            || node["receiver"]["record_impl_hash"] != record
            || self.selection["impl_hash"] != self.cleanup
            || self.selection["type_hash"] != type_hash
            || self.selection["layout_hash"] != self.layout.layout_hash()
            || self.cleanup_body.record_impl_hash != record
            || node["field"] != self.cleanup_body.field
            || reference != self.cleanup_body.close
        {
            return Err(validation(
                "owned close requires the selected File and its exact close interface",
            ));
        }
        let close = self.resolved_close;
        let raw = self.resolved_raw;
        let binding = close
            .binding
            .as_ref()
            .ok_or_else(|| validation("missing owned File close binding"))?;
        let version = pin(&self.publication_inputs["version_hash"])?;
        let inputs =
            obligations::dependent_provider_inputs(version, &self.publication_inputs["imports"])?;
        let prior = &self.provider;
        let reviewed = &prior["provider_evidence"];
        let effect = &reviewed["correspondence"]["conditional_descriptor"];
        let empty = changes::contract_identity(
            self.manifest,
            "function",
            &Value::Null,
            std::iter::empty(),
        )?;
        if candidate.provided_contract_hash != empty
            || close.required_contract_hash != empty
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
            || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
            || binding.interface.name != reference.qualified_interface
            || binding.interface.interface_hash != reference.required_interface_hash
            || binding.interface.required_contract_hash != reference.required_contract_hash
            || close.required_contract_hash != reference.required_contract_hash
            || binding.interface.version_hash != version
            || binding.provider_inputs_hash.as_deref() != Some(inputs.as_str())
            || prior["status"] != "CONDITIONAL"
            || prior["caller_impl_hash"] != self.cleanup
            || prior["call_compatibility"]["status"] != "CHECKED_CONDITIONAL"
            || prior["release"] != serde_json::to_value(close)?
            || prior["primitive_call"] != serde_json::to_value(raw)?
            || reviewed != self.replayed
            || reviewed["status"] != "CONDITIONAL"
            || reviewed["implementation_hash"] != close.callee_impl_hash
            || syscall_contracts::reviewed_edge(raw)?.is_none_or(|primitive| {
                effect["primitive_implementation_hash"] != primitive.callee_impl_hash
            })
            || !syscall_contracts::is_recorded_close_effect(effect)?
        {
            return Err(validation(
                "owned close requires the exact rule-free and conditionally reviewed close closure",
            ));
        }

        checked_release::check_native(self.file, self.cleanup, self.cleanup_body, close)?;
        let raw_return = checked_release::check_native_close(
            self.file,
            &close.callee_impl_hash,
            &raw.callee_impl_hash,
        )?;
        if prior["checked_close_return"]["body_check_hash"] != raw_return {
            return Err(validation(
                "owned close provider differs from its verified Rust return",
            ));
        }
        let emitted = check_item(candidate, &close.callee_impl_hash, item, public)?;
        let (obligation_hash, row) = obligations::compatibility_row(
            self.manifest,
            &candidate.impl_hash,
            &candidate.provided_contract_hash,
            &empty,
            close,
        )?;
        let primitive = reviewed["primitive_contract_hash"]
            .as_str()
            .and_then(|value| value.strip_prefix("sha256:"))
            .ok_or_else(|| validation("missing reviewed raw close contract digest"))?;
        llmlang_spg::check_hash(primitive).map_err(validation)?;
        let query = json!({
            "target": native::LINUX_X86_64, "obligation": row,
            "body_hash": candidate.body_hash, "function_signature_hash": candidate.function_signature_hash,
            "file": {"record": record, "type": type_hash, "layout": self.layout.layout_hash()},
            "close": close, "raw": raw, "close_inputs": self.publication_inputs,
            "close_query": pin(&reviewed["query_hash"])?,
            "close_catalog": pin(&reviewed["correspondence"]["catalog_digest"])?,
            "primitive_contract": reviewed["primitive_contract_hash"],
            "cleanup_query": pin(&prior["query_hash"])?,
            "cleanup_rust_query": pin(&prior["rust_comparison"]["query_hash"])?,
            "close_rust_return_check": raw_return,
            "caller_module": module.to_string(),
            "caller_rust_hash": hash(&("llmlang-owned-close-rust/v1", &emitted))?,
            "paths": returning_paths()?,
            "trusted_operations": ["Rust owned move and Drop", "exclusive borrow", "core::mem::replace", "I32 to U32 conversion"],
        });
        Ok(json!({
            "status": "CHECKED_CONDITIONAL", "method": "owned_close_case_split",
            "row": row, "obligation_hash": obligation_hash, "query": query,
            "query_hash": hash(&("llmlang-owned-close-compatibility/v2", &query))?,
        }))
    }
}

/// Read a checked evidence identity before including it in the owned query.
fn pin(value: &Value) -> Result<&str> {
    let pin = value
        .as_str()
        .ok_or_else(|| validation("missing exact owned close evidence identity"))?;
    llmlang_spg::check_hash(pin).map_err(validation)?;
    Ok(pin)
}

/// Match the full emitted caller, including its result channels and exact resolved provider.
fn check_item(
    candidate: &SemanticFunction,
    provider: &str,
    item: &ItemFn,
    public: bool,
) -> Result<String> {
    let name = native::source_symbol(&candidate.impl_hash);
    let node = &candidate.canonical_body["body"];
    let provider = native::source_symbol(provider);
    let record = format_ident!("Record_{}", pin(&node["receiver"]["record_impl_hash"])?);
    let error = format_ident!("Constant_{}", pin(&node["error"]["constant_hash"])?);
    let visibility: syn::Visibility = if public {
        parse_quote!(pub)
    } else {
        parse_quote!(pub(crate))
    };
    let expected: ItemFn = parse_quote! {
        #visibility fn #name(mut file: #record) -> Result<Result<(), #error>, LlmlangError> {
            let mut status = 0i64;
            file.__llmlang_resource_release_checked(|fd| {
                status = #provider(fd as u32)?;
                Ok(status)
            })?;
            if status < 0i64 {
                return Ok(Err(match status {
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                }));
            }
            Ok(Ok(()))
        }
    };
    let emitted = item.to_token_stream().to_string();
    if emitted != expected.to_token_stream().to_string() {
        return Err(validation(
            "emitted owned close differs from the checked ownership and statuses",
        ));
    }
    Ok(emitted)
}

/// Check the moved owner and the consumed slot on each returning status class.
fn returning_paths() -> Result<Vec<Value>> {
    let descriptor = AdmittedAcquisition {
        kind: "LinuxFileDescriptor",
    };
    let rejected = |error| validation(format!("owned File close transition: {error:?}"));
    let range = [0, i32::MAX].map(u32::try_from);
    let [Ok(min), Ok(max)] = range else {
        return Err(validation(
            "owned File descriptor range cannot be passed to close",
        ));
    };
    let mut paths = vec![json!({
        "entry": "vacant", "exit": "vacant", "close_attempts": 0, "drop_close_attempts": 0,
        "descriptor_argument": null, "status": null, "result": {"ok": "Unit"},
    })];
    for (statuses, verdict) in [
        (json!({"min": 0, "max": i64::MAX}), json!({"ok": "Unit"})),
        (json!([-1, -13, -30]), json!({"error": "PermissionDenied"})),
        (json!([-4]), json!({"error": "Interrupted"})),
        (json!([-28, -122]), json!({"error": "StorageFull"})),
        (json!([-38, -95]), json!({"error": "Unsupported"})),
        (
            json!({"negative_except": [-1, -4, -13, -28, -30, -38, -95, -122]}),
            json!({"error": "Other"}),
        ),
    ] {
        let mut checker = Checker::default();
        checker.enter_scope();
        checker
            .acquire(&descriptor, AcquisitionOutcome::Acquired("argument"))
            .map_err(rejected)?;
        let resource = checker.use_binding("argument").map_err(rejected)?;
        checker.enter_scope();
        checker.move_to("argument", "file").map_err(rejected)?;
        if checker.use_binding("argument") != Err(Error::Unavailable)
            || checker.use_binding("file").map_err(rejected)? != resource
        {
            return Err(validation(
                "owned File close did not move its exact argument",
            ));
        }
        checker
            .finish("file", resource, super::Disposition::Consumed)
            .map_err(rejected)?;
        if checker.use_binding("file") != Err(Error::Unavailable)
            || checker.consume("file", descriptor.kind) != Err(Error::Unavailable)
        {
            return Err(validation(
                "owned File close left a usable or retryable owner",
            ));
        }
        checker.exit_scope().map_err(rejected)?;
        checker.exit_scope().map_err(rejected)?;
        paths.push(json!({
            "entry": "owned", "exit": "vacant", "close_attempts": 1, "drop_close_attempts": 0,
            "descriptor_argument": [min, max], "status": statuses, "result": verdict,
        }));
    }
    Ok(paths)
}
