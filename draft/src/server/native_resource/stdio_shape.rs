//! Check the shipped File boundary up to exact provider admission.
use super::{native, native_record, validation, Operation, Package, Result};
use crate::{dependent_syscall, hash, obligations::{self, ResolvedCall}, primitive_contracts, publication,
    syscall_contracts, Program, Server, ServerError};
use llmlang_spg::{canonical_ast::{file_release::FileRelease, PackageCall}, semantic_identity::SemanticFunction,
    structure::{receiver_type, MemberType, ReceiverMode, ResourceProfile},
    structure_layout::{ByteOrder, ExactLayout, TargetAbiProfile},
    unified_imports::{self, Import, ImportType}};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Block, Expr, Pat, Stmt};

/// Check the source projection against the File declaration and selected unit enums.
pub(crate) fn check_acquisition(package: &Package, signature: &Value, source: &str) -> Result<Value> {
    let checked = llmlang_spg::canonical_ast::file_acquisition::project_source(signature, source).map_err(validation)?;
    let record = super::descriptor(package, &checked.record_impl_hash, ResourceProfile::LinuxFileDescriptor)?;
    if !record.fields.iter().any(|field| field.name == "access" && matches!(&field.kind,
        MemberType::Constant { constant_hash } if constant_hash == &checked.access_constant_hash))
    {
        return Err(validation("File acquisition requires its exact access type"));
    }
    let access = if checked.standard_descriptor == 0 { "ReadOnly" } else { "WriteOnly" };
    require_unit_variants(package, &checked.access_constant_hash, &[access])?;
    require_unit_variants(package, &checked.error_constant_hash, &[
        "InvalidAccess", "PermissionDenied", "Interrupted", "StorageFull", "Unsupported", "Other",
    ])?;
    Ok(json!({
        "record_impl_hash": checked.record_impl_hash,
        "error_constant_hash": checked.error_constant_hash,
        "access_constant_hash": checked.access_constant_hash,
        "source_hash": hash(&("llmlang-stdio-acquisition-source/v1", &package.manifest.language_version,
            &package.manifest.language_component_registry_digest, signature, &checked.text))?,
        "duplicate_operands": [checked.standard_descriptor, 1030, 3],
        "status_operands": [{"resource": "owned_duplicate", "borrow": "shared"}, 3, 0],
        "requested_access": u32::from(checked.standard_descriptor != 0),
    }))
}

/// Require each constructor to belong to the pinned enum and carry no payload.
pub(super) fn require_unit_variants(package: &Package, pin: &str, required: &[&str]) -> Result<()> {
    use llmlang_spg::constant::Declaration;

    let Declaration::Enum { variants, .. } = crate::native_constant::declaration(package, pin)? else {
        return Err(validation("File stdio requires exact enum constructors"));
    };
    if !required.iter().all(|name| variants.iter().any(|variant| variant.name == *name && variant.payload.is_empty())) {
        return Err(validation("File stdio requires exact unit variants in the pinned enums"));
    }
    Ok(())
}

pub(crate) fn has_file_cleanup_receiver(package: &Package, signature: &Value) -> Result<bool> {
    let Some([receiver]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Ok(false);
    };
    let Some((pin, ReceiverMode::Exclusive)) = receiver_type(&receiver["type"]) else {
        return Ok(false);
    };
    if receiver["name"] != "self" || signature["result"] != "Unit" {
        return Ok(false);
    }
    let record = native_record::declaration(package, pin)?;
    Ok(record.cleanup.is_some()
        && record
            .resource
            .is_some_and(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor))
}

pub(crate) fn check_cleanup(source: &str, reference: &PackageCall) -> Result<()> {
    super::require_consuming_cleanup(&serde_json::json!({"canonical_body": source}))?;
    let block: Block = syn::parse_str(source).map_err(validation)?;
    let release = match block.stmts.first() {
        Some(Stmt::Expr(Expr::Call(call), _)) => Some(call),
        Some(Stmt::Local(local)) => local
            .init
            .as_ref()
            .and_then(|init| match init.expr.as_ref() {
                Expr::Call(call) => Some(call),
                _ => None,
            }),
        _ => None,
    }
    .ok_or_else(|| validation("missing exact File release"))?;
    let path = llmlang_spg::linux_review::path(syscall_contracts::DescriptorUse::RELEASE.call_role(reference).map_err(validation)?).map_err(validation)?;
    if Operation::release_source(&release.args[1]).as_deref() != Some(crate::native::call_spelling(&path).as_str()) {
        return Err(validation(
            "File cleanup requires a single exact close call",
        ));
    }
    // The exact source comparison excludes closure modifiers, annotations and attributes
    // while permitting a consistent rename of the bound descriptor.
    let Expr::Closure(closure) = &release.args[1] else {
        return Err(validation("missing exact File release callback"));
    };
    let Some(Pat::Ident(descriptor)) = closure.inputs.first() else {
        return Err(validation("missing exact File release descriptor parameter"));
    };
    let descriptor = &descriptor.ident;
    let exact_release = quote!(resource::release(self, |#descriptor| unsafe { #path(#descriptor) }));
    let assigned = quote!({ let _ = #exact_release; }).to_string();
    let discarded = quote!({ #exact_release; }).to_string();
    let authored = block.to_token_stream().to_string();
    if authored != assigned && authored != discarded {
        return Err(validation("File cleanup requires the exact unmodified release callback"));
    }
    Ok(())
}

/// Check the actual record helper for the exact exclusive File receiver.
pub(crate) fn check_cleanup_helper(package: &Package, signature: &Value) -> Result<Value> {
    let Some((pin, ReceiverMode::Exclusive)) = receiver_type(&signature["parameters"][0]["type"]) else {
        return Err(validation("File release requires the exact exclusive receiver"));
    };
    check_descriptor_helper(package, pin, ResourceProfile::LinuxFileDescriptor)
}

/// Verify the exact owner slot and emitted take. This does not check the release callback.
pub(crate) fn check_descriptor_helper(
    package: &Package, pin: &str, profile: ResourceProfile,
) -> Result<Value> {
    let declaration = super::descriptor(package, pin, profile)?;
    let resource = declaration.resource.as_ref().expect("checked descriptor");
    let field = native_record::field_ident(&resource.field)?;
    let emitted = native_record::resource_release_method(&field);
    super::affine::release::check_emitted(pin, &field, &emitted)
}

/// Attach exact provider evidence to a File cleanup candidate that still requires an ownership proof.
pub(crate) fn with_close_selection(server: &Server, caller: &Program, mut error: ServerError) -> ServerError {
    let Some(report) = error.verification.as_deref_mut().and_then(|value| value.get_mut("file_cleanup")) else {
        return error;
    };
    report["provider"] = match close_selection(server, caller, report) {
        Ok((evidence, _, _)) => evidence,
        Err(reason) => json!({"status": "REJECTED", "code": reason.code, "message": reason.message}),
    };
    error
}

/// Attach the selected conditional providers and check ownership at all acquisition exits.
pub(crate) fn with_acquisition_selection(server: &Server, caller: &Program, mut error: ServerError) -> ServerError {
    let Some(report) = error.verification.as_deref_mut().and_then(|value| value.get_mut("file_acquisition")) else {
        return error;
    };
    match fcntl_selection(server, caller, report) {
        Ok((provider, _, _, _)) => {
            report["ownership"] = match acquisition_ownership(server, caller, report, &provider) {
                Ok(evidence) => {
                    report["status"] = json!("REQUIRES_NATIVE_LOWERING");
                    error.message = "File acquisition requires checked native lowering".into();
                    report["native"] = match acquisition_native(caller, report, &provider, &evidence) {
                        Ok(lowering) => {
                            report["status"] = json!("REQUIRES_EXECUTABLE_ADMISSION");
                            error.message = "File acquisition requires executable admission".into();
                            lowering
                        }
                        Err(reason) => json!({"status": "REJECTED", "code": reason.code, "message": reason.message}),
                    };
                    evidence
                }
                Err(reason) => json!({"status": "REJECTED", "code": reason.code, "message": reason.message}),
            };
            report["provider"] = provider;
        }
        Err(reason) => {
            report["provider"] = json!({"status": "REJECTED", "code": reason.code, "message": reason.message});
        }
    }
    error
}

/// Check the File constructor shape before emitting an acquisition comparison.
fn acquisition_native(caller: &Program, request: &Value, provider: &Value, ownership: &Value) -> Result<Value> {
    let source = &request["source"];
    let record = source["record_impl_hash"].as_str().ok_or_else(|| validation("missing acquisition record"))?;
    let access = source["access_constant_hash"].as_str().ok_or_else(|| validation("missing acquisition access type"))?;
    let record = native_record::declaration(&caller.package(), record)?;
    let resource = record.resource.as_ref().ok_or_else(|| validation("missing File resource slot"))?;
    if record.fields.len() != 2 || !record.parents.is_empty() || !record.fields.iter().any(|field| {
        field.name == "access" && field.name != resource.field
            && matches!(&field.kind, MemberType::Constant { constant_hash } if constant_hash == access)
    }) {
        return Err(validation("File acquisition requires a descriptor and exact access initializer"));
    }
    super::affine::stdio_rust::comparison(request, provider, ownership)
}

/// Replay the matching File disposal and bind its selected close effect to the acquisition exits.
fn acquisition_ownership(server: &Server, caller: &Program, request: &Value, provider: &Value) -> Result<Value> {
    let catalog = Server::native_catalog(caller)?;
    let record = request["source"]["record_impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing acquisition declaration"))?;
    let local = caller.package();
    let binding = catalog
        .get(&super::cleanup_name(&local, record)?)
        .ok_or_else(|| validation("File acquisition requires its selected associated cleanup"))?;
    let (_, implementation) = binding.select(native::LINUX_X86_64, &caller.tables["functions"])?;
    let row = &caller.tables["functions"][implementation];
    let Some((replay, Some(native))) = replay_staged(server, caller, &local, implementation, row)? else {
        return Err(validation("File acquisition requires the checked associated cleanup"));
    };
    check_staged_obligation(&local, implementation, &replay)?;
    let evidence = &replay["provider"];
    if replay["retained_import"] != request["retained_import"]
        || evidence["release"]["binding"]["provider_inputs_hash"] != provider["fcntl"]["binding"]["provider_inputs_hash"]
        || serde_json::to_value(&native.raw)? != provider["primitive_call"]
        || request["source"]["record_impl_hash"] != native.layout.declaration_hash()
    {
        return Err(validation("File acquisition and cleanup require the same exact File and syscall publications"));
    }
    let cleanup = json!({
        "selection": replay["selected_cleanup"],
        "close": evidence["release"],
        "obligation_hash": evidence["call_compatibility"]["obligation_hash"],
        "query_hash": evidence["query_hash"],
    });
    super::affine::stdio::check_exits(request, provider, &cleanup)
}

/// Resolve both fcntl uses through the owning package pin and the reviewed raw primitive.
fn fcntl_selection(server: &Server, caller: &Program, request: &Value)
    -> Result<(Value, ResolvedCall, ResolvedCall, crate::scoped_emission::Projection)>
{
    let import: Import = serde_json::from_value(request["retained_import"].clone())?;
    let reference: PackageCall = serde_json::from_value(request["required_fcntl"].clone())?;
    let role = syscall_contracts::DescriptorUse::COMMAND.call_role(&reference).map_err(validation)?;
    let candidate: SemanticFunction = serde_json::from_value(request["canonical_candidate"].clone())?;
    candidate.validate().map_err(validation)?;
    let operation = llmlang_spg::canonical_ast::file_acquisition::FileAcquisition::from_body(&candidate.canonical_body)
        .map_err(validation)?;
    let source = &request["source"];
    let named = candidate.named_text.as_ref().ok_or_else(|| validation("missing named File acquisition candidate"))?;
    let signature = llmlang_spg::resolve_function_signature(&caller.manifest, &candidate.function_signature_hash,
        named.scalar_signature.as_deref().ok_or_else(|| validation("missing File acquisition prototype"))?)
        .map_err(validation)?;
    let source_hash = hash(&("llmlang-stdio-acquisition-source/v1", &caller.manifest.language_version,
        &caller.manifest.language_component_registry_digest, &signature.typed, &named.text))?;
    if import.library != crate::syscall_contracts::descriptor_owner()? || import.kind != ImportType::NativePackage || import.version.is_none()
        || reference.package_slot != import.library || !llmlang_spg::linux_review::matches(&reference, role)
        || operation.fcntl != reference || source["record_impl_hash"] != operation.record_impl_hash
        || source["access_constant_hash"] != operation.access_constant_hash || source["error_constant_hash"] != operation.error_constant_hash
        || source["source_hash"] != source_hash
        || source["duplicate_operands"] != json!([operation.standard_descriptor, 1030, 3])
        || source["status_operands"] != json!([{"resource": "owned_duplicate", "borrow": "shared"}, 3, 0])
        || source["requested_access"] != u32::from(operation.standard_descriptor != 0)
        || request["provided_contract_hash"] != candidate.provided_contract_hash
        || request["target"] != json!(native::LINUX_X86_64)
        || (candidate.arch.as_str(), candidate.os.as_str()) != native::LINUX_X86_64
    {
        return Err(validation("File acquisition requires the exact retained fcntl import"));
    }
    let mut pins = crate::unified_resolution::RequiredPins::default();
    pins.path.push(caller.name.clone());
    let (_, provider) = pins.select(server, caller, &import)?
        .ok_or_else(|| pins.missing.expect("unresolved exact fcntl pin"))?;
    let target = native::LINUX_X86_64;
    crate::syscall_contracts::check_descriptor(provider, &reference, role)?;
    let selected = publication::select_package_binding(provider, &reference, &reference.qualified_interface, target)?;
    let implementation = selected.implementation_hash;
    let inputs = provider.publication_inputs()?;
    let binding = selected.resolved_dependent_binding(target, &inputs)?;
    let row = &provider.tables["functions"][implementation];
    if binding.interface.interface_hash != reference.required_interface_hash
        || binding.interface.required_contract_hash != reference.required_contract_hash
        || row["provided_contract_hash"] != reference.required_contract_hash
    {
        return Err(validation("File acquisition requires the exact selected fcntl contract and interface"));
    }
    let raw_requirement = dependent_syscall::scoped_requirement(&row["canonical_body"])?
        .ok_or_else(|| validation("selected fcntl has no reviewed ordinary syscall body"))?;
    let members = publication::verification_members(server, provider, target, &BTreeSet::from([implementation]))?;
    let linked = server.combined_package(provider)?;
    let native_bindings = native::CallBindings {
        package_links: members.links, dependent_bindings: members.dependent_bindings, ..Default::default()
    };
    let raw = dependent_syscall::resolved_scoped_call(&linked, row, raw_requirement, &native_bindings)?;
    let (body, lowered_calls) = native::dependent_tail::lower(&linked, row, &native_bindings, target)?;
    if lowered_calls != BTreeSet::from([raw.clone()]) {
        return Err(validation("lowered fcntl differs from the checked raw call"));
    }
    let projection = crate::scoped_emission::projection(&linked, row, role, &raw.callee_impl_hash)?;
    let checked_return = projection.checked_result_hash(
        super::affine::stdio_rust::STATUS_DOMAIN, &raw.callee_impl_hash, &body,
    )?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let correspondence = dependent_syscall::ordinary_review(&linked, &function, &raw)?
        .ok_or_else(|| validation("missing approved fcntl correspondence"))?;
    if !syscall_contracts::has_stdio_fcntl_cases(&correspondence["conditional_descriptor"])? {
        return Err(validation("File acquisition requires the approved duplication and flag-query cases"));
    }
    let call = ResolvedCall { callee_impl_hash: implementation.into(),
        required_contract_hash: reference.required_contract_hash, binding: Some(binding) };
    Ok((json!({
        "status": "CONDITIONAL",
        "query_hash": hash(&("llmlang-stdio-fcntl-selection/v1", &request["source"], &request["target"],
            &candidate.impl_hash, &request["provided_contract_hash"], &reference.package_slot, &import, &call, &raw, &correspondence,
            &checked_return))?,
        "caller_impl_hash": candidate.impl_hash,
        "fcntl": call,
        "primitive_call": raw,
        "correspondence": correspondence,
        "checked_return_hash": checked_return,
    }), call, raw, projection))
}

/// Reconstruct the exact ordinary request from the stored acquisition row and owner.
fn acquisition_request(owner: &Program, package: &Package, implementation: &str, row: &Value) -> Result<Value> {
    let candidate = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let named = candidate.named_text.as_ref().ok_or_else(|| validation("missing named File acquisition"))?;
    let operation = llmlang_spg::canonical_ast::file_acquisition::FileAcquisition::from_body(&row["canonical_body"])
        .map_err(validation)?;
    let empty = crate::changes::contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty())?;
    super::linux_descriptor(package, &operation.record_impl_hash, &owner.name)?;
    if candidate.provided_contract_hash != empty {
        return Err(validation(
            "ordinary descriptor acquisition requires a rule-free contract",
        ));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let projection = check_acquisition(package, &signature.typed, &named.text)?;
    let imports = unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, &operation.fcntl.package_slot, ImportType::NativePackage)
        .map_err(validation)?;
    Ok(json!({"source": projection, "canonical_candidate": candidate, "required_fcntl": operation.fcntl,
        "retained_import": import, "provided_contract_hash": empty, "target": native::LINUX_X86_64}))
}

/// Derive the acquisition's single scoped fcntl edge before writing proof rows.
pub(crate) fn acquisition_call(server: &Server, owner: &Program, package: &Package, implementation: &str, row: &Value) -> Result<ResolvedCall> {
    let request = acquisition_request(owner, package, implementation, row)?;
    fcntl_selection(server, owner, &request).map(|(_, call, _, _)| call)
}

/// Retain the acquisition inputs independently replayed from its exact owner and dependency closure.
pub(crate) struct NativeAcquisition {
    pub projection: crate::scoped_emission::Projection,
    pub item: syn::ItemFn,
    pub source: Value,
    pub call: ResolvedCall,
    pub raw: ResolvedCall,
    pub checked_return_hash: String,
    pub ownership_query_hash: String,
    pub descriptor_catalog: String,
    pub cleanup: String,
    pub cleanup_evidence: Value,
}

/// Admit native acquisition only with the exact stored fcntl and cleanup obligations.
pub(crate) fn replay_acquisition(server: &Server, owner: &Program, package: &Package, implementation: &str, row: &Value) -> Result<NativeAcquisition> {
    let request = acquisition_request(owner, package, implementation, row)?;
    let (provider, call, raw, projection) = fcntl_selection(server, owner, &request)?;
    let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing File acquisition contract"))?;
    let (_, obligation) = obligations::compatibility_row(&package.manifest, implementation, contract, &call.required_contract_hash, &call)?;
    check_call_obligation(package, implementation, &obligation, "File acquisition differs from its exact stored obligation")?;
    let ownership = acquisition_ownership(server, owner, &request, &provider)?;
    let evidence = acquisition_native(owner, &request, &provider, &ownership)?;
    let item = syn::parse_str(evidence["rust_source"].as_str().ok_or_else(|| validation("missing checked acquisition Rust"))?)
        .map_err(validation)?;
    let cleanup = ownership["cleanup"]["selection"]["impl_hash"].as_str()
        .ok_or_else(|| validation("missing selected acquisition cleanup"))?.to_owned();
    let checked_return_hash = provider["checked_return_hash"].as_str()
        .ok_or_else(|| validation("missing checked fcntl return path"))?.to_owned();
    let ownership_query_hash = ownership["query_hash"].as_str()
        .ok_or_else(|| validation("missing checked acquisition ownership query"))?.to_owned();
    let descriptor_catalog = provider["correspondence"]["catalog_digest"].as_str()
        .ok_or_else(|| validation("missing approved acquisition catalog"))?.to_owned();
    Ok(NativeAcquisition { projection, item, source: request["source"].clone(), call, raw, checked_return_hash,
        ownership_query_hash, descriptor_catalog, cleanup, cleanup_evidence: ownership["cleanup"].clone() })
}

/// Inputs the native emitter may use after replaying the selected File cleanup.
pub(crate) struct NativeRelease {
    pub layout: ExactLayout,
    pub close: ResolvedCall,
    pub raw: ResolvedCall,
    pub close_return_hash: String,
}

/// Recheck a staged File release using its owning package and the current exact dependency closure.
pub(crate) fn replay_staged(
    server: &Server, owner: &Program, package: &Package, key: &str, row: &Value,
) -> Result<Option<(Value, Option<NativeRelease>)>> {
    let Some(reference) = FileRelease::close_requirement(&row["canonical_body"]).map_err(validation)? else {
        return Ok(None);
    };
    let candidate = SemanticFunction::from_row(key, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let operation = FileRelease::from_body(&candidate.canonical_body).map_err(validation)?;
    let declaration = super::linux_descriptor(package, &operation.record_impl_hash, &owner.name)?;
    if candidate.named_text.is_none()
        || !has_file_cleanup_receiver(package, &signature.typed)?
        || declaration
            .resource
            .as_ref()
            .is_none_or(|r| r.field != operation.field)
    {
        return Err(validation("staged File release requires its owning File and exact named signature"));
    }
    let ownership = check_cleanup_helper(package, &signature.typed)?;
    let cleanup_name = super::cleanup_name(package, &operation.record_impl_hash)?;
    let mut selected = None;
    let mut selected_layout = None;
    for binding in owner.tables["bindings"].values().filter(|binding| binding["impl_hash"] == key) {
        let interface = binding["interface_hash"].as_str().ok_or_else(|| validation("missing File cleanup interface"))?;
        if package.tables["interfaces"][interface]["name"] != cleanup_name {
            continue;
        }
        let version = binding["version_hash"].as_str().ok_or_else(|| validation("missing File cleanup binding version"))?;
        let target = llmlang_spg::target_scope(binding).map_err(validation)?;
        let layout = selected_file_layout(package, version, &declaration.name, target)?;
        if selected.is_some() || layout.declaration_hash() != operation.record_impl_hash
            || package.tables["interfaces"][interface]["public_contract_hash"] != candidate.provided_contract_hash
        {
            return Err(validation("File cleanup requires its selected structure revision and exact public contract"));
        }
        selected = Some(json!({
            "interface_hash": interface,
            "impl_hash": key,
            "version_hash": version,
            "public_contract_hash": candidate.provided_contract_hash,
            "type_hash": layout.type_hash().map_err(validation)?,
            "layout_hash": layout.layout_hash(),
            "target_abi_profile": layout.target_abi_profile(),
        }));
        selected_layout = Some(layout);
    }
    let imports = unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, &reference.package_slot, ImportType::NativePackage)
        .map_err(validation)?;
    let mut request = json!({
        "status": "STAGED",
        "canonical_candidate": candidate,
        "retained_import": import,
        "required_release": reference,
        "ownership": ownership,
    });
    if let Some(selection) = selected {
        request["selected_cleanup"] = selection;
    }
    let (evidence, close, raw) = close_selection(server, owner, &request)?;
    if evidence["call_compatibility"]["status"] != "CHECKED_CONDITIONAL" {
        return Err(validation("staged File release requires exact checked conditional compatibility"));
    }
    let native = selected_layout.map(|layout| -> Result<_> {
        let close_return_hash = evidence["checked_close_return"]["body_check_hash"].as_str()
            .ok_or_else(|| validation("missing checked native close return"))?.to_owned();
        Ok(NativeRelease { layout, close, raw, close_return_hash })
    }).transpose()?;
    request["provider"] = evidence;
    Ok(Some((request, native)))
}

/// Reject a missing, substituted or extra call obligation in the owning workspace.
pub(crate) fn check_staged_obligation(package: &Package, implementation: &str, replay: &Value) -> Result<()> {
    let obligation = &replay["provider"]["call_compatibility"]["row"];
    check_call_obligation(package, implementation, obligation, "staged File release differs from its exact stored obligation")
}

/// Match the required call compatibility row against the only stored row for this implementation.
pub(super) fn check_call_obligation(package: &Package, implementation: &str, obligation: &Value, message: &str) -> Result<()> {
    let mut stored = package.tables["verification_obligations"].values().filter(|row| {
        row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
    });
    if stored.next() != Some(obligation) || stored.next().is_some() {
        return Err(validation(message));
    }
    Ok(())
}

/// Recover the ABI layout selected by the owning version for a Linux File cleanup.
pub(crate) fn selected_file_layout(
    package: &Package, version: &str, name: &str, target: native::Target<'_>,
) -> Result<ExactLayout> {
    if target != native::LINUX_X86_64 {
        return Err(validation("File cleanup binding requires exact Linux x86-64 scope"));
    }
    let profile = TargetAbiProfile { abi: llmlang_spg::LINUX_X86_64_C_ABI.into(), version: 1 };
    let key = profile.binding_key(version, name).map_err(validation)?;
    let binding = package.tables["structure_bindings"].get(&key)
        .ok_or_else(|| validation("File cleanup requires a selected exact structure type"))?;
    let type_hash = binding["type_hash"].as_str().ok_or_else(|| validation("missing selected File type"))?;
    let layout_hash = package.tables["structure_types"].get(type_hash)
        .and_then(|row| row["layout_hash"].as_str())
        .ok_or_else(|| validation("missing selected File layout"))?;
    let layout = crate::changes::exact_layouts(package, &[])?.remove(layout_hash)
        .ok_or_else(|| validation("missing checked File layout"))?;
    let declaration = native_record::declaration(package, layout.declaration_hash())?;
    if declaration.fields.iter().any(|field| layout.field_byte_order(&field.name) != ByteOrder::Host
        || layout.nested_layout_hash(&field.name).is_some())
        || !declaration.parents.is_empty()
    {
        return Err(validation("native File cleanup requires a flat host-order layout"));
    }
    Ok(layout)
}

/// Replay the selected ordinary close body's exact obligation and conditional syscall premise.
fn close_selection(server: &Server, caller: &Program, request: &Value) -> Result<(Value, ResolvedCall, ResolvedCall)> {
    let import: Import = serde_json::from_value(request["retained_import"].clone())?;
    let reference: PackageCall = serde_json::from_value(request["required_release"].clone())?;
    let target = native::LINUX_X86_64;
    let candidate: SemanticFunction = serde_json::from_value(request["canonical_candidate"].clone())?;
    candidate.validate().map_err(validation)?;
    let operation = FileRelease::from_body(&candidate.canonical_body).map_err(validation)?;
    let ownership = &request["ownership"];
    if operation.close != reference || (candidate.arch.as_str(), candidate.os.as_str()) != target
        || ownership["status"] != "CHECKED_HELPER" || ownership["record_impl_hash"] != operation.record_impl_hash
        || ownership["field"] != operation.field
    {
        return Err(validation("File release candidate differs from its checked ownership or retained close requirement"));
    }
    let proposed = close_candidate(caller, &candidate, &reference, import)?;
    let (direct, requirements) = obligations::from_ir(&proposed.package())?;
    if !direct.is_empty() || requirements != BTreeMap::from([(
        candidate.impl_hash.clone(), BTreeSet::from([reference.clone()]),
    )]) {
        return Err(validation("File release verification references differ from the exact retained call"));
    }
    let mut members = publication::verification_requirement(
        server, caller, &proposed, target, &candidate.impl_hash, &reference,
    )?;
    let key = (candidate.impl_hash.clone(), reference.clone());
    let close = members.links.remove(&key).ok_or_else(|| validation("missing linked File release"))?;
    let binding = members.dependent_bindings.remove(&key)
        .ok_or_else(|| validation("missing exact File release binding"))?;
    let (_, provider) = server.active_unified(&reference.package_slot)?
        .filter(|(id, _)| members.providers.contains(*id))
        .ok_or_else(|| validation("missing reached File release publication"))?;
    let close = close.as_str();
    let row = provider.tables["functions"].get(close).ok_or_else(|| validation("missing reached close implementation"))?;
    if binding.interface.name != reference.qualified_interface
        || binding.interface.interface_hash != reference.required_interface_hash
        || binding.interface.required_contract_hash != reference.required_contract_hash
        || row["provided_contract_hash"] != reference.required_contract_hash
    {
        return Err(validation("File cleanup requires the exact selected close contract and interface"));
    }
    let raw_requirement = dependent_syscall::scoped_requirement(&row["canonical_body"])?
        .ok_or_else(|| validation("selected close has no reviewed ordinary syscall body"))?;
    let linked = server.combined_package(provider)?;
    let native_bindings = native::CallBindings {
        package_links: members.links, dependent_bindings: members.dependent_bindings, ..Default::default()
    };
    let raw = dependent_syscall::resolved_scoped_call(&linked, row, raw_requirement, &native_bindings)?;
    let (close_body, lowered_calls) = native::dependent_tail::lower(&linked, row, &native_bindings, target)?;
    if lowered_calls != BTreeSet::from([raw.clone()]) {
        return Err(validation("lowered close differs from the checked raw call"));
    }
    let projection = crate::scoped_emission::release_projection(
        &linked, row, &reference.qualified_interface, &raw.callee_impl_hash,
    )?;
    projection.check_block(&close_body)?;
    let close_result = super::affine::checked_release::close_status_hash(&close_body, &raw.callee_impl_hash)?;
    let reachable = BTreeSet::from([close, raw.callee_impl_hash.as_str()]);
    let edges = BTreeMap::from([(close, vec![raw.callee_impl_hash.as_str()])]);
    let primitive = primitive_contracts::resolve(&linked, &reachable, &edges, target)?;
    let mut checked = server.review_scoped_transfers(provider, &linked, &reachable, &primitive.rows)?;
    let evidence = checked.remove(close).ok_or_else(|| validation("missing conditional close evidence"))?;
    if !syscall_contracts::is_recorded_close_effect(&evidence["correspondence"]["conditional_descriptor"])? {
        return Err(validation("File cleanup requires the exact conditional close effect"));
    }
    let release = ResolvedCall { callee_impl_hash: close.into(),
        required_contract_hash: reference.required_contract_hash, binding: Some(binding) };
    let rust = super::affine::checked_release::comparison(&candidate, &operation, &release, ownership)?;
    let compatibility = super::affine::file_close::compatibility(&caller.manifest, &candidate, &release,
        &rust, &evidence, &close_result)?;
    Ok((json!({
        "status": "CONDITIONAL",
        "query_hash": hash(&("llmlang-file-cleanup-provider/v6", request, &compatibility, &raw, &evidence, &rust, &close_result))?,
        "caller_body_hash": candidate.body_hash,
        "caller_impl_hash": candidate.impl_hash,
        "release": release,
        "call_compatibility": compatibility,
        "primitive_call": raw,
        "provider_evidence": evidence,
        "checked_close_return": {"if_raw_returns": "Ok(I64)", "body_check_hash": close_result},
        "rust_comparison": rust,
    }), release, raw))
}

/// Build an isolated close verification root using the proposal's exact import.
pub(super) fn close_candidate(caller: &Program, candidate: &SemanticFunction, reference: &PackageCall, import: Import) -> Result<Program> {
    if import.library != reference.package_slot || import.kind != ImportType::NativePackage || import.version.is_none() {
        return Err(validation("File cleanup requires its exact retained native import"));
    }
    let mut package = Package::empty(caller.manifest.clone()).as_unified_profile().map_err(validation)?;
    package.tables.insert("imports".into(), unified_imports::to_rows(&[import], false).map_err(validation)?);
    package.tables.get_mut("functions").expect("unified functions table")
        .insert(candidate.impl_hash.clone(), serde_json::to_value(candidate)?);
    Ok(Program { name: caller.name.clone(), selection: Default::default(), manifest: package.manifest,
        tables: package.tables, unified: true })
}
