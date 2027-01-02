//! Resolve one typed shared-loan tail identically for verification and emission.
use super::{
    byte_search, native, obligations::ResolvedCall, unified_source, validation, Package, Result,
};
use llmlang_spg::semantic_identity::SemanticFunction;
use serde_json::Value;
use std::collections::BTreeSet;

mod proof;
pub(super) use proof::{context, jobs};

/// Classify the call before applying any signature-specific leaf lowerer.
pub(super) fn covers(row: &Value) -> bool {
    llmlang_spg::named_function_text::shared_forward::covers(&row["canonical_body"])
}

/// Validate the same typed, terminal operation in the linked native view
/// and in the two source packages used to derive the verification query.
fn terminal(
    source: &Package,
    row: &Value,
    package: &Package,
    selected: &str,
    reference: &llmlang_spg::canonical_ast::PackageCall,
    target: native::Target<'_>,
) -> Result<()> {
    let provider = package.tables["functions"]
        .get(selected)
        .ok_or_else(|| validation("missing linked shared sequence provider"))?;
    native::require_function_target(row, target)?;
    native::require_function_target(provider, target)?;
    let function = SemanticFunction::from_row(selected, provider).map_err(validation)?;
    let signature = package.function_signature(provider).map_err(validation)?;
    if function.function_signature_hash != reference.function_signature_hash
        || function.provided_contract_hash != reference.required_contract_hash
        || signature != source.function_signature(row).map_err(validation)?
        || !byte_search::covers(&signature.typed)
    {
        return Err(validation(
            "unsupported shared sequence provider or changed prototype",
        ));
    }
    // Only closed, checked shared operations can terminate the proof. Never
    // admit a second forwarder merely because its prototype is identical.
    unified_source::check_shared_contract(package, &reference.required_contract_hash, target)?;
    byte_search::check_row(package, provider, &signature.typed).map(|_| ())
}

/// Compare leaves only after terminal() validated both target selections.
/// A target scope or local spelling may vary without changing the formula.
pub(super) fn same_leaf(functions: &llmlang_spg::Rows, a: &str, b: &str) -> bool {
    let (Some(left), Some(right)) = (functions.get(a), functions.get(b)) else {
        return false;
    };
    ["body_hash", "canonical_body", "function_signature_hash", "provided_contract_hash"]
        .iter()
        .all(|key| left.get(*key).is_some_and(|value| right.get(*key) == Some(value)))
}

/// Recheck the caller's retained import against both products of the selected
/// target walk. Neither a matching signature nor a selected symbol suffices.
pub(super) fn select(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<ResolvedCall> {
    let reference = unified_source::shared_forward(package, row)?
        .ok_or_else(|| validation("missing shared sequence call"))?;
    let caller = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing shared caller"))?;
    let import = super::changes::pinned_native_import(package, &reference.package_slot)?;
    let key = (caller.to_owned(), reference);
    let selected = bindings
        .package_links
        .get(&key)
        .ok_or_else(|| validation("missing selected shared sequence provider"))?;
    let binding = bindings
        .dependent_bindings
        .get(&key)
        .ok_or_else(|| validation("missing shared sequence binding evidence"))?;
    let reference = &key.1;
    let pin = &binding.interface;
    if !llmlang_spg::BUILD_TARGETS.contains(&target)
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != target
        || !llmlang_spg::target_matches((&binding.binding_arch, &binding.binding_os), target)
        || pin.name != reference.qualified_interface
        || pin.interface_hash != reference.required_interface_hash
        || pin.required_contract_hash != reference.required_contract_hash
        || import.version.as_ref() != Some(&pin.version_hash)
    {
        return Err(validation(
            "shared sequence call differs from selected target or import",
        ));
    }
    llmlang_spg::check_hash(
        binding
            .provider_inputs_hash
            .as_deref()
            .ok_or_else(|| validation("missing shared provider inputs"))?,
    )
    .map_err(validation)?;
    terminal(package, row, package, selected, reference, target)?;
    Ok(ResolvedCall {
        callee_impl_hash: selected.clone(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: Some(binding.clone()),
    })
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let edge = select(package, row, bindings, target)?;
    // The validated body binds each argument to its same-typed parameter
    // slot exactly once in declaration order. Keep the checked result intact.
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing shared sequence parameters"))?;
    let args = parameters
        .iter()
        .map(|parameter| {
            let name = parameter["name"]
                .as_str()
                .ok_or_else(|| validation("missing shared sequence parameter name"))?;
            syn::parse_str::<syn::Ident>(name).map_err(validation)
        })
        .collect::<Result<Vec<_>>>()?;
    let symbol = native::source_symbol(&edge.callee_impl_hash);
    Ok((
        syn::parse_quote!({ self::#symbol(#(#args),*) }),
        BTreeSet::from([edge]),
    ))
}
