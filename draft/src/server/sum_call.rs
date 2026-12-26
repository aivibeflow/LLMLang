//! Resolve the declaration independently of the caller's explicit arguments.
//! The linked provider is rechecked before every specialization.
use super::{
    changes, native,
    obligations::{ResolvedBinding, ResolvedCall},
    record_call::Checked,
    structural_result, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{DirectCall, PackageCall},
    named_function_text::{record_call::Reference, sum_call as ast, NamedFunctionText},
    FunctionSignature,
};
use serde_json::{json, Value};

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == ast::KIND
}

fn contract(
    package: &Package,
    provided: &str,
    target: native::Target<'_>,
    sig: &Value,
) -> Result<bool> {
    changes::check_exact_function_contract(package, provided)?;
    let rules = package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == provided)
        .collect::<Vec<_>>();
    if target != native::LINUX_X86_64
        || !rules.is_empty() && !llmlang_spg::named_function_text::parametric_sum::observer(sig)
    {
        return Err(validation(
            "generic sum calls require Linux x86-64 and an empty contract outside scalar observers",
        ));
    }
    structural_result::proof::check_clauses(sig, &rules)?;
    Ok(!rules.is_empty())
}

fn local(package: &Package, name: &str, provided: &str) -> Result<String> {
    let mut entries = package.tables["interfaces"]
        .iter()
        .filter(|(_, r)| r["name"] == name);
    let (id, api) = entries
        .next()
        .ok_or_else(|| validation("missing generic sum interface"))?;
    if entries.next().is_some() || api["public_contract_hash"] != provided {
        return Err(validation("ambiguous generic sum interface or contract"));
    }
    let mut binding = native::InterfaceBinding {
        associated: false,
        version: String::new(),
        implementations: Default::default(),
        pin: native::InterfacePin {
            name: name.into(),
            interface_hash: id.clone(),
            required_contract_hash: provided.into(),
            version_hash: String::new(),
        },
    };
    for b in package.tables["bindings"]
        .values()
        .filter(|b| b["interface_hash"] == *id)
    {
        let field = |k: &str| {
            b[k].as_str()
                .map(String::from)
                .ok_or_else(|| validation("bad generic binding"))
        };
        if binding
            .implementations
            .entry(field("arch")?)
            .or_default()
            .insert(field("os")?, field("impl_hash")?)
            .is_some()
        {
            return Err(validation("ambiguous sum binding"));
        }
    }
    let (_, pin) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
    if package.tables["functions"][pin]["function_signature_hash"] != api["function_signature_hash"]
    {
        return Err(validation(
            "generic interface signature differs from provider",
        ));
    }
    Ok(pin.into())
}

fn provider(
    package: &Package,
    pin: &str,
    required: &str,
    caller: &FunctionSignature,
    types: &[String],
) -> Result<FunctionSignature> {
    let row = package.tables["functions"]
        .get(pin)
        .ok_or_else(|| validation("missing exact sum provider"))?;
    if row["impl_hash"] != pin
        || row["provided_contract_hash"] != required
        || !llmlang_spg::target_matches(
            llmlang_spg::target_scope(row).map_err(validation)?,
            native::LINUX_X86_64,
        )
    {
        return Err(validation("wrong sum provider contract or scope"));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if covers(row) {
        ast::prototype(&signature.typed).map_err(validation)?;
        if caller.typed.get("type_parameters").is_none() {
            ast::instantiate(&row["canonical_body"], types).map_err(validation)?;
        }
        // Never recursively replay from a merged table. The declaration
        // owner validates its own outgoing edge and its own exact pins.
    } else if row["canonical_body"]["body"]["kind"]
        == llmlang_spg::named_function_text::parametric_move::KIND
    {
        super::parent_record::checked_move(package, row)?;
    } else {
        structural_result::checked_generic_sum(package, row, &signature)?;
    }
    Ok(signature)
}

/// Validate the complete local prefix before linking other packages.
/// For an import the retained requirement is all that is available here.
/// Selected provider replay checks the linked body and receipt separately.
pub(super) fn check_declaration(package: &Package, owner: &str, root: &Value) -> Result<()> {
    let mut row = root;
    let mut visited = std::collections::BTreeSet::new();
    while covers(row) {
        let key = row["impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing forwarding identity"))?;
        if !visited.insert(key) {
            return Err(validation("cyclic generic forwarding"));
        }
        let signature = package.function_signature(row).map_err(validation)?;
        ast::prototype(&signature.typed).map_err(validation)?;
        if let Some(reference) = super::record_call::external(row)? {
            if reference.package_slot == owner {
                return Err(validation("self import in forwarding declaration"));
            }
            let provided = row["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing forwarding contract"))?;
            let source = row["named_text"]["text"]
                .as_str()
                .ok_or_else(|| validation("missing forwarding source"))?;
            let (named, body) = author(
                package,
                owner,
                &signature,
                provided,
                source,
                llmlang_spg::target_scope(row).map_err(validation)?,
            )?;
            if body != row["canonical_body"] || serde_json::to_value(named)? != row["named_text"] {
                return Err(validation("changed generic forwarding requirement"));
            }
            break;
        }
        let edge = replay(package, row, None)?;
        if edge.name.is_empty() {
            native::check_direct_target(&package.tables["functions"][&edge.call.callee_impl_hash])?;
        } else if local(package, &edge.name, &edge.call.required_contract_hash)?
            != edge.call.callee_impl_hash
        {
            return Err(validation("changed local forwarding binding"));
        }
        row = &package.tables["functions"][&edge.call.callee_impl_hash];
    }
    Ok(())
}

pub(super) fn author(
    package: &Package,
    owner: &str,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    let guarded = contract(package, provided, target, &sig.typed)?;
    let site = ast::parse_in(&sig.typed, source).map_err(validation)?;
    let (reference, signature) = if let Some(name) = site.name {
        let slot = name.split_once('.').unwrap().0;
        if slot == owner {
            let pin = local(package, &name, provided)?;
            let signature = provider(package, &pin, provided, sig, &site.types)?;
            (
                Reference::Direct(DirectCall {
                    impl_hash: pin,
                    required_contract_hash: provided.into(),
                }),
                signature,
            )
        } else {
            let r = changes::pinned_package_requirement(package, slot, &name)?;
            if r.required_contract_hash != provided {
                return Err(validation("sum import contract differs"));
            }
            let signature = package
                .function_signature(&json!({"function_signature_hash":r.function_signature_hash}))
                .map_err(validation)?;
            (Reference::Package(r), signature)
        }
    } else {
        let r = site
            .direct
            .ok_or_else(|| validation("missing explicit generic pin"))?;
        if r.required_contract_hash != provided {
            return Err(validation("sum direct contract differs"));
        }
        let signature = provider(package, &r.impl_hash, provided, sig, &site.types)?;
        native::check_direct_target(&package.tables["functions"][&r.impl_hash])?;
        (Reference::Direct(r), signature)
    };
    if guarded && !llmlang_spg::named_function_text::parametric_sum::observer(&signature.typed) {
        return Err(validation(
            "nonempty sum contracts require a parametric observer declaration",
        ));
    }
    ast::project(
        &sig.typed,
        source,
        reference,
        ast::prototype(&signature.typed).map_err(validation)?,
    )
    .map_err(validation)
}

pub(super) fn select(
    package: &Package,
    catalog: &native::Catalog,
    name: &str,
    mut call: ResolvedCall,
) -> Result<Vec<ResolvedCall>> {
    if name.is_empty() {
        native::check_direct_target(&package.tables["functions"][&call.callee_impl_hash])?;
    } else {
        let b = catalog
            .get(name)
            .ok_or_else(|| validation("missing selected generic interface"))?;
        let ((arch, os), pin) = b.select(native::LINUX_X86_64, &package.tables["functions"])?;
        if pin != call.callee_impl_hash
            || b.pin.required_contract_hash != call.required_contract_hash
            || b.associated
        {
            return Err(validation("changed generic sum binding"));
        }
        call.binding = Some(ResolvedBinding {
            target_arch: "x86_64".into(),
            target_os: "linux".into(),
            binding_arch: arch.into(),
            binding_os: os.into(),
            provider_inputs_hash: None,
            interface: b.pin.clone(),
        });
    }
    Ok(vec![call])
}

pub(super) fn replay(
    package: &Package,
    row: &Value,
    linked: Option<(PackageCall, &str)>,
) -> Result<Checked> {
    let caller = package.function_signature(row).map_err(validation)?;
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing sum contract"))?;
    let guarded = contract(
        package,
        provided,
        llmlang_spg::target_scope(row).map_err(validation)?,
        &caller.typed,
    )?;
    let source = row["named_text"]["text"]
        .as_str()
        .ok_or_else(|| validation("missing sum caller text"))?;
    let site = ast::parse_in(&caller.typed, source).map_err(validation)?;
    let call = &row["canonical_body"]["body"]["call"];
    let (reference, pin) = if let Some((r, pin)) = linked {
        if r.required_contract_hash != provided
            || package.tables["functions"]
                .get(pin)
                .is_none_or(|p| p["function_signature_hash"] != r.function_signature_hash)
        {
            return Err(validation(
                "wrong imported generic provider signature or contract",
            ));
        }
        (Reference::Package(r), pin.to_owned())
    } else {
        let r: DirectCall =
            serde_json::from_value(call["reference"].clone()).map_err(validation)?;
        if r.required_contract_hash != provided {
            return Err(validation("wrong sum direct contract"));
        }
        let pin = r.impl_hash.clone();
        (Reference::Direct(r), pin)
    };
    let sig = provider(package, &pin, provided, &caller, &site.types)?;
    if guarded && !llmlang_spg::named_function_text::parametric_sum::observer(&sig.typed) {
        return Err(validation(
            "nonempty sum contracts require a parametric observer declaration",
        ));
    }
    let (named, body) = ast::project(
        &caller.typed,
        source,
        reference,
        ast::prototype(&sig.typed).map_err(validation)?,
    )
    .map_err(validation)?;
    if row["named_text"] != serde_json::to_value(named)? || row["canonical_body"] != body {
        return Err(validation(
            "generic application differs from exact stored signature or provider",
        ));
    }
    let symbol = native::source_symbol(&pin);
    let types = site
        .types
        .iter()
        .map(|s| {
            if caller.typed.get("type_parameters").is_some() {
                syn::parse_str::<syn::Type>(s).map_err(validation)
            } else {
                native_type(s)
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let args = site
        .arguments
        .iter()
        .map(|s| syn::parse_str::<syn::Ident>(s).map_err(validation))
        .collect::<Result<Vec<_>>>()?;
    let block = syn::parse_quote!({#symbol::<#(#types),*>(#(#args),*)});
    Ok(Checked {
        generic_sum: true,
        name: site.name.unwrap_or_default(),
        jobs: vec![],
        call: ResolvedCall {
            callee_impl_hash: pin,
            required_contract_hash: provided.into(),
            binding: None,
        },
        outcome: structural_result::CheckedRow {
            body: block,
            layouts: Default::default(),
        },
    })
}

pub(super) fn native_type(s: &str) -> Result<syn::Type> {
    use llmlang_spg::canonical_ast::BodyType;
    fn lower(ty: &BodyType) -> Result<syn::Type> {
        match ty {
            BodyType::Option(inner) => {
                let item = lower(inner)?;
                Ok(syn::parse_quote!(Option<#item>))
            }
            BodyType::Result(a, b) => {
                let ok = lower(a)?;
                let err = lower(b)?;
                Ok(syn::parse_quote!(Result<#ok,#err>))
            }
            _ => {
                let leaf = ty
                    .unified_annotation()
                    .map_err(validation)?
                    .replace("Vector<U8>", "ByteVec");
                if !ast::scalar(&leaf) {
                    return Err(validation("unsupported concrete sum argument"));
                }
                if leaf == "ByteVec" {
                    return Ok(syn::parse_quote!(Vec<u8>));
                }
                syn::parse_str(&leaf.to_ascii_lowercase()).map_err(validation)
            }
        }
    }
    lower(&ast::concrete_type(s).map_err(validation)?)
}
