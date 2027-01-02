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

/// A declaration's scope can cover more targets than its public bindings.
/// Calls in the body have to be valid throughout that scope (ADR-050).
pub(super) fn targets<'a>(
    scope: native::Target<'a>,
) -> impl Iterator<Item = native::Target<'static>> + 'a {
    llmlang_spg::BUILD_TARGETS
        .iter()
        .copied()
        .filter(move |&target| llmlang_spg::target_matches(scope, target))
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
    if targets(target).next().is_none() {
        return Err(validation("generic sum calls require a registered native scope"));
    }
    if !rules.is_empty() && !llmlang_spg::named_function_text::parametric_sum::observer(sig) {
        return Err(validation(
            "generic sum calls require an empty contract outside scalar observers",
        ));
    }
    structural_result::proof::check_clauses(sig, &rules)?;
    Ok(!rules.is_empty())
}

fn local(package: &Package, name: &str, provided: &str, scope: native::Target<'_>) -> Result<String> {
    let (id, api) = changes::local_interface(package, name)?
        .ok_or_else(|| validation("missing generic sum interface"))?;
    let name = api["name"].as_str().ok_or_else(|| validation("missing generic sum interface name"))?;
    if api["public_contract_hash"] != provided {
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
    // A local interface application stores one exact implementation pin.
    // Different target bindings may select it, but may not redirect it.
    let mut selected = None;
    for target in targets(scope) {
        let (_, pin) = binding.select(target, &package.tables["functions"])?;
        if selected.replace(pin).is_some_and(|previous| previous != pin) {
            return Err(validation("generic binding varies across the caller scope"));
        }
    }
    let pin = selected.ok_or_else(|| validation("no registered generic binding target"))?;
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
    scope: native::Target<'_>,
) -> Result<FunctionSignature> {
    let row = package.tables["functions"]
        .get(pin)
        .ok_or_else(|| validation("missing exact sum provider"))?;
    let provider_scope = llmlang_spg::target_scope(row).map_err(validation)?;
    if row["impl_hash"] != pin
        || row["provided_contract_hash"] != required
        || !targets(scope).all(|target| llmlang_spg::target_matches(provider_scope, target))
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
        if signature.typed.get("type_parameters").is_some() {
            ast::prototype(&signature.typed).map_err(validation)?;
        }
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
            )?
            .ok_or_else(|| validation("missing explicit generic forwarding call"))?;
            if body != row["canonical_body"] || serde_json::to_value(named)? != row["named_text"] {
                return Err(validation("changed generic forwarding requirement"));
            }
            break;
        }
        let edge = replay(package, row, None)?;
        if edge.name.is_empty() {
            native::check_direct_target(&package.tables["functions"][&edge.call.callee_impl_hash])?;
        } else if changes::qualified_call_reference(package, owner, &edge.name)?.is_some() || local(
            package,
            &edge.name,
            &edge.call.required_contract_hash,
            llmlang_spg::target_scope(row).map_err(validation)?,
        )?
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
) -> Result<Option<(NamedFunctionText, Value)>> {
    // An exact retained declaration identifies the diagnostic only.
    // Resolve each valid call below, including slot and target selection.
    let declared = |name: &str| {
        changes::local_interface(package, name)
            .ok()
            .flatten()
            .and_then(|(_, row)| package.function_signature(row).ok())
            .is_some_and(|sig| ast::prototype(&sig.typed).is_ok())
    };
    let Some(site) = ast::application(&sig.typed, source, declared).map_err(validation)? else {
        return Ok(None);
    };
    let guarded = contract(package, provided, target, &sig.typed)?;
    if sig.typed.get("type_parameters").is_some() {
        ast::prototype(&sig.typed).map_err(validation)?;
    }
    let (reference, signature) = if let Some(name) = site.name {
        if let Some(r) = changes::qualified_call_reference(package, owner, &name)? {
            if r.required_contract_hash != provided {
                return Err(validation("sum import contract differs"));
            }
            let signature = package
                .function_signature(&json!({"function_signature_hash":r.function_signature_hash}))
                .map_err(validation)?;
            (Reference::Package(r), signature)
        } else {
            let pin = local(package, &name, provided, target)?;
            let signature = provider(package, &pin, provided, sig, &site.types, target)?;
            (
                Reference::Direct(DirectCall {
                    impl_hash: pin,
                    required_contract_hash: provided.into(),
                }),
                signature,
            )
        }
    } else {
        let r = site
            .direct
            .ok_or_else(|| validation("missing explicit generic pin"))?;
        if r.required_contract_hash != provided {
            return Err(validation("sum direct contract differs"));
        }
        let signature = provider(package, &r.impl_hash, provided, sig, &site.types, target)?;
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
    .map(Some)
    .map_err(validation)
}

pub(super) fn select(
    package: &Package,
    catalog: &native::Catalog,
    name: &str,
    call: ResolvedCall,
    scope: native::Target<'_>,
) -> Result<Vec<ResolvedCall>> {
    if name.is_empty() {
        native::check_direct_target(&package.tables["functions"][&call.callee_impl_hash])?;
        return Ok(vec![call]);
    }
    let name = changes::selected_local_name(catalog, name)?;
    let b = catalog.get(name).ok_or_else(|| validation("missing selected generic interface"))?;
    let mut calls = Vec::new();
    for target in targets(scope) {
        let ((arch, os), pin) = b.select(target, &package.tables["functions"])?;
        if pin != call.callee_impl_hash
            || b.pin.required_contract_hash != call.required_contract_hash
            || b.associated
        {
            return Err(validation("changed generic sum binding"));
        }
        let mut selected = call.clone();
        selected.binding = Some(ResolvedBinding {
            target_arch: target.0.into(),
            target_os: target.1.into(),
            binding_arch: arch.into(),
            binding_os: os.into(),
            provider_inputs_hash: None,
            interface: b.pin.clone(),
        });
        calls.push(selected);
    }
    if calls.is_empty() {
        return Err(validation("no registered generic binding target"));
    }
    Ok(calls)
}

/// An imported observer may change its public and implementation
/// contracts independently. Only a concrete application of a closed
/// parametric observer has both scalar proof views here. Forwarding and
/// direct calls keep their original contract requirements.
fn observer_leaf(owner: &Package, row: &Value, provider: &Package, pin: &str) -> Result<bool> {
    if !covers(row) || !ast::observer_call(&row["canonical_body"]) {
        return Ok(false);
    }
    let function = provider.tables["functions"].get(pin)
        .ok_or_else(|| validation("missing selected generic observer"))?;
    let caller = owner.function_signature(row).map_err(validation)?;
    let signature = provider.function_signature(function).map_err(validation)?;
    Ok(!covers(function) && caller.typed.get("type_parameters").is_none()
        && structural_result::observer::covers(row, &caller.typed)
        && structural_result::observer::covers(function, &signature.typed))
}

/// This checks the owner and selection of the two prototypes. Public
/// implication and conformance still have to pass in dependency_upgrade.
pub(super) fn observer_update(
    owner: &Package, row: &Value, call: &PackageCall, provider: &Package,
    pin: &str, interface: &native::InterfacePin,
) -> Result<()> {
    if interface.name != call.qualified_interface || !observer_leaf(owner, row, provider, pin)? {
        return Err(validation("changed record provider or application contract"));
    }
    changes::exact_package_requirement_admission(owner)(call).map_err(validation)?;
    let candidate = PackageCall {
        required_interface_hash: interface.interface_hash.clone(),
        required_contract_hash: interface.required_contract_hash.clone(),
        ..call.clone()
    };
    changes::exact_package_requirement_admission(provider)(&candidate).map_err(validation)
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
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    let guarded = contract(package, provided, scope, &caller.typed)?;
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
    let actual = package.tables["functions"].get(&pin)
        .and_then(|f| f["provided_contract_hash"].as_str())
        .ok_or_else(|| validation("missing generic provider contract"))?;
    if actual != provided && !(matches!(&reference, Reference::Package(_))
        && observer_leaf(package, row, package, &pin)?)
    {
        return Err(validation("wrong sum provider contract or scope"));
    }
    let sig = provider(package, &pin, actual, &caller, &site.types, scope)?;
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
                native::generic_type_argument(&package.manifest.language_version, &caller.typed, s)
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
    let block = syn::parse_quote!({self::#symbol::<#(#types),*>(#(#args),*)});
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
    let compact = llmlang_spg::named_function_text::parametric_sum::compact_signature_type(s);
    lower_sum_type(&ast::concrete_type(&compact).map_err(validation)?)
}

pub(super) fn lower_sum_type(ty: &llmlang_spg::canonical_ast::BodyType) -> Result<syn::Type> {
    use llmlang_spg::canonical_ast::BodyType;
    match ty {
        BodyType::Record(pin) => {
            let symbol = super::native_record::symbol(pin);
            Ok(syn::parse_quote!(#symbol))
        }
        BodyType::Option(inner) => {
            let item = lower_sum_type(inner)?;
            Ok(syn::parse_quote!(Option<#item>))
        }
        BodyType::Result(a, b) => {
            let ok = lower_sum_type(a)?;
            let err = lower_sum_type(b)?;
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
