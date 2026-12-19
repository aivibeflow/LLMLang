//! Check the shipped File boundary up to exact provider admission.
use super::{native, native_record, validation, Operation, Package, Result};
use crate::{dependent_syscall, hash, obligations::{self, ResolvedCall}, primitive_contracts, publication,
    syscall_contracts, Program, Server, ServerError};
use llmlang_spg::{canonical_ast::{file_release::FileRelease, PackageCall}, semantic_identity::SemanticFunction,
    structure::{receiver_type, CopyPolicy, MemberType, ReceiverMode, ResourceProfile},
    structure_layout::{ByteOrder, ExactLayout, TargetAbiProfile},
    unified_imports::{self, Import, ImportType}};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block, Expr, ExprCall, Pat, Stmt};

fn call_name(call: &ExprCall) -> Option<String> {
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    (path.qself.is_none() && path.path.leading_colon.is_none())
        .then(|| native::call_spelling(&path.path))
}

fn local(statement: &Stmt) -> Option<(&syn::Ident, &Expr)> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let Pat::Ident(pattern) = &local.pat else {
        return None;
    };
    let init = local.init.as_ref()?;
    (pattern.subpat.is_none() && pattern.by_ref.is_none() && init.diverge.is_none())
        .then_some((&pattern.ident, init.expr.as_ref()))
}

/// Keep the exact acquire and flag-query shapes separate. The flag query
/// borrows the duplicate; a negative flag result still owns that duplicate.
pub(crate) fn check_acquisition(signature: &Value, source: &str) -> Result<()> {
    let Some((file, ReceiverMode::Owned)) = receiver_type(&signature["result"]["result"][0]) else {
        return Err(validation(
            "File stdio requires the exact owned result declaration",
        ));
    };
    let block: Block = syn::parse_str(source).map_err(validation)?;
    let [acquire, flags, negative, mode, reject, success] = block.stmts.as_slice() else {
        return Err(validation(
            "File stdio must acquire once and inspect the resulting descriptor",
        ));
    };
    let Some((stream, Expr::Match(selected))) = local(acquire) else {
        return Err(validation("File stdio must match its owned acquisition"));
    };
    let [success_arm, failure_arm] = selected.arms.as_slice() else {
        return Err(validation(
            "File stdio requires success and failure acquisition outcomes",
        ));
    };
    let (Pat::TupleStruct(success_pattern), Pat::TupleStruct(failure_pattern)) =
        (&success_arm.pat, &failure_arm.pat)
    else {
        return Err(validation(
            "File stdio acquisition must select the matching owner or error",
        ));
    };
    let (Some(Pat::Ident(acquired)), Some(Pat::Ident(error))) =
        (success_pattern.elems.first(), failure_pattern.elems.first())
    else {
        return Err(validation(
            "File stdio acquisition requires named outcome bindings",
        ));
    };
    let (acquired, error) = (&acquired.ident, &error.ident);
    let expected_success: syn::Arm = parse_quote!(Ok(#acquired) => #acquired,);
    let expected_failure: Pat = syn::parse_quote!(Err(#error));
    if success_arm.to_token_stream().to_string() != expected_success.to_token_stream().to_string()
        || failure_arm.pat.to_token_stream().to_string()
            != expected_failure.to_token_stream().to_string()
        || failure_arm.guard.is_some()
        || !failure_arm.attrs.is_empty()
        || !matches!(returned_error(&failure_arm.body), Some(Expr::Match(errors))
            if matches!(errors.expr.as_ref(), Expr::Path(path) if path.path.is_ident(error)))
    {
        return Err(validation(
            "File stdio acquisition must move the owner and return the acquisition error",
        ));
    }
    let Expr::Call(call) = selected.expr.as_ref() else {
        return Err(validation(
            "File stdio must acquire its descriptor through the resource boundary",
        ));
    };
    if call_name(call).as_deref() != Some("resource::acquire") {
        return Err(validation(
            "File stdio must acquire its descriptor through the resource boundary",
        ));
    }
    Operation::Acquire.validate(call)?;
    let (duplicate, _) = Operation::unsafe_call(&call.args[1])
        .ok_or_else(|| validation("missing exact File duplicate"))?;
    if call_name(duplicate).as_deref() != Some("syscalls::fcntl") {
        return Err(validation(
            "File stdio requires exact syscalls.fcntl duplication",
        ));
    }
    let fd = Operation::integer_literal(&duplicate.args[0])
        .filter(|fd| *fd <= 2)
        .ok_or_else(|| validation("File stdio requires the selected standard descriptor"))?;
    let access_mode = if fd == 0 { 0_i64 } else { 1_i64 };
    let access = if fd == 0 { "ReadOnly" } else { "WriteOnly" };
    let Expr::Struct(record) = &call.args[0] else {
        unreachable!("validated acquire record")
    };
    if native_record::exact_path(&record.path).as_deref() != Some(file) {
        return Err(validation(
            "File acquisition uses a different record pin from its return type",
        ));
    }
    let field = record
        .fields
        .first()
        .filter(|_| record.fields.len() == 1)
        .ok_or_else(|| validation("File acquisition requires its exact access initializer"))?;
    if !matches!(&field.member, syn::Member::Named(name) if name == "access")
        || !matches!(&field.expr, Expr::Path(path) if path.path.segments.last().is_some_and(|item| item.ident == access))
    {
        return Err(validation(
            "File acquisition access does not match the selected descriptor",
        ));
    }
    let Some((flag_name, expression)) = local(flags) else {
        return Err(validation("File stdio requires a flag result binding"));
    };
    let expected: Expr = parse_quote!(unsafe {
        syscalls::fcntl(resource::get(&#stream) as U32, 3u32, 0u64)
    } as I64);
    if expression.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "File stdio requires F_GETFL on a shared loan of the duplicate",
        ));
    }
    let Stmt::Expr(Expr::If(negative), _) = negative else {
        return Err(validation(
            "File stdio must keep the error path after flag lookup",
        ));
    };
    let negative_test: Expr = parse_quote!(#flag_name < 0i64);
    if negative.cond.to_token_stream().to_string() != negative_test.to_token_stream().to_string()
        || negative.else_branch.is_some()
        || !returns_error(&negative.then_branch)
    {
        return Err(validation(
            "File stdio must return its flag error with cleanup pending",
        ));
    }
    let Some((mode_name, mode_value)) = local(mode) else {
        return Err(validation("File stdio requires a named access mode"));
    };
    let expected_mode: Expr = parse_quote!(#flag_name & 3i64);
    let Stmt::Expr(Expr::If(reject), _) = reject else {
        return Err(validation(
            "File stdio requires the owned access rejection branch",
        ));
    };
    let wanted = syn::LitInt::new(&format!("{access_mode}i64"), stream.span());
    let condition: Expr = parse_quote!(#flag_name & 0x200000i64 != 0i64
        || (#mode_name != #wanted && #mode_name != 2i64));
    let result: Expr = parse_quote!(Ok(#stream));
    if mode_value.to_token_stream().to_string() != expected_mode.to_token_stream().to_string()
        || reject.cond.to_token_stream().to_string() != condition.to_token_stream().to_string()
        || reject.else_branch.is_some()
        || !returns_error(&reject.then_branch)
        || !matches!(success, Stmt::Expr(expression, None)
            if expression.to_token_stream().to_string() == result.to_token_stream().to_string())
    {
        return Err(validation(
            "File stdio must reject incompatible access and move the successful owner",
        ));
    }
    Ok(())
}

fn returned_error(expression: &Expr) -> Option<&Expr> {
    let Expr::Return(exiting) = expression else {
        return None;
    };
    let Expr::Call(call) = exiting.expr.as_deref()? else {
        return None;
    };
    if call_name(call).as_deref() != Some("Err") || call.args.len() != 1 {
        return None;
    }
    call.args.first()
}

fn returns_error(block: &Block) -> bool {
    matches!(block.stmts.as_slice(), [Stmt::Expr(expression, _)] if returned_error(expression).is_some())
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
    Ok(record.name == "stdlib.File"
        && record.cleanup.as_deref() == Some("dispose")
        && record
            .resource
            .is_some_and(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor))
}

pub(crate) fn check_cleanup(source: &str) -> Result<()> {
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
    if Operation::release_source(&release.args[1]).as_deref() != Some("syscalls::close") {
        return Err(validation(
            "File cleanup requires a single exact syscalls.close call",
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
    let exact_release = quote!(resource::release(self, |#descriptor| unsafe { syscalls::close(#descriptor) }));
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
    let declaration = native_record::declaration(package, pin)?;
    let resource = declaration.resource.as_ref()
        .filter(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor)
        .ok_or_else(|| validation("File release requires a Linux descriptor resource"))?;
    if declaration.copy_policy != CopyPolicy::Forbidden || !declaration.fields.iter().any(|field| {
        field.name == resource.field && matches!(&field.kind, MemberType::Scalar(kind) if kind == "I32")
    }) {
        return Err(validation("File release requires a noncopyable record with a signed descriptor slot"));
    }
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
    let declaration = native_record::declaration(package, &operation.record_impl_hash)?;
    if candidate.named_text.is_none() || !has_file_cleanup_receiver(package, &signature.typed)?
        || declaration.name.rsplit_once('.').map(|(package, _)| package) != Some(owner.name.as_str())
    {
        return Err(validation("staged File release requires its owning File and exact named signature"));
    }
    let ownership = check_cleanup_helper(package, &signature.typed)?;
    let cleanup_name = format!("{}.dispose", declaration.name);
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
    let mut stored = package.tables["verification_obligations"].values().filter(|row| {
        row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
    });
    if stored.next() != Some(obligation) || stored.next().is_some() {
        return Err(validation("staged File release differs from its exact stored obligation"));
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
    let proposed = cleanup_candidate(caller, &candidate, &reference, import)?;
    let (direct, requirements) = obligations::from_ir(&proposed.package())?;
    if !direct.is_empty() || requirements != BTreeMap::from([(
        candidate.impl_hash.clone(), BTreeSet::from([reference.clone()]),
    )]) {
        return Err(validation("File release verification references differ from the exact retained call"));
    }
    let mut members = publication::verification_members(server, &proposed, target, &BTreeSet::from([candidate.impl_hash.as_str()]))?;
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
    let close_result = super::affine::checked_release::check_close_status(&close_body, &raw.callee_impl_hash)?;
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

/// Build the isolated verification root for a refused change set using its proposed import.
fn cleanup_candidate(caller: &Program, candidate: &SemanticFunction, reference: &PackageCall, import: Import) -> Result<Program> {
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
