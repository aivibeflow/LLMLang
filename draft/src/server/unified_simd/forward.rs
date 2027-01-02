//! A package call keeps a typed interface pin. The binding is selected again
//! in both the verifier closure and the native emitter.
use super::*;
use llmlang_spg::{
    canonical_ast::PackageCall, named_function_text::instruction, primitive::authorized_owner,
};
use serde_json::json;

/// Normalize trivia on authored positional calls only. Stored text still
/// passes the exact replay check, including operand order and provider pins.
pub(crate) fn authored_call(source: &str) -> Option<String> {
    use syn::{braced, parenthesized, parse::Parser, punctuated::Punctuated, Ident, Token};
    let syntax = |input: syn::parse::ParseStream<'_>| -> syn::Result<String> {
        let body;
        braced!(body in input);
        let mut path = body.parse::<Ident>()?.to_string();
        while body.peek(Token![::]) {
            body.parse::<Token![::]>()?;
            path.push_str("::");
            path.push_str(&body.parse::<Ident>()?.to_string());
        }
        let args;
        parenthesized!(args in body);
        let operands = Punctuated::<Ident, Token![,]>::parse_separated_nonempty(&args)?;
        if !args.is_empty() || !body.is_empty() {
            return Err(body.error("expected one positional call"));
        }
        let names = operands.iter().map(ToString::to_string).collect::<Vec<_>>();
        Ok(format!("{{ {path}({}) }}", names.join(", ")))
    };
    syntax
        .parse_str(source)
        .ok()
        .filter(|text| instruction::recognizes(text))
}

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
    let missing = || validation("missing instruction provider interface");
    let (reference, _) =
        changes::qualified_package_requirement(package, &name, missing)?.ok_or_else(missing)?;
    if !authorized_owner(&reference.package_slot) || reference.required_contract_hash != provided {
        return Err(validation(
            "unauthorized instruction interface or mismatched contract",
        ));
    }
    let provider = instruction::provider_signature(&prototype, &reference.qualified_interface)
        .map_err(validation)?;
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
    let bad = || validation("wrong instruction binding");
    let call = calls.first().filter(|_| calls.len() == 1).ok_or_else(bad)?;
    let b = call.binding.as_ref().ok_or_else(bad)?;
    let provider = package.tables["functions"]
        .get(&call.callee_impl_hash)
        .ok_or_else(bad)?;
    if !authorized_owner(&reference.package_slot)
        || b.interface.name != reference.qualified_interface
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
    if !authorized_owner(&reference.package_slot) || provider.name != reference.package_slot {
        return Err(validation(
            "instruction provider does not own the selected slot",
        ));
    }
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
    let result = server.check_plan("verify", &plan, &package, provider, &unsupported)?;
    let report = &result["report"];
    let rows = report["primitive_boundaries"]
        .as_array()
        .ok_or_else(|| validation("missing instruction boundaries"))?;
    let mut assumptions = Vec::new();
    for row in rows {
        if row["implementation_hash"] != id
            || row["status"] != "ASSUMED"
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
    if crate::unified_float::source(&package.tables["functions"][id])
        .is_some_and(crate::float_verification::has_f16c_operations)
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
        "hardware_outcome_selected":false});
    evidence["assumptions"] = json!(assumptions);
    Ok(())
}
