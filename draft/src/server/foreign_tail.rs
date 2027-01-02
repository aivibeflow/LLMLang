//! Direct, typed forwarding through a selected foreign declaration. The
//! external implementation is an assumption. The checked part is the entire
//! caller: one unsafe call on values or explicit record copies, returning the exact result.
use super::{changes, hash, native, obligations::{self, ResolvedCall}, publication,
    unified_native, validation, Package, Program, Result, Server};
use llmlang_spg::{abi_contract::foreign_layouts, canonical_ast::{foreign_tail::{self, Argument, Tail}, PackageCall},
    named_function_text::NamedFunctionText, semantic_identity::SemanticFunction,
    unified_imports::{self, ForeignDeclaration}, FunctionSignature, LINUX_X86_64_C_ABI};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == foreign_tail::KIND
}

fn check_contract(package: &Package, contract: &str) -> Result<()> {
    changes::check_exact_function_contract(package, contract)?;
    if contract != changes::contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty())? {
        return Err(validation("foreign tail requires a rule-free contract"));
    }
    Ok(())
}

fn check_requirement(package: &Package, caller: &FunctionSignature, tail: &Tail, provided: &str) -> Result<()> {
    check_contract(package, provided)?;
    let call = &tail.reference;
    changes::exact_package_requirement_admission(package)(call).map_err(validation)?;
    let required = package.function_signature(&package.tables["interfaces"][&call.required_interface_hash])
        .map_err(validation)?;
    if call.required_contract_hash != provided || required.typed["safety"] != "unsafe" {
        return Err(validation("foreign tail requires an explicit unsafe prototype and identical contract"));
    }
    tail.check_types(caller, &required).map_err(validation)?;
    tail.check_callback(package, &required).map_err(validation)?;
    Ok(())
}

// This is a package call even when the selected provider is itself a
// relay. Only the caller's own native import may supply its prototype.
fn requirement(package: &Package, owner: &str, name: &str) -> Result<PackageCall> {
    changes::qualified_call_reference(package, owner, name)?
        .ok_or_else(|| validation("foreign tail requires a native package import"))
}

pub(super) fn check_declaration(package: &Package, owner: &str, row: &Value) -> Result<()> {
    let tail = Tail::decode(&row["canonical_body"]).map_err(validation)?;
    if requirement(package, owner, &tail.reference.qualified_interface)? != tail.reference {
        return Err(validation("foreign tail differs from the caller's declared import"));
    }
    Ok(())
}

pub(super) fn author(
    package: &Package, owner: &str, signature: &FunctionSignature, source: &str,
    provided: &str, target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    if target != native::LINUX_X86_64 {
        return Err(validation("foreign tail requires exact Linux x86-64 scope"));
    }
    let name = llmlang_spg::named_function_text::foreign_tail::qualified_name(source).map_err(validation)?;
    let call = requirement(package, owner, &name)?;
    let (named, tail) = NamedFunctionText::from_foreign_tail(source, signature, call).map_err(validation)?;
    check_requirement(package, signature, &tail, provided)?;
    Ok((named, tail.body().map_err(validation)?))
}

pub(super) fn checked(package: &Package, row: &Value) -> Result<Tail> {
    let id = row["impl_hash"].as_str().ok_or_else(|| validation("missing foreign caller identity"))?;
    let caller = SemanticFunction::from_row(id, row).map_err(validation)?;
    let tail = Tail::decode(&caller.canonical_body).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || caller.named_text.as_ref().and_then(|text| text.scalar_signature.as_ref())
            != Some(&llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?)
    {
        return Err(validation("foreign caller scope or named prototype mismatch"));
    }
    check_requirement(package, &signature, &tail, &caller.provided_contract_hash)?;
    Ok(tail)
}

fn selected(package: &Package, tail: &Tail, edge: &ResolvedCall, target: native::Target<'_>) -> Result<()> {
    let call = &tail.reference;
    let binding = edge.binding.as_ref().ok_or_else(|| validation("missing foreign binding"))?;
    let callee = package.tables["functions"].get(&edge.callee_impl_hash)
        .ok_or_else(|| validation("missing selected foreign implementation"))?;
    let function = SemanticFunction::from_row(&edge.callee_impl_hash, callee).map_err(validation)?;
    if covers(callee) {
        // Intermediate relays pass existing values only. A loan or a
        // newly created trampoline requires its own direct boundary.
        let next = checked(package, callee)?;
        for hop in [tail, &next] {
            if !hop.callbacks.is_empty() || hop.parameters.iter().any(|ty| ty.get("borrow").is_some())
                || !hop.arguments.iter().all(|arg| matches!(arg, Argument::Binding { .. })) {
                return Err(validation("native relays require direct by-value arguments"));
            }
        }
    } else {
        ForeignDeclaration::from_body(&function.canonical_body).map_err(validation)?;
    }
    if target != native::LINUX_X86_64
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != target
        || !llmlang_spg::target_matches((binding.binding_arch.as_str(),binding.binding_os.as_str()), target)
        || !llmlang_spg::target_matches(llmlang_spg::target_scope(callee).map_err(validation)?, target)
        || binding.interface.name != call.qualified_interface
        || binding.interface.interface_hash != call.required_interface_hash
        || binding.interface.required_contract_hash != call.required_contract_hash
        || function.function_signature_hash != call.function_signature_hash
        || function.provided_contract_hash != call.required_contract_hash
        || edge.required_contract_hash != call.required_contract_hash
    {
        return Err(validation("foreign call requires the exact target, binding, contract and prototype"));
    }
    llmlang_spg::check_hash(&binding.interface.version_hash).map_err(validation)?;
    llmlang_spg::check_hash(binding.provider_inputs_hash.as_deref()
        .ok_or_else(|| validation("missing exact foreign provider inputs"))?).map_err(validation)?;
    check_contract(package, &function.provided_contract_hash)
}

// Recheck nested host geometry, copy permission and absence of implicit
// cleanup at lowering too, including for imported artifacts.
fn checked_layouts(owner: &Package, tail: &Tail) -> Result<llmlang_spg::abi_contract::ForeignLayouts> {
    let required = owner.tables["interfaces"].get(&tail.reference.required_interface_hash)
        .ok_or_else(|| validation("missing foreign tail requirement"))?;
    let signature = owner.function_signature(required).map_err(validation)?;
    let layouts = owner.foreign_layouts(LINUX_X86_64_C_ABI,
        signature.typed["parameters"].as_array().into_iter().flatten()
            .map(|p| &p["type"]).chain([&signature.typed["result"]])).map_err(validation)?;
    for pin in layouts.exact.keys() {
        let record = super::native_record::load(owner, pin)?;
        if record.resource.is_some() || record.cleanup.is_some() {
            return Err(validation("foreign tail cannot transfer resource or cleanup obligations"));
        }
    }
    Ok(layouts)
}

/// Read-only use, even for an exclusive input. No address crosses the
/// foreign edge. The export stub consumes this plan only after comparing
/// it with the typed body and the layouts of the selected declaration.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(super) struct RecordRead {
    pub parameter: usize,
    pub mode: llmlang_spg::structure::ReceiverMode,
    pub record: String,
    layout: String,
    pub size: u64,
    pub alignment: u64,
    lifetime: &'static str,
    alias: &'static str,
}

fn reads(package: &Package, tail: &Tail, receipt: &unified_native::ResolvedNativeImport) -> Result<Vec<RecordRead>> {
    use llmlang_spg::structure::{receiver_type, ReceiverMode};
    let layouts = checked_layouts(package, tail)?;
    if layouts.exact != receipt.layouts {
        return Err(validation("caller and provider require different record layouts"));
    }
    let mut plan = Vec::new();
    for (parameter, ty) in tail.parameters.iter().enumerate() {
        let Some((pin, mode)) = receiver_type(ty) else { continue };
        if mode == ReceiverMode::Owned { continue; }
        let layout = layouts.exact.get(pin).ok_or_else(|| validation("missing record read layout"))?;
        if layout.geometry().size == 0 {
            return Err(validation("borrowed C records require a nonempty extent"));
        }
        plan.push(RecordRead {
            parameter, mode, record:pin.into(), layout:layout.layout_hash().into(),
            size:layout.geometry().size, alignment:layout.geometry().alignment,
            lifetime:"copy_before_foreign_call",
            alias:if mode == ReceiverMode::Shared { "shared_reads" } else { "disjoint" },
        });
    }
    Ok(plan)
}

fn bind_reads(package: &Package, caller: &str, tail: &Tail, receipt: &mut unified_native::ResolvedNativeImport) -> Result<()> {
    for (slot, pin) in &tail.callbacks {
        let app = &package.tables["functions"][&pin.impl_hash];
        let signature = package.function_signature(app).map_err(validation)?;
        if let Some(record) = llmlang_spg::checked_callback::record_operand(&signature.typed) {
            let layout = receipt.layouts.get(record).ok_or_else(|| validation("missing callback layout"))?;
            let kind = format!("Structure<{record}:{}>", layout.layout_hash());
            let spelling = format!("CFunction<{kind},{kind}>");
            if !receipt.contract.callbacks.iter().any(|abi|
                abi.slot == llmlang_spg::abi_contract::CallbackSlot::Parameter(*slot) && abi.spelling == spelling)
            {
                return Err(validation("record callback differs from the selected ABI slot"));
            }
            receipt.record_callbacks.entry(caller.into()).or_default().insert(*slot, pin.clone());
        } else if llmlang_spg::checked_callback::pointer_shape(&signature.typed) {
            let kind = signature.typed["result"].as_str().ok_or_else(|| validation("missing pointer result"))?;
            let spelling = format!("CFunction<{kind},{kind}>");
            if !receipt.contract.callbacks.iter().any(|abi|
                abi.slot == llmlang_spg::abi_contract::CallbackSlot::Parameter(*slot) && abi.spelling == spelling)
            {
                return Err(validation("pointer callback differs from the selected ABI slot"));
            }
            receipt.pointer_callbacks.entry(caller.into()).or_default().insert(*slot, pin.clone());
        }
    }
    let plan = reads(package, tail, receipt)?;
    if !plan.is_empty() {
        receipt.record_reads.insert(caller.into(), plan);
    }
    Ok(())
}

pub(super) fn bind_native_reads(package: &Package, calls: &obligations::CallsByCaller,
    resolutions: &mut BTreeMap<String, unified_native::ResolvedNativeImport>, target: native::Target<'_>) -> Result<()> {
    for (caller, edges) in calls {
        let Some(row) = package.tables["functions"].get(caller).filter(|row| covers(row)) else { continue };
        let tail = checked(package, row)?;
        if tail.callbacks.is_empty() && !tail.parameters.iter().any(|ty| ty.get("borrow").is_some()) { continue; }
        let edge = edges.iter().find(|edge| edge.binding.is_some())
            .ok_or_else(|| validation("missing selected record copy edge"))?;
        selected(package, &tail, edge, target)?;
        let receipt = resolutions.get_mut(&edge.callee_impl_hash)
            .ok_or_else(|| validation("missing record copy provider"))?;
        bind_reads(package, caller, &tail, receipt)?;
    }
    Ok(())
}

pub(super) fn export_reads(package: &Package, caller: &str, output: &native::Output) -> Result<Vec<RecordRead>> {
    let row = &package.tables["functions"][caller];
    if !covers(row) { return Ok(Vec::new()); }
    let tail = checked(package, row)?;
    if !tail.parameters.iter().any(|ty| ty.get("borrow").is_some()) { return Ok(Vec::new()); }
    let edge = output.calls.get(caller).and_then(|edges| edges.iter().find(|edge| edge.binding.is_some()))
        .ok_or_else(|| validation("missing export copy edge"))?;
    let receipt = output.native_resolutions.get(&edge.callee_impl_hash)
        .ok_or_else(|| validation("missing export copy provider"))?;
    let plan = reads(package, &tail, receipt)?;
    if receipt.record_reads.get(caller) != Some(&plan) {
        return Err(validation("record read receipt differs from export"));
    }
    Ok(plan)
}

pub(super) fn lower(
    package: &Package, row: &Value, bindings: &native::CallBindings, target: native::Target<'_>,
) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let tail = checked(package, row)?;
    let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing foreign caller identity"))?;
    let key = (caller.to_owned(), tail.reference.clone());
    let edge = ResolvedCall {
        callee_impl_hash: bindings.package_links.get(&key).ok_or_else(|| validation("missing foreign link"))?.clone(),
        required_contract_hash: tail.reference.required_contract_hash.clone(),
        binding: bindings.dependent_bindings.get(&key).cloned(),
    };
    selected(package, &tail, &edge, target)?;
    let symbol = native::source_symbol(&edge.callee_impl_hash);
    let signature = package.function_signature(row).map_err(validation)?;
    checked_layouts(package, &tail)?;
    let parameter = |index: usize| {
        let name = signature.typed["parameters"][index]["name"].as_str()
            .ok_or_else(|| validation("missing foreign parameter name"))?;
        syn::parse_str::<syn::Ident>(name).map_err(validation)
    };
    let mut args = tail.arguments.iter().map(|arg| {
        Ok(match *arg {
            Argument::Binding { id } => {
                let name = parameter(id)?;
                syn::parse_quote!(#name)
            }
            Argument::BorrowCopy { id } => {
                let name = parameter(id)?;
                syn::parse_quote!(*#name)
            }
            Argument::Choice { condition, when_true, when_false } => {
                let test = parameter(condition)?;
                let yes = parameter(when_true)?;
                let no = parameter(when_false)?;
                syn::parse_quote!(if #test { #yes } else { #no })
            }
        })
    }).collect::<Result<Vec<syn::Expr>>>()?;
    let mut edges = BTreeSet::from([edge]);
    for (index, pin) in &tail.callbacks {
        let app = &package.tables["functions"][&pin.impl_hash];
        let typed = package.function_signature(app).map_err(validation)?.typed;
        let version = &package.manifest.language_version;
        let input = native::library_type(version, &typed["parameters"][0]["type"], true)?;
        let result = native::library_type(version, &typed["result"], false)?;
        let application = native::source_symbol(&pin.impl_hash);
        let invoke = if llmlang_spg::checked_callback::identity_shape(&typed) {
            quote::quote!(unsafe { #application(value) })
        } else { quote::quote!(#application(value)) };
        // Like a C export, this noncapturing entry has static code lifetime
        // and terminates on a checked error. No Rust unwind crosses the ABI.
        args.insert(*index, syn::parse_quote!({
            unsafe extern "C" fn invoke(value: #input) -> #result {
                match #invoke {
                    Ok(result) => result,
                    Err(_) => std::process::abort(),
                }
            }
            Some(invoke)
        }));
        edges.insert(ResolvedCall { callee_impl_hash:pin.impl_hash.clone(),
            required_contract_hash:pin.required_contract_hash.clone(), binding:None });
    }
    Ok((syn::parse_quote!({ unsafe { #symbol(#(#args),*) } }), edges))
}

/// Recompute the caller-owned obligation, the provider's own selection and
/// both layout sets at verification and commit. No scalar proof is assumed.
pub(super) fn verify(
    server: &Server, owner: &Package, row: &Value, provider: &Program, target: native::Target<'_>,
    reference: &PackageCall, inputs: &Value,
) -> Result<Value> {
    verify_hop(server, owner, row, provider, target, reference, inputs, &mut BTreeSet::new(), Staging::Verify)
}

#[derive(Clone, Copy)]
enum Staging { Verify, Build }

pub(super) fn replay_build(
    server: &Server, owner: &Package, row: &Value, provider: &Program, target: native::Target<'_>,
    reference: &PackageCall,
) -> Result<Value> {
    verify_hop(server, owner, row, provider, target, reference,
        &provider.publication_inputs()?, &mut BTreeSet::new(), Staging::Build)
}

fn verify_hop(
    server: &Server, owner: &Package, row: &Value, provider: &Program, target: native::Target<'_>,
    reference: &PackageCall, inputs: &Value, seen: &mut BTreeSet<(String,String)>, stage: Staging,
) -> Result<Value> {
    let tail = checked(owner, row)?;
    let version = Server::unified_version_hash(provider)?;
    let imports = unified_imports::from_rows(&owner.tables["imports"], true).map_err(validation)?;
    let pin = unified_imports::resolve_import(&imports, &reference.package_slot,
        unified_imports::ImportType::NativePackage).map_err(validation)?;
    if &tail.reference != reference || !provider.unified || provider.name != reference.package_slot
        || pin.version.as_deref() != Some(version) || provider.publication_inputs()? != *inputs
    {
        return Err(validation("foreign tail publication inputs changed"));
    }
    let chosen = publication::select_package_binding(provider, reference, &reference.qualified_interface, target)?;
    let edge = ResolvedCall {
        callee_impl_hash: chosen.implementation_hash.into(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: Some(chosen.resolved_dependent_binding(target, inputs)?),
    };
    let package = provider.package();
    selected(&package, &tail, &edge, target)?;
    let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing foreign caller identity"))?;
    let contract = &reference.required_contract_hash;
    let (id, expected) = obligations::compatibility_row(&owner.manifest, caller, contract, contract, &edge)?;
    if owner.tables["verification_obligations"].get(&id) != Some(&expected) {
        return Err(validation("foreign tail verification obligation differs from exact selection"));
    }
    let function = &package.tables["functions"][chosen.implementation_hash];
    if covers(function) {
        if !seen.insert((provider.name.clone(), chosen.implementation_hash.to_owned())) {
            return Err(validation("cyclic native relay selection"));
        }
        let next = checked(&package, function)?;
        if checked_layouts(owner, &tail)?.exact != checked_layouts(&package, &next)?.exact {
            return Err(validation("native relay changes the selected layout closure"));
        }
        let (_, child) = server.active_unified(&next.reference.package_slot)?
            .ok_or_else(|| validation("missing transitive native provider"))?;
        let proof = verify_hop(server,&package,function,child,target,&next.reference,
            &child.publication_inputs()?,seen,stage)?;
        let query = hash(&("llmlang-foreign-relay/v1",caller,&tail.arguments,&edge,&proof))?;
        return Ok(json!({"backend":"typed_unsafe_package_relay","status":"CHECKED_CONDITIONAL",
            "obligation_hash":id,"selected_edge":edge,"native_resolution":proof["native_resolution"],
            "child_proof":proof,"query_hash":query}));
    }
    let (import, mut receipt) = unified_native::resolve_scoped_declaration(
        &package, function, target, Some(&server.root), None,
    )?;
    receipt.owners = BTreeMap::from([(provider.name.clone(), version.into())]);
    receipt.check_callbacks(&import, &package.manifest.language_version,
        &package.function_signature(function).map_err(validation)?)?;
    let mut callbacks = Vec::new();
    for (index, pin) in &tail.callbacks {
        let application = &owner.tables["functions"][&pin.impl_hash];
        let typed = owner.function_signature(application).map_err(validation)?.typed;
        let slot = receipt.contract.callbacks.iter().find(|slot|
            slot.slot == llmlang_spg::abi_contract::CallbackSlot::Parameter(*index))
            .ok_or_else(|| validation("missing selected C callback ABI"))?;
        let spelling = if let Some(record) = llmlang_spg::checked_callback::record_operand(&typed) {
            let layout = receipt.layouts.get(record).ok_or_else(|| validation("missing callback layout"))?;
            let kind = format!("Structure<{record}:{}>", layout.layout_hash());
            format!("CFunction<{kind},{kind}>")
        } else {
            format!("CFunction<{},{}>",
                typed["parameters"][0]["type"].as_str().ok_or_else(|| validation("invalid input"))?,
                typed["result"].as_str().ok_or_else(|| validation("invalid result"))?)
        };
        let actual = llmlang_spg::abi_contract::function_pointer_contract_with_layouts(
            LINUX_X86_64_C_ABI, "C", &owner.manifest.language_version, &spelling, &receipt.classified)
            .map_err(validation)?;
        llmlang_spg::abi_contract::require_callback_compatibility(&slot.contract, "C", &actual)
            .map_err(validation)?;
        let local = ResolvedCall { callee_impl_hash:pin.impl_hash.clone(),
            required_contract_hash:pin.required_contract_hash.clone(), binding:None };
        let (key, row) = obligations::compatibility_row(&owner.manifest, caller, contract, contract, &local)?;
        if owner.tables["verification_obligations"].get(&key) != Some(&row) {
            return Err(validation("missing checked callback obligation"));
        }
        callbacks.push(json!({"obligation_hash":key,"application":pin,"abi":slot,
            "body":application["canonical_body"]["body"]}));
    }
    // Preserve the receipt representation for legacy zero and single slots.
    let callback = match callbacks.len() {
        0 => Value::Null,
        1 => callbacks.remove(0),
        _ => Value::Array(callbacks),
    };
    bind_reads(owner, caller, &tail, &mut receipt)?;
    // A build compares this proof to the lowered receipt before staging
    // that exact selection once through the candidate or compiler path.
    if matches!(stage, Staging::Verify) {
        let scratch = tempfile::tempdir_in(&server.root)?;
        let imports = BTreeMap::from([(receipt.impl_hash.clone(), import)]);
        let resolutions = BTreeMap::from([(receipt.impl_hash.clone(), receipt.clone())]);
        super::c_abi::stage_imports(&imports, &resolutions, Some(&server.root), scratch.path(), target)?;
        unified_native::stage_selected_shared(&resolutions, scratch.path())?;
    }
    Ok(json!({"backend":"typed_unsafe_package_tail","status":"CHECKED_CONDITIONAL",
        "obligation_hash":id,"native_resolution":receipt,"checked_callback":callback,
        "query_hash":hash(&("llmlang-foreign-tail/v1",caller, &tail.arguments,&edge,&receipt,&callback))?}))
}

/// A caller may retain a public by-value declaration only when the exact
/// selected provider exposes it through this foreign interface. Do not
/// grant ownership of a foreign namespace or select a new type binding.
pub(super) fn retains_record(
    server: &Server, owner: &Program, pin: &str, name: &str, declaration: &Value,
) -> Result<bool> {
    if !owner.unified { return Ok(false); }
    let Some((slot, _)) = name.rsplit_once('.') else { return Ok(false) };
    let local = owner.package();
    for row in owner.tables["functions"].values().filter(|row| covers(row)) {
        let tail = checked(&local, row)?;
        let call = &tail.reference;
        if call.package_slot != slot || !tail.parameters.iter().chain([&tail.result])
            .any(|ty| llmlang_spg::structure::receiver_type(ty).is_some_and(|(id, _)| id == pin)
                || llmlang_spg::callback_records(ty).any(|(id, _)| id == pin))
        {
            continue;
        }
        let imports = unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
        let import = unified_imports::resolve_import(&imports, slot, unified_imports::ImportType::NativePackage)
            .map_err(validation)?;
        let mut pins = super::unified_resolution::RequiredPins::default();
        pins.path.push(owner.name.clone());
        let Some((_, provider)) = pins.select(server, owner, import)? else { continue };
        if import.version.as_deref() != Some(Server::unified_version_hash(provider)?)
            || provider.tables["structures"].get(pin) != Some(declaration)
        {
            continue;
        }
        let selected = publication::select_package_binding(provider, call, &call.qualified_interface, native::LINUX_X86_64)?;
        let callee = &provider.tables["functions"][selected.implementation_hash];
        if selected.interface_hash != call.required_interface_hash
            || !super::unified_source::is_foreign_row(&provider.package(), callee)
            || callee["provided_contract_hash"] != call.required_contract_hash
        {
            continue;
        }
        let kind = json!({"struct_impl_hash":pin});
        let layout = |program: &Program| foreign_layouts(&program.tables, LINUX_X86_64_C_ABI,
            std::iter::once(&kind)).map_err(validation);
        let record = super::native_record::load(&local, pin)?;
        if record.resource.is_none() && record.cleanup.is_none()
            && layout(owner)?.exact == layout(provider)?.exact
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Compare the actual assumption inputs, including provider bytes. A
/// package VersionHash alone cannot identify a native artifact.
pub(super) fn selections(report: &Value) -> Vec<&Value> {
    report["dependency_upgrade"]["checks"].as_array().into_iter().flatten()
        .filter_map(|check| check["implementation_proof"].get("native_resolution")).collect()
}
