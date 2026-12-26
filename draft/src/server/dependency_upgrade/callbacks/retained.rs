//! A closed application has one exact, local consumer. Its retained
//! requirement is independent of the provider revision chosen for a build.
use super::*;
use llmlang_spg::checked_callback as checked;

pub(crate) fn premises(
    owner: &Program,
    caller: &str,
    call: &PackageCall,
    target: native::Target<'_>,
) -> Result<Value> {
    let package = owner.package();
    let wrapper = &package.tables["functions"][caller];
    let app = Application::from_body(&wrapper["canonical_body"])
        .map_err(validation)?
        .ok_or_else(|| validation("missing callback application"))?;
    let consumer = package.tables["functions"]
        .get(&app.consumer.impl_hash)
        .ok_or_else(|| validation("missing exact callback consumer"))?;
    let signature = package
        .function_signature(consumer)
        .map_err(validation)?
        .typed;
    let required = checked::requirement(&signature["parameters"][1]["type"])
        .map_err(validation)?
        .ok_or_else(|| validation("missing callback requirement"))?;
    if !matches!(&app.target, Target::PackageCall(site) if site == call)
        || required.signature_hash != call.function_signature_hash
        || required.required_contract_hash != call.required_contract_hash
        || !llmlang_spg::target_matches(
            llmlang_spg::target_scope(consumer).map_err(validation)?,
            target,
        )
        || consumer["canonical_body"] != checked::consumer_body(&signature).map_err(validation)?
    {
        return Err(validation(
            "incompatible retained callback consumer or target",
        ));
    }
    let requirement = package.tables["interfaces"]
        .get(&call.required_interface_hash)
        .ok_or_else(|| validation("missing retained callback interface"))?;
    if requirement["name"] != call.qualified_interface
        || requirement["function_signature_hash"] != required.signature_hash
        || requirement["public_contract_hash"] != required.required_contract_hash
    {
        return Err(validation("changed retained callback interface"));
    }
    let boundary = package
        .function_signature(requirement)
        .map_err(validation)?;
    let (kind, layout) = if checked::record_operand(&signature).is_some() {
        // Only this ABI has an admitted field model. Never reuse its layout
        // as evidence for another target.
        if target != native::LINUX_X86_64 {
            return Err(validation(
                "no record callback layout proof for this target",
            ));
        }
        let layouts = llmlang_spg::abi_contract::foreign_layouts(
            &package.tables,
            llmlang_spg::LINUX_X86_64_C_ABI,
            std::iter::once(&signature["result"]),
        )
        .map_err(validation)?;
        ("owned_record", Some(hash(&layouts.exact)?))
    } else if checked::pointer_shape(&signature) {
        ("unsafe_pointer_identity", None)
    } else {
        ("scalar", None)
    };
    let inputs = json!({
        "language":owner.manifest.language_version,
        "registry":owner.manifest.language_component_registry_digest,
        "caller":caller,"consumer":app.consumer,"requirement":call,
        "boundary":loans::boundary(&boundary,&boundary,&boundary)?,
        "kind":kind,"layout":layout
    });
    Ok(json!({"inputs":inputs,"digest":hash(&("llmlang-retained-callback/v1",&inputs))?}))
}

pub(crate) fn pointer_proof(
    provider: &Program,
    implementation: &str,
    call: &PackageCall,
    interface: &str,
    public: &str,
) -> Result<Value> {
    let empty = llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY;
    if interface != call.required_interface_hash
        || public != empty
        || call.required_contract_hash != empty
    {
        return Err(validation(
            "pointer callback requires an exact pinned interface and contract",
        ));
    }
    let function = &provider.tables["functions"][implementation];
    identity_leaf(&provider.package(), function)?;
    Ok(json!({"backend":"pointer_identity",
        "query_hash":hash(&("pointer-identity/v2",implementation,call.function_signature_hash.as_str(),
            public,&provider.manifest.language_version,&provider.manifest.language_component_registry_digest))?}))
}

/// A changed import behind an unchanged relay can affect a checked
/// callback even when its caller has no explicit only_features rule.
/// Follow the tentative provider on every edge of the scalar application.
/// Pointer and record providers are closed leaves checked at their own sites.
pub(in crate::dependency_upgrade) fn incoming(
    server: &Server,
    owner: &Program,
    replacement: &Program,
) -> Result<()> {
    let mut targets = None;
    for (id, row) in &owner.tables["functions"] {
        if row["canonical_body"]["body"]["kind"] != "checked_apply" {
            continue;
        }
        if checked::identity_shape(
            &owner
                .package()
                .function_signature(row)
                .map_err(validation)?
                .typed,
        ) {
            continue;
        }
        if targets.is_none() {
            targets = Some(caller_targets(owner)?);
        }
        if let Some(selected) = targets.as_ref().unwrap().get(id) {
            for &target in selected {
                effects::resolve_in(server, owner, id, target, Some(replacement))?;
            }
        }
    }
    Ok(())
}
