//! Owner-approved comparison identities for five ordinary Linux wrappers.
//! These rules are deliberately excluded from general catalog admission.
use super::*;
use llmlang_spg::semantic_identity::SemanticFunction;

const REVIEW: &str = "3d49d8f129b56f3ceeab2ddef1ec4cc54a0b18bfaf92d7ea59299e50ac102294";
const CATALOG: &str = "071720bd75682603180532986d6b461091e6d4dacec9c92f474b62e5635e5843";

fn packet() -> Result<Value> {
    let packet: Value = serde_json::from_str(include_str!(
        "../../../reports/implementation-080-scalar-approved.json"
    ))?;
    if hash(&packet)? != REVIEW || packet["status"] != "approved" {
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
    let review = packet()?;
    for wrapper in review["wrappers"].as_object().unwrap().values() {
        let pin = &wrapper["proposed"];
        if pin["impl_hash"] == function["impl_hash"] || pin["interface_hash"] == interface {
            if owner != "syscalls"
                || exported
                || pin["interface_hash"] != interface
                || pin["impl_hash"] != function["impl_hash"]
                || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
            {
                return Err(validation("expected exact ordinary scalar syscall binding"));
            }
        }
    }
    Ok(())
}

/// Reconstruct the approved catalog and check the complete primitive obligation.
pub(crate) fn correspondence(
    ordinary: &SemanticFunction,
    comparison: &SemanticFunction,
    edge: &obligations::ResolvedCall,
    obligation: &Value,
) -> Result<Option<Value>> {
    let Some(binding) = &edge.binding else {
        return Ok(None);
    };
    let packet = packet()?;
    let rules = serde_json::from_value(packet["contract_rules"].clone())?;
    let catalog = Registry::catalog(&rules)?.ok_or_else(|| validation("missing scalar catalog"))?;
    if hash(&catalog)? != CATALOG || packet["catalog_digest"] != CATALOG {
        return Err(validation("wrong Linux scalar catalog"));
    }
    let rule = &catalog["wrappers"][&comparison.impl_hash];
    let Some(name) = rule["syscall"].as_str() else {
        return Ok(None);
    };
    let wrapper = &packet["wrappers"][name];
    let pin = &wrapper["proposed"];
    let builtin = &packet["builtin"];
    if pin["impl_hash"] != ordinary.impl_hash
        || pin["body_hash"] != ordinary.body_hash
        || wrapper["comparison"] != comparison.impl_hash
        || wrapper["comparison_body_hash"] != comparison.body_hash
        || wrapper["signature_hash"] != ordinary.function_signature_hash
        || wrapper["signature_hash"] != comparison.function_signature_hash
        || &wrapper["primitive_obligation"] != obligation
        || rule["provided_contract_hash"] != ordinary.provided_contract_hash
        || rule["primitive_implementation_hash"] != edge.callee_impl_hash
        || builtin["implementations"]["builtin.syscall"] != edge.callee_impl_hash
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
        || binding.interface.name != "builtin.syscall"
        || binding.interface.required_contract_hash != edge.required_contract_hash
        || rule["provided_contract_hash"] != edge.required_contract_hash
        || binding.interface.version_hash != UNIFIED_IO_BUILTIN_VERSION
        || binding.provider_inputs_hash.as_deref() != builtin["provider_inputs_hash"].as_str()
    {
        return Ok(None);
    }
    let mut evidence = json!({
        "status":"CONDITIONAL","catalog_digest":CATALOG,"review_digest":REVIEW,
        "ordinary_implementation_hash":ordinary.impl_hash,"reviewed_implementation_hash":comparison.impl_hash,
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
