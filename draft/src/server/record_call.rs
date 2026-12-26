//! Model whole copyable tail calls from their public state boundaries.
//! Existing mutation calls re-index the checked writes in the caller's
//! place space where the two operation-exit boundaries coincide.
use super::{
    changes, decimal_write, native, obligations::ResolvedCall, record_mutation,
    structural_result::CheckedRow, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        parse_body_type_annotation, BodyType, DirectCall, PackageCall, RecordCallSignature,
    },
    named_function_text::{
        record_call,
        record_mutation::{Body, Read, Step},
        NamedFunctionText,
    },
    structure::receiver_type,
    FunctionSignature,
};
use serde_json::{json, Value};

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == record_call::KIND
}
/// Shared single-tail selection for records and by-value generic sums.
pub(super) fn tail(row: &Value) -> bool {
    covers(row) || super::sum_call::covers(row)
}
pub(super) struct Checked {
    pub generic_sum: bool,
    pub name: String,
    pub call: ResolvedCall,
    pub outcome: CheckedRow,
    pub jobs: Vec<Value>,
}
impl Checked {
    pub fn select(
        &self,
        package: &Package,
        catalog: &native::Catalog,
    ) -> Result<Vec<ResolvedCall>> {
        if self.generic_sum {
            return super::sum_call::select(package, catalog, &self.name, self.call.clone());
        }
        decimal_write::select_named_bindings(
            package,
            catalog,
            [self.call.clone()],
            [self.name.as_str()],
        )
    }
}

pub(super) fn exact_type(package: &Package, pin: &str) -> Result<String> {
    let layouts = changes::exact_layouts(package, &[])?;
    let mut matches = layouts
        .values()
        .filter(|layout| {
            // Mutation lowering is Linux-only. Other ABI roots of the
            // same nominal declaration cannot witness this loan.
            let profile = layout.target_abi_profile();
            layout.declaration_hash() == pin
                && profile.abi == llmlang_spg::LINUX_X86_64_C_ABI
                && profile.version == 1
        });
    let layout = matches
        .next()
        .filter(|_| matches.next().is_none())
        .ok_or_else(|| validation("expected a unique record layout"))?;
    let ty = layout.type_hash().map_err(validation)?;
    if !package.tables["structure_types"].contains_key(&ty) {
        return Err(validation("missing exact record type"));
    }
    Ok(ty)
}

// Called only for declarations without a local selection. A prototype
// and a versioned native import establish the requested representation.
// retain() checks it against the owning publication before admission.
pub(super) fn retained_layout(package: &Package, name: &str) -> Result<Option<String>> {
    let Some((slot, _)) = name.rsplit_once('.') else {
        return Ok(None);
    };
    let mut declarations = package.tables["structures"]
        .iter()
        .filter(|(_, d)| d["canonical_declaration"]["name"] == name);
    let Some((pin, _)) = declarations
        .next()
        .filter(|_| declarations.next().is_none())
    else {
        return Ok(None);
    };
    if requirements(package, slot, pin)?.is_empty() {
        return Ok(None);
    }
    let ty = exact_type(package, pin)?;
    Ok(package.tables["structure_types"][&ty]["layout_hash"]
        .as_str()
        .map(str::to_owned))
}

fn requirements(local: &Package, slot: &str, pin: &str) -> Result<Vec<PackageCall>> {
    use llmlang_spg::unified_imports::{from_rows, ImportType};
    if !from_rows(&local.tables["imports"], false)
        .map_err(validation)?
        .iter()
        .any(|r| r.library == slot && r.kind == ImportType::NativePackage && r.version.is_some())
    {
        return Ok(Vec::new());
    }
    let mut calls = Vec::new();
    for interface in local.tables["interfaces"].values() {
        let Some(qualified) = interface["name"]
            .as_str()
            .filter(|n| n.rsplit_once('.').is_some_and(|(s, _)| s == slot))
        else {
            continue;
        };
        let signature = local.function_signature(interface).map_err(validation)?;
        let mut pending = signature.typed["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| receiver_type(&p["type"]).map(|(h, _)| h.to_owned()))
            .collect::<Vec<_>>();
        // Explicit construction can return a different logical revision
        // from every input. Retain its full physical dependency closure.
        let all_sources = !pending.is_empty() && signature.typed["parameters"].as_array()
            .is_some_and(|args| args.iter().all(|a| a["type"]["struct_impl_hash"].is_string())
                || args.iter().all(|a| a["type"]["borrow"] == "shared")
                || record_call::mixed_owner(args.iter().map(|a| &a["type"])).is_some());
        if (pending.len() == 1 || all_sources) && local.tables["contract_rules"].values()
            .any(|r| r["contract_hash"] == interface["public_contract_hash"] && super::record_result::is_record_result(r))
        {
            if let Some(result) = signature.typed["result"]["struct_impl_hash"].as_str() {
                pending.push(result.into());
            }
        }
        let mut visited = std::collections::BTreeSet::new();
        while let Some(h) = pending.pop() {
            if !visited.insert(h.clone()) {
                continue;
            }
            if h == pin {
                calls.push(changes::pinned_package_requirement(local, slot, qualified)?);
                break;
            }
            let d = super::native_record::declaration(local, &h)?;
            pending.extend(d.parents.into_iter().map(|p| p.struct_impl_hash));
            pending.extend(d.fields.into_iter().filter_map(|f| match f.kind {
                llmlang_spg::structure::MemberType::Structure { struct_impl_hash } => {
                    Some(struct_impl_hash)
                }
                _ => None,
            }));
        }
    }
    Ok(calls)
}

pub(super) fn retain(
    server: &super::Server,
    owner: &super::Program,
    pin: &str,
    name: &str,
    declaration: &Value,
) -> Result<bool> {
    use llmlang_spg::unified_imports;
    let Some((slot, _)) = name.rsplit_once('.') else {
        return Ok(false);
    };
    if !owner.unified {
        return Ok(false);
    }
    let local = owner.package();
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let Ok(import) =
        unified_imports::resolve_import(&imports, slot, unified_imports::ImportType::NativePackage)
    else {
        return Ok(false);
    };
    let mut pins = super::unified_resolution::RequiredPins::default();
    pins.path.push(owner.name.clone());
    let Some((_, provider)) = pins.select(server, owner, import)? else {
        return Ok(false);
    };
    if import.version.as_deref() != Some(super::Server::unified_version_hash(provider)?)
        || provider.tables["structures"].get(pin) != Some(declaration)
    {
        return Ok(false);
    }
    let ty = exact_type(&local, pin)?;
    let d = super::native_record::declaration(&local, pin)?;
    let mut selected = provider.tables["structure_bindings"].values().filter(|b| {
        b["structure_name"] == name
            && b["target_abi_profile"]["abi"] == llmlang_spg::LINUX_X86_64_C_ABI
            && b["target_abi_profile"]["version"] == 1
    });
    if !selected.next().is_some_and(|b| b["type_hash"] == ty)
        || selected.next().is_some()
        || exact_type(&provider.package(), pin)? != ty
    {
        return Err(validation(
            "expected exact selected provider structure type",
        ));
    }
    // Exact layout agreement alone cannot retain a foreign package's
    // ownership or release obligations in the local caller.
    if d.resource.is_some() {
        return Err(validation("cannot retain imported resource ownership for a record call"));
    }
    if d.cleanup.is_some() {
        return Err(validation(format!(
            "cannot retain {name} for a record call without imported cleanup evidence"
        )));
    }
    // A constructor result is not a mutation receiver. Retain only this
    // by-value result prototype, without extending retained_layout's
    // receiver traversal or conferring a socket pointer capability.
    const LOOPBACK: &str = "linux_net.sockaddr_in_loopback";
    if name == "linux_net.SockaddrIn"
        && local.tables["interfaces"]
            .values()
            .any(|r| r["name"] == LOOPBACK)
    {
        let reference = changes::pinned_package_requirement(&local, slot, LOOPBACK)?;
        let binding = super::publication::select_package_binding(
            provider,
            &reference,
            LOOPBACK,
            native::LINUX_X86_64,
        )?;
        let package = provider.package();
        let callee = &package.tables["functions"][binding.implementation_hash];
        let signature = package.function_signature(callee).map_err(validation)?;
        let expected = format!(r#"(port: U16) -> {{"struct_impl_hash":"{pin}"}}"#);
        if binding.interface_hash != reference.required_interface_hash
            || callee["provided_contract_hash"] != reference.required_contract_hash
            || callee["function_signature_hash"] != reference.function_signature_hash
            || callee["named_text"]["record_constructor_type_hash"] != ty
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != expected
            || llmlang_spg::target_scope(callee).map_err(validation)? != native::LINUX_X86_64
        {
            return Err(validation("expected exact Linux SockaddrIn constructor"));
        }
        let row = package.tables["structure_types"][&ty]["layout_hash"]
            .as_str()
            .and_then(|layout| package.tables["structure_layouts"].get(layout))
            .ok_or_else(|| validation("missing selected SockaddrIn layout"))?;
        let abi = serde_json::from_value(row["target_abi_profile"].clone())?;
        changes::checked_sockaddr_layout(
            pin,
            &declaration["canonical_declaration"],
            row,
            &ty,
            &abi,
        )?;
        return Ok(super::structural_result::checked_row(&package, callee)?.is_some());
    }
    let mut retained = false;
    for reference in requirements(&local, slot, pin)? {
        // A valid sibling prototype must not mask a changed multi-value
        // binding that imports the same declaration.
        let signature = local.function_signature(&json!({
            "function_signature_hash":reference.function_signature_hash
        })).map_err(validation)?;
        let copies = multiple_values(&signature);
        let relation = local.tables["contract_rules"].values().any(|r|
            r["contract_hash"] == reference.required_contract_hash && super::record_result::is_record_result(r));
        if retained && !copies && !relation {
            continue;
        }
        let qualified = &reference.qualified_interface;
        let binding = super::publication::select_package_binding(
            provider,
            &reference,
            qualified,
            native::LINUX_X86_64,
        )?;
        let callee = &provider.tables["functions"][binding.implementation_hash];
        if binding.interface_hash == reference.required_interface_hash
            && callee["provided_contract_hash"] == reference.required_contract_hash
            && callee["function_signature_hash"] == reference.function_signature_hash
            && callee["canonical_body"]["body"]["kind"]
                == llmlang_spg::named_function_text::record_mutation::KIND
        {
            record_mutation::checked(&provider.package(), callee)?;
            retained = true;
        } else if binding.interface_hash == reference.required_interface_hash
            && callee["provided_contract_hash"] == reference.required_contract_hash
            && callee["function_signature_hash"] == reference.function_signature_hash
            && callee["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND
            && provider.tables["contract_rules"].values().any(|r|
                r["contract_hash"] == reference.required_contract_hash && super::record_result::is_record_result(r))
        {
            super::parent_record::checked(&provider.package(),callee)?;
            retained = true;
        } else if copies || relation {
            return Err(validation("changed selected multi-value record contract or provider"));
        }
    }
    Ok(retained)
}

pub(super) fn external(row: &Value) -> Result<Option<PackageCall>> {
    let call = &row["canonical_body"]["body"]["call"];
    if tail(row) && call["kind"] == "package_call" {
        return Ok(Some(serde_json::from_value(call["reference"].clone())?));
    }
    Ok(None)
}

fn arguments(
    package: &Package,
    sig: &FunctionSignature,
    source: &str,
) -> Result<(String, Vec<usize>, Vec<Vec<String>>, Vec<Value>)> {
    let (name, slots, paths, shared) =
        record_call::arguments(&sig.typed, source).map_err(validation)?;
    let mut types = Vec::new();
    for (i, slot) in slots.iter().enumerate() {
        let mut ty = sig.typed["parameters"][*slot]["type"].clone();
        if let Some(path) = paths.get(i) {
            for field in path {
                let (pin, _) =
                    receiver_type(&ty).ok_or_else(|| validation("expected exclusive parent"))?;
                let decl = super::native_record::declaration(package, pin)?;
                let Some(llmlang_spg::structure::MemberType::Structure { struct_impl_hash }) =
                    super::native_record::member_type(&decl, field)
                else {
                    return Err(validation(
                        "unknown explicit parent projection or record field",
                    ));
                };
                let mode = if shared.contains(&i) {
                    "shared"
                } else {
                    "exclusive"
                };
                ty = json!({"borrow":mode,"type":{"struct_impl_hash":struct_impl_hash}});
            }
        }
        types.push(ty);
    }
    Ok((name, slots, paths, types))
}

fn join(sig: &FunctionSignature, source: &str, ast: &Value) -> Result<(NamedFunctionText, Value)> {
    let arm: record_call::Body = serde_json::from_value(ast["body"].clone())?;
    record_call::project(&sig.typed, source, arm.call.reference, arm.call.signature)
        .map_err(validation)
}

pub(super) fn multiple_values(sig: &FunctionSignature) -> bool {
    sig.typed["parameters"].as_array().is_some_and(|args|
        args.iter().filter(|a| a["type"]["struct_impl_hash"].is_string()).count() > 1)
}

// Multiple explicit copies can carry just their public state invariants.
// Additional scalar inputs require the complete integer field mapping.
pub(super) fn value_call(package: &Package, sig: &FunctionSignature, provided: &str) -> Result<bool> {
    let rules = package.tables["contract_rules"].values()
        .filter(|r| r["contract_hash"] == provided).collect::<Vec<_>>();
    let args = sig.typed["parameters"].as_array().ok_or_else(|| validation("missing parameters"))?;
    let fixed_integer = |v: &Value| matches!(v.as_str(), Some("U8" | "U16" | "U32" | "U64" | "I8" | "I16" | "I32" | "I64"));
    let records = args.iter().map(|a| &a["type"])
        .filter(|ty| ty["struct_impl_hash"].is_string()).collect::<Vec<_>>();
    if rules.is_empty() && records.len() <= 1 && !args.iter().any(|a| fixed_integer(&a["type"])) {
        return Ok(false);
    }
    let result = &sig.typed["result"];
    let mapping = matches!(rules.as_slice(), [r] if super::record_result::is_record_result(r));
    if mapping && !args.is_empty() && result["struct_impl_hash"].is_string()
        && (args.len() == records.len() || args.iter().all(|p|p["type"]["borrow"]=="shared")
            || record_call::mixed_owner(args.iter().map(|p| &p["type"])).is_some()) {
        let transfer = super::record_result::transfer_slot(&sig.typed).is_some();
        for ty in args.iter().map(|p| &p["type"]).chain([result]) {
            super::record_result::view(package, ty, transfer)?;
        }
        return Ok(true);
    }
    if !records.contains(&result)
        || (mapping && !args.iter().any(|a| fixed_integer(&a["type"])))
        || (!mapping && (!rules.is_empty() || records.len() != args.len()))
        || args.iter().any(|a| !a["type"]["struct_impl_hash"].is_string() && !fixed_integer(&a["type"]))
    {
        return Err(validation("expected whole record values or an exact record_result with integer inputs"));
    }
    for ty in records {
        let pin = ty["struct_impl_hash"].as_str().ok_or_else(|| validation("missing record input"))?;
        let d = super::native_record::declaration(package, pin)?;
        let composed = !d.parents.is_empty() || d.fields.iter().any(|f|
            matches!(f.kind, llmlang_spg::structure::MemberType::Structure { .. }));
        if composed && !mapping {
            // Imported requirements must pass the physical walk at authoring,
            // before the selected provider is available for verification.
            let shape = Body::whole(ty).map_err(validation)?;
            super::parent_record::mutation(package, &shape, syn::parse_quote!({}), &[], false)?;
        } else {
            super::structural_result::record_layout(package, pin, "result call", true)?;
        }
        if d.copy_policy != llmlang_spg::structure::CopyPolicy::Copyable
            || d.contract_hash.is_none()
            || (mapping && d.fields.iter().any(|f| !matches!(&f.kind,
                llmlang_spg::structure::MemberType::Scalar(k) if fixed_integer(&json!(k)))))
        {
            return Err(validation("expected copyable static records with integer fields for record_result"));
        }
    }
    Ok(true)
}

pub(super) fn author(
    package: &Package,
    owner: &str,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    if let Some(arms) = record_call::arms(&sig.typed, source).map_err(validation)? {
        // Invariant-only whole copies may permute their inputs independently
        // on each arm. A scalar result mapping still needs one substitution.
        if value_call(package, &arms.signature, provided)?
            && package.tables["contract_rules"].values().any(|r| r["contract_hash"] == provided)
        {
            return Err(validation("record_result requires one unconditional call"));
        }
        let (_, yes) = author(package, owner, &arms.signature, provided, &arms.yes, target)?;
        let (_, no) = author(package, owner, &arms.signature, provided, &arms.no, target)?;
        if yes["body"]["call"]["reference"] != no["body"]["call"]["reference"]
            || yes["body"]["call"]["signature"] != no["body"]["call"]["signature"]
        {
            return Err(validation("record branches disagree on provider or type"));
        }
        return join(sig, source, &no);
    }
    let (name, slots, _, types) = arguments(package, sig, source)?;
    let slot = name
        .rsplit_once('.')
        .ok_or_else(|| validation("missing record owner"))?
        .0;
    if slot == owner {
        let (text, ast, _) = project(package, sig, provided, source, target, None)?;
        return Ok((text, ast));
    }
    value_call(package, sig, provided)?;
    let reference = changes::pinned_package_requirement(package, slot, &name)?;
    let required = package
        .function_signature(&json!({"function_signature_hash":reference.function_signature_hash}))
        .map_err(validation)?;
    let params = required.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing record parameters"))?;
    if target != native::LINUX_X86_64
        || provided != reference.required_contract_hash
        || required.typed["result"] != sig.typed["result"]
        || params.len() != slots.len()
        || types.iter().zip(params).any(|(ty, p)| *ty != p["type"])
    {
        return Err(validation(
            "incompatible record prototype, loan mode or contract",
        ));
    }
    let record = |v: &Value| -> Result<BodyType> {
        if let Some(t) = v.as_str() {
            return parse_body_type_annotation(t).map_err(validation);
        }
        let (pin, _) = receiver_type(v).ok_or_else(|| validation("expected record argument"))?;
        Ok(BodyType::Record(exact_type(package, pin)?))
    };
    let result = match sig.typed["result"].as_str() {
        Some("Unit") => BodyType::Unit,
        Some(t) => parse_body_type_annotation(t).map_err(validation)?,
        None => record(&sig.typed["result"])?,
    };
    let signature = RecordCallSignature {
        parameters: params
            .iter()
            .map(|p| record(&p["type"]))
            .collect::<Result<_>>()?,
        result,
    };
    record_call::project(
        &sig.typed,
        source,
        record_call::Reference::Package(reference),
        signature,
    )
    .map_err(validation)
}

fn project(
    package: &Package,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
    linked: Option<(PackageCall, &str)>,
) -> Result<(NamedFunctionText, Value, Checked)> {
    if let Some(arms) = record_call::arms(&sig.typed, source).map_err(validation)? {
        // Invariant-only whole copies may permute their inputs independently
        // on each arm. A scalar result mapping still needs one substitution.
        if value_call(package, &arms.signature, provided)?
            && package.tables["contract_rules"].values().any(|r| r["contract_hash"] == provided)
        {
            return Err(validation("record_result requires one unconditional call"));
        }
        let (_, _, mut yes) = project(
            package,
            &arms.signature,
            provided,
            &arms.yes,
            target,
            linked.clone(),
        )?;
        let (_, ast, mut no) =
            project(package, &arms.signature, provided, &arms.no, target, linked)?;
        if yes.call != no.call || yes.name != no.name || yes.outcome.layouts != no.outcome.layouts {
            return Err(validation("record branches disagree on binding or layouts"));
        }
        let guard = arms.guard;
        let left = yes.outcome.body;
        let right = no.outcome.body;
        no.outcome.body = syn::parse_quote!({if #guard #left #right});
        for job in &mut yes.jobs {
            job["record_call"]["guard_value"] = json!(true);
        }
        for job in &mut no.jobs {
            job["record_call"]["guard_value"] = json!(false);
        }
        no.jobs.extend(yes.jobs);
        let (text, body) = join(sig, source, &ast)?;
        return Ok((text, body, no));
    }
    changes::check_exact_function_contract(package, provided)?;
    if target != native::LINUX_X86_64 {
        return Err(validation("record forward requires Linux x86-64"));
    }
    let public_values = value_call(package, sig, provided)?;
    let (name, slots, paths, types) = arguments(package, sig, source)?;
    let provider = if let Some((r, id)) = &linked {
        let p = package.tables["functions"]
            .get(*id)
            .ok_or_else(|| validation("missing record provider"))?;
        if name != r.qualified_interface
            || r.required_contract_hash != provided
            || p["provided_contract_hash"] != provided
            || p["function_signature_hash"] != r.function_signature_hash
            || p["impl_hash"] != *id
            || llmlang_spg::target_scope(p).map_err(validation)? != target
        {
            return Err(validation("changed selected record requirement"));
        }
        p
    } else {
        decimal_write::provider(package, &name, provided)?
    };
    if provider["canonical_body"]["body"]["kind"]
        != llmlang_spg::named_function_text::record_mutation::KIND
        && !(public_values && provider["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND)
    {
        return Err(validation(
            "record call requires a checked mutation provider",
        ));
    }
    // For invariant-only whole values the declaration gives both public
    // state boundaries. Never import a provider's assignments as caller facts.
    let required = package.function_signature(provider).map_err(validation)?;
    let ty = &required.typed["result"];
    let whole = if let Some(pin) = ty["struct_impl_hash"].as_str() {
        let d = super::native_record::declaration(package, pin)?;
        paths.is_empty() && slots == [0] && types == [ty.clone()]
            && required.typed["parameters"].as_array().is_some_and(|p| matches!(p.as_slice(), [a] if a["type"] == *ty))
            && d.copy_policy == llmlang_spg::structure::CopyPolicy::Copyable
            && d.contract_hash.is_some_and(|h| !package.tables["contract_rules"].values()
                .any(|r| r["contract_hash"] == h && r["kind"] != "invariant"))
    } else { false };
    if public_values && (!paths.is_empty() || !value_call(package, &required, provided)?) {
        return Err(validation("expected an exact whole record provider"));
    }
    let (callee, mut body) = if public_values || whole {
        let shape = Body::whole(ty).map_err(validation)?;
        let (layout, _) = if public_values {
            record_mutation::result_call_plan(package, &types, ty, syn::parse_quote!({}))?
        } else {
            record_mutation::plan(package, &shape, syn::parse_quote!({}), false)?
        };
        (layout, shape)
    } else {
        let (callee, _) = record_mutation::checked(package, provider)?;
        (callee, serde_json::from_value(provider["canonical_body"]["body"].clone())?)
    };
    if body.qualified() && (!paths.is_empty() || (!body.immutable_exits() && !body.multi_update()
        && body.steps.iter().any(|s| !matches!(s, Step::ParentWrite { .. })))) {
        return Err(validation("qualified record bodies require their own direct verification"));
    }
    let parameters = sig.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing record arguments"))?;
    let formal_types = if public_values {
        required.typed["parameters"].as_array().ok_or_else(|| validation("missing required inputs"))?
            .iter().map(|p| p["type"].clone()).collect()
    } else {
        body.parameters.clone()
    };
    if body.result != sig.typed["result"]
        || slots.len() != formal_types.len()
        || types != formal_types
    {
        return Err(validation(
            "wrong record declaration, result or loan mode at call",
        ));
    }
    let record = |ty: &Value| -> Result<BodyType> {
        if let Some(t) = ty.as_str() {
            return parse_body_type_annotation(t).map_err(validation);
        }
        let (pin, _) =
            receiver_type(ty).ok_or_else(|| validation("expected exact record parameter"))?;
        let layout = callee
            .layouts
            .get(pin)
            .ok_or_else(|| validation("missing exact argument layout"))?;
        Ok(BodyType::Record(layout.type_hash().map_err(validation)?))
    };
    let result = if body.result == "Unit" {
        BodyType::Unit
    } else if let Some(t) = body.result.as_str() {
        parse_body_type_annotation(t).map_err(validation)?
    } else {
        record(&body.result)?
    };
    let signature = RecordCallSignature {
        parameters: formal_types.iter().map(record).collect::<Result<_>>()?,
        result,
    };
    let pin = provider["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing record provider"))?;
    let reference = linked
        .map(|(r, _)| record_call::Reference::Package(r))
        .unwrap_or_else(|| {
            record_call::Reference::Direct(DirectCall {
                impl_hash: pin.into(),
                required_contract_hash: provided.into(),
            })
        });
    let (text, ast) =
        record_call::project(&sig.typed, source, reference, signature).map_err(validation)?;

    let remap = |read: &mut Read| match read {
        Read::Slot(i) if *i < slots.len() => *i = slots[*i],
        Read::Field { slot, .. } => *slot = slots[*slot],
        Read::Path(path) if slots[0] != 0 => {
            *read = Read::At { slot: slots[0], path: std::mem::take(path) };
        }
        Read::At { slot, path } if slots[*slot] == 0 => *read = Read::Path(std::mem::take(path)),
        Read::At { slot, .. } => *slot = slots[*slot],
        _ => {}
    };
    let caller_types = parameters.iter().map(|p| p["type"].clone()).collect::<Vec<_>>();
    // A projected call retains callee slots until each field has been
    // qualified by its caller path. Whole arguments use a slot permutation.
    if !public_values {
        body.parameters.clone_from(&caller_types);
    }
    if paths.is_empty() && !public_values {
        for step in &mut body.steps {
            match step {
                Step::WriteAt { slot, path, value } => {
                    remap(value);
                    *slot = slots[*slot];
                    if *slot == 0 {
                        let path = std::mem::take(path);
                        *step = match value {
                            Read::I64(n) => Step::ParentWrite { path, value: *n },
                            _ => Step::WritePath {
                                path,
                                value: value.clone(),
                            },
                        };
                    }
                }
                Step::ParentWrite { path, value } => {
                    if slots[0] != 0 {
                        *step = Step::WriteAt {
                            slot: slots[0],
                            path: std::mem::take(path),
                            value: Read::I64(*value),
                        };
                    }
                }
                Step::WritePath { path, value } => {
                    remap(value);
                    if slots[0] != 0 {
                        *step = Step::WriteAt {
                            slot: slots[0],
                            path: std::mem::take(path),
                            value: value.clone(),
                        };
                    }
                }
                Step::ReturnIf { .. } => return Err(validation("unsupported projected body")),
                Step::Bind(value) => remap(value),
                Step::Write { slot, value, .. } => {
                    *slot = slots[*slot];
                    remap(value);
                }
            }
        }
        remap(&mut body.returned);
        body.ast().map_err(validation)?;
    }
    let mut syntax: syn::Block = syn::parse_str(&text.text).map_err(validation)?;
    let call = match syntax.stmts.as_mut_slice() {
        [syn::Stmt::Expr(syn::Expr::Call(c), None)] => c,
        [syn::Stmt::Expr(syn::Expr::Return(ret), _)] => match ret.expr.as_deref_mut() {
            Some(syn::Expr::Call(c)) => c,
            _ => return Err(validation("missing record return")),
        },
        _ => return Err(validation("missing record tail call")),
    };
    let function = native::source_symbol(pin);
    call.func = Box::new(syn::parse_quote!(#function));
    let (outcome, mut job) = if public_values {
        record_mutation::result_call_plan(package, &caller_types, ty, syntax)?
    } else if paths.is_empty() {
        record_mutation::plan(package, &body, syntax, false)?
    } else {
        super::parent_record::mutation(package, &body, syntax, &paths, false)?
    };
    job["record_call"] =
        json!({"callee_impl_hash":pin,"required_contract_hash":provided,"argument_slots":slots});
    if !paths.is_empty() {
        for (ty, t) in types.iter().zip(
            &ast["body"]["call"]["signature"]["parameters"]
                .as_array()
                .ok_or_else(|| validation("missing projected layout pins"))?[..],
        ) {
            let (pin, _) =
                receiver_type(ty).ok_or_else(|| validation("missing projected argument"))?;
            let layout = outcome
                .layouts
                .get(pin)
                .ok_or_else(|| validation("missing projected parent layout"))?;
            if serde_json::to_value(BodyType::Record(layout.type_hash().map_err(validation)?))?
                != *t
            {
                return Err(validation("incompatible projected parent layout"));
            }
        }
        job["record_call"]["argument_paths"] = json!(paths);
        if let Some(indices) = ast["body"]["call"].get("shared") {
            job["record_call"]["shared_arguments"] = indices.clone();
        }
    }
    let call = ResolvedCall {
        callee_impl_hash: pin.into(),
        required_contract_hash: provided.into(),
        binding: None,
    };
    Ok((
        text,
        ast,
        Checked {
            generic_sum: false,
            name,
            call,
            outcome,
            jobs: vec![job],
        },
    ))
}

pub(super) fn checked(package: &Package, row: &Value) -> Result<Checked> {
    let linked = if let Some(r) = external(row)? {
        let mut rows = package.tables["verification_obligations"]
            .values()
            .filter(|o| {
                o["kind"] == "call_compatibility"
                    && o["caller_impl_hash"] == row["impl_hash"]
                    && o["caller_required_contract_hash"] == r.required_contract_hash
            });
        Some((
            r.clone(),
            rows.next()
                .and_then(|o| o["callee_impl_hash"].as_str())
                .filter(|_| rows.next().is_none())
                .ok_or_else(|| validation("missing unique record call obligation"))?,
        ))
    } else {
        None
    };
    replay(package, row, linked)
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<Checked> {
    let r = external(row)?.ok_or_else(|| validation("expected record package call"))?;
    let key = (
        row["impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing caller"))?
            .to_owned(),
        r.clone(),
    );
    let pin = bindings
        .package_links
        .get(&key)
        .ok_or_else(|| validation("missing selected record link"))?;
    let b = bindings
        .dependent_bindings
        .get(&key)
        .ok_or_else(|| validation("missing selected record binding"))?;
    if target != native::LINUX_X86_64
        || (b.target_arch.as_str(), b.target_os.as_str()) != target
        || if super::sum_call::covers(row) {
            !llmlang_spg::target_matches((&b.binding_arch, &b.binding_os), target)
        } else {
            (b.binding_arch.as_str(), b.binding_os.as_str()) != target
        }
        || b.interface.name != r.qualified_interface
        || b.interface.interface_hash != r.required_interface_hash
        || b.interface.required_contract_hash != r.required_contract_hash
        || b.provider_inputs_hash.is_none()
    {
        return Err(validation("changed record provider interface or scope"));
    }
    let mut checked = replay(package, row, Some((r, pin)))?;
    checked.call.binding = Some(b.clone());
    Ok(checked)
}

fn replay(package: &Package, row: &Value, linked: Option<(PackageCall, &str)>) -> Result<Checked> {
    if super::sum_call::covers(row) {
        return super::sum_call::replay(package, row, linked);
    }
    let sig = package.function_signature(row).map_err(validation)?;
    let (named, ast, mut checked) = project(
        package,
        &sig,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing record call contract"))?,
        row["named_text"]["text"]
            .as_str()
            .ok_or_else(|| validation("missing named record call"))?,
        llmlang_spg::target_scope(row).map_err(validation)?,
        linked,
    )?;
    if serde_json::to_value(named)? != row["named_text"] || row["canonical_body"] != ast {
        return Err(validation(
            "record call no longer matches selected provider or contract",
        ));
    }
    for job in &mut checked.jobs {
        job["implementation_hash"] = row["impl_hash"].clone();
    }
    Ok(checked)
}
