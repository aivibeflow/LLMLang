//! Separate the stable case declaration from its target-specific witness.
//! Reconstruct types in each publication before checking the selected
//! implementation. None of this selection evidence enters the caller VC.
use super::*;

/// Each side must supply its own exact interface and contract. At link
/// time both revisions are present in the combined tables, keyed by hash.
pub(crate) fn refinement(
    owner: &Package,
    provider: &Package,
    call: &PackageCall,
    pin: &native::InterfacePin,
) -> Result<&'static str> {
    if pin.name != call.qualified_interface {
        return Err(validation("changed selected mixed function_case interface"));
    }
    let selected = PackageCall {
        required_interface_hash: pin.interface_hash.clone(),
        required_contract_hash: pin.required_contract_hash.clone(),
        ..call.clone()
    };
    changes::exact_package_requirement_admission(owner)(call).map_err(validation)?;
    changes::exact_package_requirement_admission(provider)(&selected).map_err(validation)?;
    let bad = || validation("mixed package calls require pure public function_case contracts");
    let required = record_call::public_cases(owner, &call.required_contract_hash).ok_or_else(bad)?;
    let offered = record_call::public_cases(provider, &pin.required_contract_hash).ok_or_else(bad)?;
    require_function_cases(required.into_iter(), offered.into_iter())?;
    Ok(if pin.required_contract_hash == call.required_contract_hash {
        "identical_public_case_contract"
    } else {
        "required_public_cases_preserved"
    })
}

pub(super) fn boundary(
    owner: &Package,
    provider: &Package,
    call: &PackageCall,
    implementation: &str,
    pin: &native::InterfacePin,
    target: native::Target<'_>,
) -> Result<(BTreeMap<String, String>, &'static str)> {
    if target != native::LINUX_X86_64 || !provider.is_unified_profile() {
        return Err(validation("changed selected mixed function_case interface"));
    }
    let refinement = refinement(owner, provider, call, pin)?;
    let function = &provider.tables["functions"][implementation];
    let provided = function["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing mixed provider contract"))?;
    changes::check_exact_function_contract(provider, provided)?;
    if llmlang_spg::target_scope(function).map_err(validation)? != target
        || !record_result::ordinary_rules(provider, provided).is_empty()
    {
        return Err(validation(
            "expected a pure selected function_case provider",
        ));
    }

    let retained = record_call::retained_signature(owner, call, target)?;
    let selected = llmlang_spg::signature_bindings::check_binding(
        provider, &provider.tables["interfaces"][&pin.interface_hash], function,
        Some(&pin.version_hash), target,
    ).map_err(validation)?;
    if retained != selected {
        return Err(validation("changed mixed provider signature"));
    }
    changes::check_case_use(provider, &pin.required_contract_hash, || Ok(selected.signature.clone()))?;
    let mut types = BTreeMap::new();
    for record in record_call::case_records(&retained.signature)? {
        let retained = record_call::exact_type(owner, &record)?;
        if record_call::exact_type(provider, &record)? != retained {
            return Err(validation("changed mixed function_case layout"));
        }
        types.insert(record, retained);
    }
    Ok((types, refinement))
}
