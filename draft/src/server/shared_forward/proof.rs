//! Eliminate a terminal, argument-preserving call by substituting the
//! selected leaf. The same substitution is checked during dependency
//! admission, verification, and the selected build.
use crate::{
    changes, hash, native, obligations, primitive_contracts, proof_derivations, publication,
    sequence_proof, sum_call, unified_source, validation, Package, Program, Result, Server,
};
use llmlang_spg::canonical_ast::PackageCall;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn context(
    server: &Server,
    owner: &Program,
    caller: &str,
    call: &PackageCall,
    provider: &Program,
    implementation: &str,
    target: native::Target<'_>,
) -> Result<String> {
    let source = owner.package();
    let row = source.tables["functions"]
        .get(caller)
        .ok_or_else(|| validation("missing shared sequence caller"))?;
    let inputs = provider.publication_inputs()?;
    let import = changes::pinned_native_import(&source, &call.package_slot)?;
    let binding =
        publication::select_package_binding(provider, call, &call.qualified_interface, target)?;
    if !owner.unified
        || !provider.unified
        || provider.name != call.package_slot
        || !llmlang_spg::BUILD_TARGETS.contains(&target)
        || unified_source::shared_forward(&source, row)?.as_ref() != Some(call)
        || import.version.as_ref() != Some(&binding.pin.version_hash)
        || binding.implementation_hash != implementation
        || binding.interface_hash != call.required_interface_hash
        || binding.pin.required_contract_hash != call.required_contract_hash
    {
        return Err(validation("changed shared sequence application or import"));
    }
    super::terminal(
        &source,
        row,
        &provider.package(),
        implementation,
        call,
        target,
    )?;
    let members = publication::verification_members(
        server,
        provider,
        target,
        &BTreeSet::from([implementation]),
    )?;
    if !members.providers.is_empty()
        || !members.links.is_empty()
        || members.closed_functions()?.len() != 1
    {
        return Err(validation(
            "a shared sequence forward requires a closed leaf",
        ));
    }
    let edge = obligations::ResolvedCall {
        callee_impl_hash: implementation.into(),
        required_contract_hash: call.required_contract_hash.clone(),
        binding: Some(binding.resolved_dependent_binding(target, &inputs)?),
    };
    let (id, expected) = obligations::compatibility_row(
        &owner.manifest,
        caller,
        &call.required_contract_hash,
        &call.required_contract_hash,
        &edge,
    )?;
    if owner.tables["verification_obligations"].get(&id) != Some(&expected) {
        return Err(validation(
            "changed shared sequence compatibility obligation",
        ));
    }
    hash(&(
        "llmlang-shared-sequence-application/v1",
        &owner.name,
        caller,
        call,
        target,
        implementation,
        &inputs,
        &expected,
    ))
}

pub(crate) fn jobs(
    server: &Server,
    program: &Program,
    dependencies: &BTreeMap<String, &Program>,
    caller: &str,
    row: &Value,
    checks: &[Value],
    conditions: &proof_derivations::Derivations<String>,
    boundaries: &primitive_contracts::Boundaries<'_>,
) -> Result<Vec<Value>> {
    let owner = unified_source::source_program(program, dependencies, caller, row)?;
    let call = unified_source::shared_forward(&owner.package(), row)?
        .ok_or_else(|| validation("missing terminal shared sequence call"))?;
    let mut selected: Option<(&Program, String)> = None;
    let mut contexts = BTreeMap::new();
    for target in sum_call::targets(llmlang_spg::target_scope(row).map_err(validation)?) {
        let members =
            publication::verification_members(server, owner, target, &BTreeSet::from([caller]))?;
        let providers = server.selected_providers(&members)?;
        let mut candidates = providers
            .iter()
            .filter(|(_, p)| p.name == call.package_slot);
        let (id, &provider) = candidates
            .next()
            .ok_or_else(|| validation("missing shared sequence provider"))?;
        if candidates.next().is_some() || dependencies.get(id) != Some(&provider) {
            return Err(validation(
                "shared sequence provider outside selected proof",
            ));
        }
        let implementation = members
            .links
            .get(&(caller.to_owned(), call.clone()))
            .ok_or_else(|| validation("missing shared sequence selection"))?;
        let receipt = context(
            server,
            owner,
            caller,
            &call,
            provider,
            implementation,
            target,
        )?;
        if let Some((p, id)) = &selected {
            if *p != provider || !super::same_leaf(&provider.tables["functions"], id, implementation) {
                return Err(validation("shared sequence semantics vary by target"));
            }
        } else {
            selected = Some((provider, implementation.clone()));
        }
        contexts.insert(receipt, implementation.clone());
    }
    let (provider, implementation) =
        selected.ok_or_else(|| validation("empty shared sequence selection"))?;
    let mut evidence = json!({"contexts": contexts.keys().collect::<Vec<_>>()});
    if contexts.values().all(|id| id == &implementation) {
        evidence["implementation_hash"] = json!(implementation);
    } else {
        // Retain the concrete selection for every target-specific premise.
        evidence["implementations_by_context"] = json!(contexts);
    }
    let catalog = Server::native_catalog(provider)?;
    let package: Package = provider.package();
    let rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == call.required_contract_hash)
        .collect::<Vec<_>>();
    // No caller-side transformations or additional clauses are admitted.
    // Re-derive the leaf formula with the caller's actual check envelope.
    checks
        .iter()
        .map(|check| {
            let mut job = sequence_proof::job(
                conditions,
                &package,
                &implementation,
                check,
                &rules,
                boundaries,
                Some(&catalog),
            )?
            // A local certificate is bound to its own body and binding roles.
            .filter(|job| job.get("index_proof").is_none())
            .ok_or_else(|| validation("unsupported shared sequence obligation"))?;
            job["implementation_hash"] = json!(caller);
            job["shared_forward"] = evidence.clone();
            Ok(job)
        })
        .collect()
}
