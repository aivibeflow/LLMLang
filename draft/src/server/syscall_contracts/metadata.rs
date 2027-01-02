//! Exact ordinary stat/fstat correspondence. The catalog is local to these
//! two checked projections and cannot be used by the general registry loader.
use super::*;
use llmlang_spg::semantic_identity::SemanticFunction;


/// Bind both representations and the exact primitive selection to one copy frame.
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
    let Some((name, number)) = declared_operation(&comparison.canonical_body, Family::Metadata) else {
        return Ok(None);
    };
    let packet = &archive()?.packets.metadata;
    let wrapper = &packet["wrappers"][name];
    for (function, key) in [(ordinary, "ordinary"), (comparison, "comparison")] {
        if (function.arch.as_str(), function.os.as_str()) != native::LINUX_X86_64
            || wrapper[key]["impl_hash"] != function.impl_hash
            || wrapper[key]["body_hash"] != function.body_hash
            || wrapper["signature_hash"] != function.function_signature_hash
            || wrapper["provided_contract_hash"] != function.provided_contract_hash
        {
            return Ok(None);
        }
    }
    let builtin = &packet[crate::receipt_fields::PRIMITIVE];
    let inputs = obligations::dependent_provider_inputs(archive()?.approval.archived_primitive.version.as_str(), &json!({}))?;
    if (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
        || binding.interface.version_hash != archive()?.approval.archived_primitive.version.as_str()
        || binding.provider_inputs_hash.as_deref() != Some(inputs.as_str())
        || builtin["provider_inputs_hash"] != inputs
        || builtin["binding"] != serde_json::to_value(&binding.interface)?
        || builtin["impl_hash"] != edge.callee_impl_hash
        || builtin["binding"]["required_contract_hash"] != edge.required_contract_hash
        || wrapper["ordinary"]["canonical_ast"] != ordinary.canonical_body
        || &wrapper["ordinary"]["primitive_obligation"] != obligation
    {
        return Ok(None);
    }
    let rules = serde_json::from_value(packet["catalog"]["contract_rules"].clone())?;
    let catalog = Registry::catalog(&rules)?.ok_or_else(|| validation("absent stat catalog"))?;
    if hash(&catalog)? != archive()?.approval.catalogs.metadata.as_str() || packet["catalog"]["digest"] != archive()?.approval.catalogs.metadata.as_str() {
        return Err(validation("Linux metadata catalog identity changed"));
    }
    let recorded = &catalog["wrappers"][&comparison.impl_hash];
    if !matches!(serde_json::from_value::<Entry>(recorded.clone())?, Entry::Recorded {
        syscall, number: id, provided_contract_hash, primitive_implementation_hash,
        outcome: Outcome::ValueRange { min_success: 0, max_success: 0,
            meaning: ValueMeaning::Status, can_fail: true }, effects, ..
    } if syscall == name && id == number && provided_contract_hash == ordinary.provided_contract_hash
        && primitive_implementation_hash == edge.callee_impl_hash
        && matches!(effects.as_slice(), [Effect::ModifyUserBuffer, Effect::ObserveFileMetadata]))
    {
        return Err(validation("wrong Linux metadata status or output effects"));
    }
    let (ordinary, edge, obligation) = live;
    let mut evidence = json!({
        "status": "CONDITIONAL", "catalog_digest": archive()?.approval.catalogs.metadata.as_str(), "review_digest": archive()?.approval.packets.metadata.as_str(),
        "ordinary_implementation_hash": ordinary.impl_hash,
        "reviewed_implementation_hash": comparison.impl_hash,
        "primitive_obligation_hash": obligation["obligation_hash"],
        "verification_context_hash": obligation["verification_context_hash"],
        "conditional_metadata": {
            "assumptions": catalog["assumptions"], "rule": recorded, "frame": packet["frame"],
        },
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-ordinary-metadata-correspondence/v1",
        &evidence,
        edge
    ))?);
    Ok(Some(evidence))
}
