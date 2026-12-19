//! Bind a direct resource return and lower it only against the emitted plan.

use super::{cleanup_lowering, cleanup_provider, resolve_source_body, syscall_target, CallBindings, Target, LINUX_X86_64};
use crate::{
    native_record, native_resource::direct_acquisition_exit, obligations::{self, CallsByCaller, ResolvedBinding, ResolvedCall},
    primitive_contracts, syscall_contracts, validation, Package, Result,
};
use llmlang_spg::structure::ResourceProfile;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct CleanupExit {
    pub caller: String,
    pub owner_package: String,
    pub owner_binding: String,
    pub record: String,
    pub target: Target<'static>,
    pub acquisition: ResolvedCall,
    pub disposal: ResolvedCall,
    pub disposal_provided_contract: String,
    pub release: ResolvedCall,
    pub release_provided_contract: String,
    pub release_syscall_contract: String,
}

// The caller's content identity fixes this terminal match and both arms.
// This fact names the selected providers. It supplies no verified outcome.
pub(crate) fn bind_exit(
    package: &Package,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    caller: &str,
    record: &str,
    target: Target<'_>,
    prior: Option<&CleanupExit>,
) -> Result<Option<CleanupExit>> {
    if target != LINUX_X86_64
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Ok(None);
    }
    let functions = &package.tables["functions"];
    let row = functions.get(caller).ok_or_else(|| validation("missing cleanup exit caller"))?;
    let Some(source) = row["canonical_body"].as_str() else { return Ok(None) };
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters = signature.typed["parameters"].as_array().expect("parsed parameters");
    if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || signature.typed.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let body: syn::Block = syn::parse_str(source).map_err(validation)?;
    let Some(exit) = direct_acquisition_exit(&body, parameters.len(), record) else { return Ok(None) };
    let owner = owners.get(caller).and_then(Option::as_deref)
        .ok_or_else(|| validation("cleanup exit caller needs an exact package owner"))?;
    let declaration = native_record::declaration(package, &exit.record_impl_hash)?;
    let Some(operation) = &declaration.cleanup else { return Ok(None) };
    if declaration.name.rsplit_once('.').map(|(package, _)| package) != Some(owner)
        || !declaration.resource.as_ref().is_some_and(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor)
        || declaration.dependencies().next().is_some()
    {
        return Ok(None);
    }
    let Some(acquisition) = single_call(resolve_source_body(owner, package, row, bindings, target)?.resolved)
    else { return Ok(None) };
    let name = format!("{}.{operation}", declaration.name);
    let selected = cleanup_provider(package, bindings, owners, record, target)?;
    let binding = bindings.interfaces.get(caller).and_then(|catalog| catalog.get(&name))
        .filter(|binding| binding.associated)
        .ok_or_else(|| validation("cleanup missing in the owner's native catalog"))?;
    let ((arch, os), implementation) = binding.select(target, functions)?;
    // The shared selector returns the implementation only. Refuse divergent pins
    // even if they happen to choose the same body today.
    if implementation != selected.as_str()
        || bindings.interfaces.values().filter_map(|catalog| catalog.get(&name))
            .any(|candidate| candidate.pin != binding.pin)
    {
        return Ok(None);
    }
    let disposal = ResolvedCall {
        callee_impl_hash: selected.clone(),
        required_contract_hash: binding.pin.required_contract_hash.clone(),
        binding: Some(ResolvedBinding {
            target_arch: target.0.into(),
            target_os: target.1.into(),
            binding_arch: arch.into(),
            binding_os: os.into(),
            provider_inputs_hash: None,
            interface: binding.pin.clone(),
        }),
    };
    let disposal_row = &functions[&selected];
    let disposal_provided_contract = provided_contract(disposal_row)?;
    if disposal.required_contract_hash != disposal_provided_contract {
        return Ok(None);
    }
    let Some(release) = single_call(resolve_source_body(owner, package, disposal_row, bindings, target)?.resolved)
    else { return Ok(None) };
    let Some(release_scope) = &release.binding else { return Ok(None) };
    let Some((namespace, "close")) = release_scope.interface.name.rsplit_once('.') else { return Ok(None) };
    let release_row = &functions[&release.callee_impl_hash];
    let release_provided_contract = provided_contract(release_row)?;
    if release.required_contract_hash != release_provided_contract
        || !super::is_syscall_wrapper(namespace, release_row)
    {
        return Ok(None);
    }
    let Some(release_syscall_contract) = approved_release(package, bindings, &selected, &release, namespace, target)?
    else { return Ok(None) };
    let fact = CleanupExit {
        caller: caller.into(),
        owner_package: owner.into(),
        owner_binding: exit.owner.to_string(),
        record: exit.record_impl_hash,
        target: LINUX_X86_64,
        acquisition,
        disposal,
        disposal_provided_contract,
        release,
        release_provided_contract,
        release_syscall_contract,
    };
    Ok(prior.is_none_or(|previous| previous == &fact).then_some(fact))
}

fn single_call(calls: BTreeSet<ResolvedCall>) -> Option<ResolvedCall> {
    (calls.len() == 1).then(|| calls.into_iter().next()).flatten()
}

fn provided_contract(row: &serde_json::Value) -> Result<String> {
    row["provided_contract_hash"].as_str().map(str::to_owned)
        .ok_or_else(|| validation("cleanup exit provider has no provided contract"))
}

fn approved_release(
    package: &Package,
    bindings: &CallBindings,
    disposal: &str,
    release: &ResolvedCall,
    namespace: &str,
    target: Target<'_>,
) -> Result<Option<String>> {
    let wrapper = release.callee_impl_hash.as_str();
    let row = &package.tables["functions"][wrapper];
    let (primitive, raw_calls) = syscall_target(namespace, package, row, bindings, target)?;
    // Resolve the existing trust receipt using only these exact call edges.
    let edges = BTreeMap::from([(disposal, vec![wrapper]), (wrapper, vec![primitive.as_str()])]);
    let reachable = BTreeSet::from([disposal, wrapper, primitive.as_str()]);
    let mut scoped = package.clone();
    let calls = BTreeMap::from([
        (disposal.into(), BTreeSet::from([release.clone()])),
        (wrapper.into(), raw_calls),
    ]);
    scoped.tables.insert("verification_obligations".into(), obligations::rows(package, &calls)?);
    let primitives = primitive_contracts::resolve(&scoped, &reachable, &edges, target)?;
    let trusted = syscall_contracts::resolve(
        &scoped, &reachable, &BTreeSet::from([wrapper]), &primitives, &bindings.syscall_contracts,
    )?;
    Ok(trusted.rows.iter().find(|row| {
        row["status"] == "ASSUMED" && row["implementation_hash"] == wrapper
    }).and_then(|row| row["syscall_contract_hash"].as_str()).map(str::to_owned))
}


pub(super) fn lower_returns(
    package: &Package,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    target: Target<'_>,
    calls: &CallsByCaller,
    cleanups: &BTreeMap<String, String>,
    functions: &mut [native_record::Function],
) {
    if target != LINUX_X86_64 || cleanups.is_empty()
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return;
    }
    for function in functions {
        let symbol = function.name.to_string();
        let Some(caller) = symbol.strip_prefix("llmlang_source_") else { continue };
        let Some(source) = package.tables["functions"].get(caller)
            .and_then(|row| row["canonical_body"].as_str()) else { continue };
        let Ok(pins) = llmlang_spg::structure::body_record_pins(source) else { continue };
        let Some(record) = single(pins) else { continue };
        let Some(selected) = cleanups.get(&record) else { continue };

        // This supplemental check is conservative. Ordinary Rust scope cleanup
        // stays in place if any part of the checked edge cannot be reconstructed.
        let Ok(Some(fact)) = bind_exit(package, bindings, owners, caller, &record, target, None)
            else { continue };
        if selected != &fact.disposal.callee_impl_hash
            || !exact_call(calls, caller, &fact.acquisition)
            || !exact_call(calls, selected, &fact.release)
        {
            continue;
        }
        let Ok(source) = syn::parse_str(source) else { continue };
        let Some(exit) = direct_acquisition_exit(&source, 0, &record) else { continue };
        if let Some(lowered) = cleanup_lowering::rewrite_body(
            &function.item.block, &native_record::symbol(&record), &exit,
        ) {
            function.item.block = Box::new(lowered.body);
        }
    }
}

fn exact_call(calls: &CallsByCaller, caller: &str, expected: &ResolvedCall) -> bool {
    calls.get(caller).is_some_and(|calls| calls.len() == 1 && calls.contains(expected))
}

fn single<T>(values: BTreeSet<T>) -> Option<T> {
    (values.len() == 1).then(|| values.into_iter().next()).flatten()
}
