//! Emit a checked Rust function pointer only at a closed application.
//! The consumer has no native entry point of its own. The C ABI is
//! confined to the explicit noncapturing thunk at the foreign call site.
use super::*;
use llmlang_spg::checked_callback::{self as checked, Application, Target as Binding};
use llmlang_spg::canonical_ast::DirectCall;

fn argument(signature: &Value, index: usize) -> Result<syn::Ident> {
    syn::parse_str(signature["parameters"][index]["name"].as_str()
        .ok_or_else(|| validation("missing checked callback parameter"))?).map_err(validation)
}

fn direct(reference: &DirectCall) -> ResolvedCall {
    ResolvedCall {
        callee_impl_hash: reference.impl_hash.clone(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: None,
    }
}

pub(super) fn lower(
    package: &Package, row: &Value, bindings: &CallBindings, target: Target<'_>,
    records: &mut native_record::Reachable,
) -> Result<Option<(syn::Block, BTreeSet<ResolvedCall>)>> {
    let ast = &row["canonical_body"];
    if crate::shared_forward::covers(row) {
        return crate::shared_forward::lower(package, row, bindings, target).map(Some);
    }
    let application = Application::from_body(ast).map_err(validation)?;
    let transform = llmlang_spg::checked_record_transform::covers(ast);
    if !transform && application.is_none() && !checked::identity_leaf(ast) && !checked::invokes_callback(ast) { return Ok(None); }
    if target != LINUX_X86_64 { return Err(validation("unsupported native callback target")); }
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let input = argument(&signature, 0)?;
    let forwarding = checked::identity_shape(&signature);
    if checked::record_operand(&signature).is_some() {
        let layouts = super::super::dependency_upgrade::callbacks::records::operand_layouts(package, &signature)?;
        records.add_foreign_layouts(&layouts)?;
    }
    if transform {
        use llmlang_spg::checked_record_transform as transform;
        let root = checked::record_operand(&signature).ok_or_else(|| validation("missing callback record"))?;
        transform::validate(&package.tables, root, ast).map_err(validation)?;
        let kind = library_type(&package.manifest.language_version,&signature["result"],false)?;
        let mut members = Vec::new();
        for (dest,source) in llmlang_spg::checked_record_transform::fields(ast).map_err(validation)? {
            let key = super::super::native_record::field_ident(&dest)?;
            let value = match source {
                transform::Projection::Copy(name) => {
                    let field = super::super::native_record::field_ident(&name)?;
                    quote::quote!(#input.#field)
                }
                transform::Projection::Rebuild { record, fields } => {
                    let ty = library_type(&package.manifest.language_version,
                        &serde_json::json!({"struct_impl_hash":record}), false)?;
                    let mut parts = Vec::new();
                    for (out, from) in fields {
                        let out = super::super::native_record::field_ident(&out)?;
                        let from = super::super::native_record::field_ident(&from)?;
                        parts.push(quote::quote!(#out: #input.#key.#from));
                    }
                    quote::quote!(#ty { #(#parts),* })
                }
            };
            members.push(quote::quote!(#key: #value));
        }
        return Ok(Some((parse_quote!({ Ok(#kind { #(#members),* }) }), BTreeSet::new())));
    }
    if checked::identity_leaf(ast) {
        super::super::dependency_upgrade::callbacks::identity_leaf(package, row)?;
        return Ok(Some((parse_quote!({ Ok(#input) }), BTreeSet::new())));
    }
    let Some(app) = application else {
        if checked::consumer_body(&signature).map_err(validation)? != *ast
            || checked::requirement(&signature["parameters"][1]["type"]).map_err(validation)?.is_none()
        {
            return Err(validation("invalid checked callback consumer"));
        }
        let callback = argument(&signature, 1)?;
        let body = if forwarding {
            parse_quote!({ unsafe { #callback(#input) } })
        } else { parse_quote!({ #callback(#input) }) };
        return Ok(Some((body, BTreeSet::new())));
    };
    // Replay the same exact forwarding and contract checks used for proof.
    super::super::unified_source::proof_ir(package, row)?;
    let consumer = source_symbol(&app.consumer.impl_hash);
    let edge = match &app.target {
        Binding::DirectCall(reference) => direct(reference),
        Binding::PackageCall(reference) => {
            let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing application"))?;
            let key = (caller.to_owned(), reference.clone());
            let selected = bindings.package_links.get(&key)
                .ok_or_else(|| validation("missing selected callback binding"))?;
            let binding = bindings.dependent_bindings.get(&key)
                .ok_or_else(|| validation("missing callback provider evidence"))?;
            if (binding.target_arch.as_str(), binding.target_os.as_str()) != target
                || !llmlang_spg::target_matches((binding.binding_arch.as_str(), binding.binding_os.as_str()), target)
                || binding.interface.name != reference.qualified_interface
                || !bindings.callbacks.admits(&key, selected, binding)
                || package.tables["functions"].get(selected)
                    .is_none_or(|f| f["function_signature_hash"] != reference.function_signature_hash)
                || binding.provider_inputs_hash.is_none()
            {
                return Err(validation("selected callback differs from the retained requirement"));
            }
            ResolvedCall {
                callee_impl_hash: selected.clone(),
                required_contract_hash: reference.required_contract_hash.clone(),
                binding: Some(binding.clone()),
            }
        }
    };
    let function = package.tables["functions"].get(&edge.callee_impl_hash)
        .ok_or_else(|| validation("missing selected callback target"))?;
    require_function_target(function, target)?;
    let callee = source_symbol(&edge.callee_impl_hash);
    let body = if forwarding {
        if let Binding::PackageCall(reference) = &app.target {
            if checked::record_operand(&signature).is_some() {
                // The publication catalog above authorizes this exact version,
                // layout closure and binding. Replay against the linked rows.
                let public = &edge.binding.as_ref()
                    .ok_or_else(|| validation("missing record provider binding"))?
                    .interface.required_contract_hash;
                let replay = super::super::dependency_upgrade::callbacks::records::selection(
                    package, package, reference, function, public)?;
                let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing callback site"))?;
                if !bindings.callbacks.admits_record(&(caller.to_owned(), reference.clone()), &replay) {
                    return Err(validation("linked callback differs from selected record proof"));
                }
            } else {
                super::super::dependency_upgrade::callbacks::identity_leaf(package, function)?;
            }
        } else {
            super::super::dependency_upgrade::callbacks::identity_leaf(package, function)?;
        }
        parse_quote!({ unsafe { #consumer(#input, #callee) } })
    } else { parse_quote!({ #consumer(#input, #callee) }) };
    Ok(Some((body, BTreeSet::from([direct(&app.consumer), edge]))))
}

pub(super) fn parameter(version: &str, typed: &Value) -> Result<Type> {
    let input = library_type(version, &typed["parameters"][0]["type"], true)?;
    let output = library_type(version, &typed["result"], false)?;
    let safety = checked::identity_shape(typed).then(|| quote!(unsafe));
    Ok(parse_quote!(#safety fn(#input) -> core::result::Result<#output, LlmlangError>))
}
