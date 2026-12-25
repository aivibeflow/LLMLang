//! Exact ordinary stat/fstat correspondence. The catalog is local to these
//! two checked projections and cannot be used by the general registry loader.
use super::*;
use llmlang_spg::semantic_identity::SemanticFunction;

const REVIEW: &str = "e321ab90a71dd9f62829827792205c2aac66dc3ca44a960fc49311fe4cc87b56";
const CATALOG: &str = "9509ef568203da09957cbd5e9ca5b19bd6c4f572d9e7be47e0308eca92be36f5";

/// Bind both representations and the exact primitive selection to one copy frame.
pub(crate) fn correspondence(
    ordinary: &SemanticFunction,
    comparison: &SemanticFunction,
    edge: &obligations::ResolvedCall,
    obligation: &Value,
) -> Result<Option<Value>> {
    let Some(binding) = &edge.binding else {
        return Ok(None);
    };
    let (name, number) = match comparison.canonical_body["body"]["number_operand"].as_u64() {
        Some(4) => ("stat", 4),
        Some(5) => ("fstat", 5),
        _ => return Ok(None),
    };
    let packet: Value = serde_json::from_str(include_str!(
        "../../../reports/implementation-073-075-linux-metadata-review.json"
    ))?;
    if hash(&packet)? != REVIEW {
        return Err(validation("Linux metadata review identity changed"));
    }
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
    let builtin = &packet["builtin"];
    let inputs = obligations::dependent_provider_inputs(UNIFIED_IO_BUILTIN_VERSION, &json!({}))?;
    if (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
        || binding.interface.version_hash != UNIFIED_IO_BUILTIN_VERSION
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
    if hash(&catalog)? != CATALOG || packet["catalog"]["digest"] != CATALOG {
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
    let mut evidence = json!({
        "status": "CONDITIONAL", "catalog_digest": CATALOG, "review_digest": REVIEW,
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
