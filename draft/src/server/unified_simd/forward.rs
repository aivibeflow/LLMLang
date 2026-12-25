//! A package call keeps a typed interface pin. The binding is selected again
//! in both the verifier closure and the native emitter.
use super::*;
use llmlang_spg::{
    canonical_ast::PackageCall, named_function_text::instruction,
    semantic_identity::UnifiedInterface,
};
use serde_json::json;

pub(crate) fn reference(row: &Value) -> Option<PackageCall> {
    let text = &row["named_text"];
    if !instruction::recognizes(text["text"].as_str()?) {
        return None;
    }
    serde_json::from_value(text["package_references"][0].clone()).ok()
}

pub(super) fn project(
    package: &Package,
    sig: &FunctionSignature,
    source: &str,
    provided: &str,
) -> Result<(NamedFunctionText, Value)> {
    let prototype = llmlang_spg::function_signature_text(&sig.typed).map_err(validation)?;
    let name = source
        .trim()
        .strip_prefix('{')
        .and_then(|s| s.trim().split_once('('))
        .ok_or_else(|| validation("invalid instruction call"))?
        .0
        .replace("::", ".");
    let mut candidates = package.tables["interfaces"]
        .iter()
        .filter(|(_, row)| row["name"] == name);
    let (key, row) = candidates
        .next()
        .ok_or_else(|| validation("missing builtin instruction interface"))?;
    let item = UnifiedInterface::from_row(key, row).map_err(validation)?;
    if candidates.next().is_some() || item.public_contract_hash != provided {
        return Err(validation(
            "ambiguous instruction interface or mismatched contract",
        ));
    }
    let provider = instruction::provider_signature(&prototype, &name).map_err(validation)?;
    let reference = PackageCall {
        package_slot: "builtin".into(),
        qualified_interface: name,
        required_interface_hash: item.interface_hash,
        required_contract_hash: item.public_contract_hash,
        function_signature_hash: item.function_signature_hash,
    };
    let (text, body) =
        instruction::project(&prototype, reference, &provider).map_err(validation)?;
    if text.text != source {
        return Err(validation(
            "instruction forwarding requires canonical positional arguments",
        ));
    }
    Ok((text, json!(body)))
}

pub(super) fn select(
    package: &Package,
    reference: PackageCall,
    calls: &std::collections::BTreeSet<crate::obligations::ResolvedCall>,
) -> Result<()> {
    let bad = || validation("wrong builtin instruction binding");
    let call = calls.first().filter(|_| calls.len() == 1).ok_or_else(bad)?;
    crate::primitive_contracts::instruction::require_binding(
        &call.callee_impl_hash,
        &reference.required_interface_hash,
    )?;
    let b = call.binding.as_ref().ok_or_else(bad)?;
    let provider = package.tables["functions"]
        .get(&call.callee_impl_hash)
        .ok_or_else(bad)?;
    if b.interface.name != reference.qualified_interface
        || b.interface.interface_hash != reference.required_interface_hash
        || b.interface.required_contract_hash != reference.required_contract_hash
        || call.required_contract_hash != reference.required_contract_hash
        || provider["function_signature_hash"] != reference.function_signature_hash
        || provider["provided_contract_hash"] != reference.required_contract_hash
        || (b.binding_arch.as_str(), b.binding_os.as_str()) != native::LINUX_X86_64
        || (b.target_arch.as_str(), b.target_os.as_str()) != native::LINUX_X86_64
        || llmlang_spg::target_scope(provider).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(bad());
    }
    Ok(())
}

// Recheck the exact selected provider closure for dependency admission. This
// establishes only its declared source contract, never an ISA outcome.
pub(crate) fn dependency(
    server: &crate::Server,
    provider: &crate::Program,
    id: &str,
    reference: &PackageCall,
    evidence: &mut Value,
) -> Result<()> {
    crate::primitive_contracts::instruction::require_binding(
        id,
        &reference.required_interface_hash,
    )?;
    let dependencies = server.dependency_packages(provider)?;
    let package = server.combine_selected(provider, &dependencies)?;
    let roots = std::collections::BTreeSet::from([id]);
    let plan = server.prepare_selected_backend(
        "verify",
        provider,
        &package,
        Some(&roots),
        &dependencies,
        // The extra generic provider pass only handles scalar Boogie
        // bodies. Require exact contract equality and check the ordinary
        // floating/sequence jobs and explicit native boundaries below.
        false,
    )?;
    let unsupported = plan.unsupported.iter().collect::<Vec<_>>();
    let result = server.check_plan("verify", &plan, &package, None, &unsupported)?;
    let report = &result["report"];
    let rows = report["primitive_boundaries"]
        .as_array()
        .ok_or_else(|| validation("missing instruction boundaries"))?;
    let mut assumptions = Vec::new();
    for row in rows {
        let review = &row["primitive_contract"]["instruction_review"];
        if row["implementation_hash"] != id
            || row["status"] != "ASSUMED"
            || review["approval"] != "PENDING"
            || review["outcome_selected"] != false
            || review["proposal"]["entry"]["interface_hash"] != reference.required_interface_hash
        {
            return Err(validation("wrong instruction assumption"));
        }
        assumptions.push(row["primitive_contract_hash"].clone());
    }
    if assumptions.is_empty()
        || result["ok"] != true
        || !matches!(
            report["status"].as_str(),
            Some("PARTIALLY_VERIFIED" | "ASSUMPTIONS_RECORDED")
        )
    {
        return Err(validation(format!(
            "missing instruction source evidence {}",
            report["status"]
        )));
    }
    if !reference.qualified_interface.starts_with("builtin.simd_")
        && !report["floating_checks"].as_array().is_some_and(|checks| {
            checks.iter().any(|c| {
                c["kind"] == "body_conformance"
                    && c["implementation_hash"] == id
                    && c["status"] == "VERIFIED"
                    && c["primitive_assumptions"].as_array().is_some_and(|a| {
                        a.len() == assumptions.len() && assumptions.iter().all(|v| a.contains(v))
                    })
            })
        })
    {
        return Err(validation("missing guarded floating proof"));
    }
    evidence["obligation"] = json!("dependency_compatibility");
    evidence["refinement_proof"] = json!("exact_required_contract");
    evidence["implementation_proof"] = json!({"backend":"instruction_source","status":report["status"],
        "hardware_outcome_selected":false,"approval":"PENDING"});
    evidence["assumptions"] = json!(assumptions);
    Ok(())
}
