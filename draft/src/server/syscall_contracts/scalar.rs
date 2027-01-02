//! Owner-approved comparison identities for five ordinary Linux wrappers.
//! These rules are deliberately excluded from general catalog admission.
use super::*;
use llmlang_spg::semantic_identity::SemanticFunction;


fn packet() -> Result<&'static Value> {
    let packet = &archive()?.packets.scalars;
    if packet["status"] != "approved" {
        return Err(validation("Linux scalar approval changed"));
    }
    Ok(packet)
}

/// Constrain aliases even when different calls have identical signatures.
pub(crate) fn check_binding(
    owner: &str,
    function: &Value,
    interface: &str,
    binding: &Value,
    exported: bool,
) -> Result<()> {
    if crate::dependent_syscall::scoped_requirement(&function["canonical_body"])?.is_none() {
        return Ok(());
    }
    let key = function["impl_hash"].as_str().ok_or_else(|| validation("missing syscall identity"))?;
    let named = SemanticFunction::from_row(key, function).map_err(validation)?;
    let reviewed = reviewed_ordinary(&named)?;
    let review = packet()?;
    for (role, wrapper) in review["wrappers"].as_object().unwrap() {
        let pin = &wrapper["proposed"];
        let live = llmlang_spg::semantic_identity::interface_hash(
            &llmlang_spg::linux_review::interface(role).map_err(validation)?,
            llmlang_spg::canonical_ast::empty_length_contract(),
            wrapper["signature_hash"].as_str().ok_or_else(|| validation("missing reviewed signature"))?,
        ).map_err(validation)?;
        if pin["impl_hash"] == reviewed.impl_hash || live == interface || pin["interface_hash"] == interface {
            if owner != descriptor_owner()?
                || exported
                || live != interface
                || descriptor_implementation(role)? != key
                || pin["impl_hash"] != reviewed.impl_hash
                || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
            {
                return Err(validation("expected exact ordinary scalar syscall binding"));
            }
        }
    }
    Ok(())
}

/// Bind the assembled symbol to the selected primitive while preserving
/// the recorded catalog entry in its original comparison domain.
pub(crate) fn selected_primitive(review: &Value) -> Result<&str> {
    let selected = review["primitive_implementation_hash"].as_str()
        .ok_or_else(|| validation("missing scalar syscall primitive"))?;
    let rule = &review["conditional_scalar"]["rule"];
    if selected != primitive_implementation()? || rule["primitive_implementation_hash"] != archive()?.approval.archived_primitive.implementation.as_str() {
        return Err(validation("changed scalar syscall primitive"));
    }
    Ok(selected)
}

/// Reconstruct the approved catalog and check the complete primitive obligation.
pub(crate) fn correspondence(
    ordinary: &SemanticFunction,
    comparison: &SemanticFunction,
    edge: &obligations::ResolvedCall,
    obligation: &Value,
) -> Result<Option<Value>> {
    let Some((wrapper, primitive, historical)) = reviewed_subject(ordinary, edge, obligation)? else {
        return Ok(None);
    };
    let live = (ordinary, edge, obligation);
    let (ordinary, edge, obligation) = (&wrapper, &primitive, &historical);
    let Some(binding) = &edge.binding else {
        return Ok(None);
    };
    let packet = packet()?;
    let rules = serde_json::from_value(packet["contract_rules"].clone())?;
    let catalog = Registry::catalog(&rules)?.ok_or_else(|| validation("missing scalar catalog"))?;
    if hash(&catalog)? != archive()?.approval.catalogs.scalars.as_str() || packet["catalog_digest"] != archive()?.approval.catalogs.scalars.as_str() {
        return Err(validation("wrong Linux scalar catalog"));
    }
    let rule = &catalog["wrappers"][&comparison.impl_hash];
    let Some(name) = rule["syscall"].as_str() else {
        return Ok(None);
    };
    let wrapper = &packet["wrappers"][name];
    let pin = &wrapper["proposed"];
    let builtin = &packet[crate::receipt_fields::PRIMITIVE];
    if pin["impl_hash"] != ordinary.impl_hash
        || pin["body_hash"] != ordinary.body_hash
        || wrapper["comparison"] != comparison.impl_hash
        || wrapper["comparison_body_hash"] != comparison.body_hash
        || wrapper["signature_hash"] != ordinary.function_signature_hash
        || wrapper["signature_hash"] != comparison.function_signature_hash
        || &wrapper["primitive_obligation"] != obligation
        || rule["provided_contract_hash"] != ordinary.provided_contract_hash
        || rule["primitive_implementation_hash"] != edge.callee_impl_hash
        || builtin["implementations"][&binding.interface.name] != edge.callee_impl_hash
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
        || binding.interface.required_contract_hash != edge.required_contract_hash
        || rule["provided_contract_hash"] != edge.required_contract_hash
        || binding.interface.version_hash != archive()?.approval.archived_primitive.version.as_str()
        || binding.provider_inputs_hash.as_deref() != builtin["provider_inputs_hash"].as_str()
    {
        return Ok(None);
    }
    let (ordinary, edge, obligation) = live;
    let mut evidence = json!({
        "status":"CONDITIONAL","catalog_digest":archive()?.approval.catalogs.scalars.as_str(),"review_digest":archive()?.approval.packets.scalars.as_str(),
        "ordinary_implementation_hash":ordinary.impl_hash,"reviewed_implementation_hash":comparison.impl_hash,
        "primitive_implementation_hash":edge.callee_impl_hash,
        "primitive_obligation_hash":obligation["obligation_hash"],
        "verification_context_hash":obligation["verification_context_hash"],
        "conditional_scalar":{"scope":packet["scope"],"assumptions":catalog["assumptions"],"rule":rule}
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-ordinary-scalar-correspondence/v1",
        &evidence,
        edge
    ))?);
    Ok(Some(evidence))
}

#[test]
fn scalar_catalog_does_not_authorize_general_registry_loading() -> Result<()> {
    let rules = serde_json::from_value(packet()?["contract_rules"].clone())?;
    assert!(Registry::from_rules(&rules).is_err());
    Ok(())
}
