//! Select and prove portable floating package calls for the same
//! target and provider inputs that native emission must consume.
use super::{package_calls, references, source};
use crate::{float_verification, validation, Result};
use llmlang_spg::canonical_ast::PackageCall;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// ADR-044 models named calls on Linux x86-64. Select only an exact
/// retained interface backed by a portable floating body. Its actual
/// binding and provider inputs belong to the verification context.
pub(crate) fn select_imports(
    owner: &crate::Program,
    implementation: &str,
    row: &Value,
    dependencies: &BTreeMap<String, &crate::Program>,
    local: &crate::native::Catalog,
    bindings: &mut crate::native::CallBindings,
) -> Result<()> {
    let target = crate::native::LINUX_X86_64;
    let package = owner.package();
    references(&package, row)?;
    let mut catalog = local.clone();
    for call in package_calls(row)? {
        let name = &call.qualified_interface;
        let (retained, version) =
            crate::changes::qualified_package_requirement(&package, name, || {
                validation("missing floating requirement")
            })?
            .ok_or_else(|| validation("missing floating package slot"))?;
        let provider = dependencies
            .values()
            .copied()
            .find(|p| p.name == call.package_slot)
            .ok_or_else(|| validation("unresolved floating package"))?;
        let selected = crate::publication::select_package_binding(provider, &call, name, target)?;
        let id = selected.implementation_hash;
        let function = &provider.tables["functions"][id];
        if !provider.unified
            || provider.name == owner.name
            || retained != call
            || selected.pin.version_hash != version
            || selected.interface_hash != call.required_interface_hash
            || selected.pin.required_contract_hash != call.required_contract_hash
            || !selected.binding_target.0.is_empty()
            || !selected.binding_target.1.is_empty()
            || llmlang_spg::target_scope(function).map_err(validation)? != ("", "")
            || source(function).is_none()
        {
            return Err(validation("expected an exact portable floating provider"));
        }
        // A floating-to-integer proof conversion has an additional ADR-047
        // truncation requirement. It cannot use an ordinary package edge.
        let provided = function["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing floating contract"))?;
        let upstream = provider.package();
        for pin in [provided, call.required_contract_hash.as_str()] {
            if float_verification::integral_conversion(&upstream, function, pin)?.is_some()
                || provider.tables["contract_rules"].values().any(|rule| {
                    rule["contract_hash"] == pin
                        && (!matches!(rule["kind"].as_str(), Some("requires" | "ensures"))
                            || !rule["check_boundary"].is_null())
                })
            {
                return Err(validation("unsupported portable floating contract"));
            }
        }
        let binding = crate::Server::native_catalog(provider)?
            .remove(name)
            .ok_or_else(|| validation("missing floating binding"))?;
        let resolved =
            selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
        let key = (implementation.to_owned(), call.clone());
        if catalog.insert(name.clone(), binding).is_some()
            || bindings
                .package_links
                .insert(key.clone(), id.to_owned())
                .is_some_and(|old| old != id)
            || bindings
                .dependent_bindings
                .insert(key, resolved.clone())
                .is_some_and(|old| old != resolved)
        {
            return Err(validation("ambiguous floating package selection"));
        }
    }
    bindings
        .interfaces
        .insert(implementation.to_owned(), std::sync::Arc::new(catalog));
    Ok(())
}

/// Compare native resolution against the same concrete binding that
/// generated the obligation. The input digest also covers indirect pins.
pub(crate) fn bind_native_call(
    row: &Value,
    bindings: &crate::native::CallBindings,
    resolved: &mut crate::obligations::ResolvedCall,
) -> Result<()> {
    let caller = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing floating caller"))?;
    let binding = resolved
        .binding
        .as_mut()
        .ok_or_else(|| validation("missing floating selection"))?;
    for reference in package_calls(row)? {
        if reference.qualified_interface != binding.interface.name {
            continue;
        }
        let key = (caller.to_owned(), reference);
        let retained = bindings
            .dependent_bindings
            .get(&key)
            .ok_or_else(|| validation("missing floating provider inputs"))?;
        binding.provider_inputs_hash = retained.provider_inputs_hash.clone();
        if binding != retained
            || binding.provider_inputs_hash.is_none()
            || bindings.package_links.get(&key) != Some(&resolved.callee_impl_hash)
        {
            return Err(validation(
                "native floating call differs from selected package",
            ));
        }
    }
    Ok(())
}

/// Prove the actual caller against the selected closure. The retained
/// requirement alone establishes neither the provider body nor a caller
/// precondition. No imported verdict is used as evidence.
pub(crate) fn prove_call(
    server: &crate::Server,
    owner: &crate::Program,
    caller: &str,
    call: &PackageCall,
    provider: &crate::Program,
    implementation: &str,
    target: crate::native::Target<'_>,
) -> Result<(&'static str, Value)> {
    let caller_row = &owner.tables["functions"][caller];
    if target != crate::native::LINUX_X86_64 || !package_calls(caller_row)?.contains(call) {
        return Err(validation("unexpected floating call site or target"));
    }
    let selected = crate::publication::select_package_binding(
        provider,
        call,
        &call.qualified_interface,
        target,
    )?;
    if selected.implementation_hash != implementation
        || selected.interface_hash != call.required_interface_hash
        || selected.pin.required_contract_hash != call.required_contract_hash
    {
        return Err(validation("changed floating interface or implementation"));
    }
    let roots = BTreeSet::from([caller]);
    let members = crate::publication::verification_members(server, owner, target, &roots)?;
    let dependencies = server.selected_providers(&members)?;
    let site = (caller.to_owned(), call.clone());
    let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
    if !dependencies.values().any(|p| *p == provider)
        || members
            .links
            .get(&site)
            .is_none_or(|id| id != implementation)
        || members.dependent_bindings.get(&site) != Some(&binding)
    {
        return Err(validation("floating proof differs from selected graph"));
    }
    let provided = provider.tables["functions"][implementation]["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing floating provider contract"))?;
    let own = caller_row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing floating caller contract"))?;
    let required = &call.required_contract_hash;
    // A numerical proof does not discharge feature or scheduling limits.
    // Enforce the same refusal on verify, reverse replay and build.
    use crate::dependency_upgrade::effects::restricted;
    if restricted(owner, own)
        || restricted(owner, required)
        || restricted(provider, provided)
        || restricted(provider, &selected.pin.required_contract_hash)
    {
        return Err(validation(
            "floating dependencies require ordinary numerical contracts",
        ));
    }
    let resolved = crate::obligations::ResolvedCall {
        callee_impl_hash: implementation.into(),
        required_contract_hash: required.clone(),
        binding: Some(binding),
    };
    let (id, obligation) =
        crate::obligations::compatibility_row(&owner.manifest, caller, own, provided, &resolved)?;
    if owner.tables["verification_obligations"].get(&id) != Some(&obligation) {
        return Err(validation("missing floating dependency obligation"));
    }
    let package = server.combine_selected(owner, &dependencies)?;
    let plan = server.prepare_selected_backend(
        "verify",
        owner,
        &package,
        Some(&roots),
        &dependencies,
        false,
    )?;
    let unsupported = plan.unsupported.iter().collect::<Vec<_>>();
    let result = server.check_plan("verify", &plan, &package, owner, &unsupported)?;
    let report = &result["report"];
    let checks = report["floating_checks"]
        .as_array()
        .ok_or_else(|| validation("missing floating dependency proofs"))?;
    let proved = |subject: &str, kind: &str, contract: &str, other: Option<(&str, &str)>| {
        checks.iter().any(|check| {
            check["kind"] == kind
                && check["implementation_hash"] == subject
                && check["contract_hash"] == contract
                && check["status"] == "VERIFIED"
                && other.is_none_or(|(key, id)| check[key] == id)
        })
    };
    let rules = &provider.tables["contract_rules"];
    let body = rules.values().any(|r| r["contract_hash"] == provided);
    let public = rules
        .values()
        .any(|r| r["contract_hash"] == required.as_str());
    let guarded = rules
        .values()
        .any(|r| r["contract_hash"] == required.as_str() && r["kind"] == "requires");
    if result["ok"] != true
        || report["status"] != "VERIFIED"
        || report["primitive_boundaries"]
            .as_array()
            .is_none_or(|v| !v.is_empty())
        || checks
            .iter()
            .any(|c| c["status"] != "VERIFIED" || c.get("primitive_assumptions").is_some())
        || !proved(caller, "body_conformance", own, None)
        || body && !proved(implementation, "body_conformance", provided, None)
        || (body || public)
            && !proved(
                implementation,
                "call_refinement",
                required,
                Some(("caller_impl_hash", caller)),
            )
        || guarded
            && !proved(
                caller,
                "callee_precondition",
                required,
                Some(("callee_impl_hash", implementation)),
            )
    {
        return Err(validation("incomplete floating caller or provider proof"));
    }
    let toolchain = crate::verification_runs::toolchain_digest(server, report)?;
    let context = crate::hash(&(
        "llmlang-floating-call/v1",
        target,
        call,
        &obligation,
        &plan.request["floating_jobs"],
        &toolchain,
    ))?;
    // The verification report carries the individual solver rows. Cache
    // hits and diagnostics from this run must not change the site identity.
    let refinement = if body || public {
        "verified_call_refinement"
    } else {
        "identical_empty_contract"
    };
    Ok((
        refinement,
        json!({
            "backend": "floating", "status": "VERIFIED", "context_hash": context,
            "obligation_hash": id, "toolchain_digest": toolchain,
        }),
    ))
}
