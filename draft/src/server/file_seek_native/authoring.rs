//! Prepare an ordinary named File.seek candidate without writing to the workspace.

use super::{validation, Result, SemanticFunction};
use crate::{changes, native, syscall_contracts::DescriptorUse, Package};
use llmlang_spg::{named_function_text::NamedFunctionText, FunctionSignature};
use serde_json::Value;

/// Candidate selection never grants the obligation or replaces the full source check.
pub(crate) fn candidate(source: &str) -> Result<Option<String>> {
    let (calls, _) = crate::scalar_source::qualified_calls(source);
    Ok(changes::descriptor_path(&calls, DescriptorUse::SEEK)?.map(str::to_owned))
}

#[test]
fn seek_candidate_requires_a_call_to_the_selected_provider() -> Result<()> {
    let path = llmlang_spg::linux_review::interface("lseek").map_err(validation)?.replace('.', "::");
    assert_eq!(candidate(&format!("{{unsafe {{ {path}(a,b,c) }} }}"))?, Some(path.replace("::", ".")));
    for body in [
        format!("{{ /* {path}(a,b,c) */ 0 }}"),
        format!("{{ let text = \"{path}(a,b,c)\"; 0 }}"),
        format!("{{ let alias = {path}; alias(a,b,c) }}"),
        format!("{{ other::{path}(a,b,c) }}"),
        format!("{{ {path}_suffix(a,b,c) }}"),
    ] {
        assert_eq!(candidate(&body)?, None);
    }
    Ok(())
}

/// Project the already resolved PutFunction prototype and braced source against the local graph.
pub(crate) fn prepare(
    owner_name: &str,
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
    path: &str,
) -> Result<SemanticFunction> {
    if !package.is_unified_profile()
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || target != native::LINUX_X86_64
    {
        return Err(validation(
            "File seek authoring requires its Linux x86-64 callable-effects owner",
        ));
    }
    let requirement = changes::descriptor_call(package, owner_name, path, DescriptorUse::SEEK)?;
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if requirement.required_contract_hash != empty || provided != empty {
        return Err(validation(
            "File seek authoring requires its exact syscall import and rule-free contracts",
        ));
    }
    let (record, _) =
        llmlang_spg::structure::receiver_type(&signature.typed["parameters"][0]["type"])
            .ok_or_else(|| validation("seek requires a descriptor receiver"))?;
    let slot = crate::native_resource::linux_descriptor(package, record, owner_name)?
        .resource
        .ok_or_else(|| validation("missing seek descriptor slot"))?;
    let (named, body) =
        NamedFunctionText::from_file_seek_field(source, signature, requirement, &slot.field)
            .map_err(validation)?;
    let mut scratch = package.clone();
    let signature_hash = scratch
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    SemanticFunction::from_projection(
        &signature_hash,
        body,
        provided,
        target.0,
        target.1,
        Some(named),
    )
    .map_err(validation)
}
