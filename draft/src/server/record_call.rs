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
    signature_bindings::{self, ResolvedSignature},
    structure::{receiver_type, ReceiverMode},
    structure_layout::{ExactLayout, TargetAbiProfile},
    FunctionSignature,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == record_call::KIND
        || record_call::method_tail(&row["canonical_body"])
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
    /// Public postconditions refer to formal slots. The method's first
    /// actual is its receiver, absent from the explicit argument list.
    pub fn public_mapping<'a>(&'a self, row: &'a Value) -> Result<(&'a [Value], &'a Value, &'a Value)> {
        let body = &row["canonical_body"]["body"];
        let (slots, reference, signature) = if record_call::method_tail(&row["canonical_body"]) {
            (&self.jobs[0]["record_call"]["argument_slots"],
             &body["statements"][0]["value"]["reference"],
             &row["named_text"]["scalar_references"][0]["signature"])
        } else {
            let call = &body["call"];
            (&call["arguments"], &call["reference"], &call["signature"])
        };
        let slots = slots.as_array().ok_or_else(|| validation("missing result arguments"))?;
        if signature["parameters"].as_array().map(Vec::len) != Some(slots.len()) {
            return Err(validation("missing result call signature"));
        }
        Ok((slots, reference, &signature["parameters"]))
    }

    pub fn select(
        &self,
        package: &Package,
        catalog: &native::Catalog,
        scope: native::Target<'_>,
    ) -> Result<Vec<ResolvedCall>> {
        if self.generic_sum {
            return super::sum_call::select(package, catalog, &self.name, self.call.clone(), scope);
        }
        if scope != native::LINUX_X86_64 {
            return Err(validation("record call requires Linux x86-64"));
        }
        decimal_write::select_named_bindings(
            package,
            catalog,
            [self.call.clone()],
            [changes::selected_local_name(catalog, &self.name)?],
        )
    }
}

fn selected_type(
    package: &Package,
    layouts: &BTreeMap<String, ExactLayout>,
    pin: &str,
) -> Result<String> {
    // Mutation lowering currently has exactly one admitted ABI. Layouts
    // of the same declaration on other targets cannot witness this loan.
    let profile = TargetAbiProfile {
        abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
        version: 1,
    };
    let layout = package.select_declaration_layout(layouts, pin, &profile).map_err(validation)?;
    let ty = layout.type_hash().map_err(validation)?;
    if !package.tables["structure_types"].contains_key(&ty) {
        return Err(validation("missing exact record type"));
    }
    Ok(ty)
}

pub(super) fn exact_type(package: &Package, pin: &str) -> Result<String> {
    selected_type(package, &changes::exact_layouts(package, &[])?, pin)
}

/// Resolve a retained prototype against the caller's exact declarations
/// before linking. Once linked, follow the supplier's selection, which
/// must independently establish the same physical types.
pub(super) fn retained_signature(
    package: &Package,
    call: &PackageCall,
    target: native::Target<'_>,
) -> Result<ResolvedSignature> {
    let interface = json!({"function_signature_hash":call.function_signature_hash});
    let prototype = package.function_signature(&interface).map_err(validation)?;
    if signature_bindings::names(&prototype).map_err(validation)?.is_empty() {
        return Ok(ResolvedSignature { signature: prototype, records: BTreeMap::new() });
    }
    let profile = TargetAbiProfile::for_native_target(target).map_err(validation)?;
    let layouts = changes::exact_layouts(package, &[])?;
    let resolved = signature_bindings::resolve_with(&prototype, |name| {
        if !llmlang_spg::unified_imports::slot_prefixes_interface(&call.package_slot, name)? {
            return Err(llmlang_spg::Error::Invalid(format!(
                "structure {name} is outside the imported package"
            )));
        }
        package.imported_structure(&call.package_slot, name, &layouts, &profile)
    }).map_err(validation)?;
    changes::check_case_use(package, &call.required_contract_hash, || Ok(resolved.signature.clone()))?;
    Ok(resolved)
}

/// Resolve the signature in the two original publications. Combining
/// tables first could let one side supply a missing or displaced layout
/// for the other. Each exact type commits to the entire inline layout,
/// including field order, byte order and nested layout identities.
pub(super) fn boundary_types(
    owner: &Package,
    provider: &Package,
    version: &str,
    call: &PackageCall,
    target: native::Target<'_>,
) -> Result<BTreeMap<String, String>> {
    if target != native::LINUX_X86_64 {
        return Err(validation("record call requires Linux x86-64"));
    }
    let interface = json!({"function_signature_hash": call.function_signature_hash});
    let public = provider.function_signature(&interface).map_err(validation)?;
    if owner.function_signature(&interface).map_err(validation)? != public {
        return Err(validation(
            "record provider signature differs from retained prototype",
        ));
    }
    let retained = retained_signature(owner, call, target)?;
    let remote = changes::exact_layouts(provider, &[])?;
    if !retained.records.is_empty() {
        let profile = TargetAbiProfile::for_native_target(target).map_err(validation)?;
        let selected = signature_bindings::resolve(
            &public, &provider.tables, &remote, Some(version), &profile,
        ).map_err(validation)?;
        if selected != retained {
            return Err(validation("changed record boundary declaration or layout"));
        }
    }
    let signature = retained.signature;
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing record parameters"))?;
    let local = changes::exact_layouts(owner, &[])?;
    let mut types = BTreeMap::new();
    for kind in parameters
        .iter()
        .map(|p| &p["type"])
        .chain([&signature.typed["result"]])
    {
        let Some((pin, _)) = receiver_type(kind) else {
            continue;
        };
        if types.contains_key(pin) {
            continue;
        }
        let retained = selected_type(owner, &local, pin)?;
        if selected_type(provider, &remote, pin)? != retained {
            return Err(validation(format!(
                "changed record boundary layout for {pin}"
            )));
        }
        types.insert(pin.to_owned(), retained);
    }
    if types.is_empty() {
        return Err(validation("expected a record at the call boundary"));
    }
    Ok(types)
}

// Called only for declarations without a local selection. A prototype
// and a versioned native import establish the requested representation.
// retain() checks it against the owning publication before admission.
pub(super) fn retained_layout(
    package: &Package,
    name: &str,
    layouts: &BTreeMap<String, ExactLayout>,
) -> Result<Option<String>> {
    let Some((slot, _)) = name.rsplit_once('.') else {
        return Ok(None);
    };
    let profile = TargetAbiProfile::for_native_target(native::LINUX_X86_64).map_err(validation)?;
    let matching = layouts.values().filter(|layout| {
        layout.target_abi_profile() == &profile && package.tables["structures"]
            .get(layout.declaration_hash()).is_some_and(|row| row["canonical_declaration"]["name"] == name)
    });
    for layout in matching {
        if !requirements(package, slot, layout.declaration_hash())?.is_empty() {
            let retained = package.imported_structure(slot, name, layouts, &profile).map_err(validation)?;
            if retained.struct_impl_hash != layout.declaration_hash() {
                return Err(validation("changed retained record declaration"));
            }
            return Ok(Some(retained.layout_hash));
        }
    }
    Ok(None)
}

// A concrete public case can expose a record through either arm of a
// nested sum. The same traversal also supplies the exact layout checks
// on selection, before any caller and provider tables are combined.
pub(super) fn case_records(signature: &FunctionSignature) -> Result<std::collections::BTreeSet<String>> {
    use llmlang_spg::named_function_text::record_sum;
    let mut result = std::collections::BTreeSet::new();
    let parameters = signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing function_case parameters"))?;
    for kind in parameters.iter().map(|p| &p["type"]).chain([&signature.typed["result"]]) {
        let ty = record_sum::parse_type(kind).map_err(validation)?;
        let mut pins = std::collections::BTreeSet::new();
        record_sum::pins(&ty, &mut pins);
        result.extend(pins.into_iter().map(str::to_owned));
    }
    Ok(result)
}

/// Only a nonempty, pure case contract admits refinement by inclusion.
pub(super) fn public_cases<'a>(package: &'a Package, contract: &str) -> Option<Vec<&'a Value>> {
    let mut cases = Vec::new();
    for rule in package.tables["contract_rules"].values().filter(|r| r["contract_hash"] == contract) {
        if rule["kind"] != "function_case" {
            return None;
        }
        cases.push(&rule["predicate"]);
    }
    (!cases.is_empty()).then_some(cases)
}

// An unused type declaration has no caller proof. Only a checked call can
// defer comparison of the selected public cases to dependency verification.
fn mixed_caller(local: &Package, name: &str, required: &PackageCall) -> Result<bool> {
    use super::structural_result::record_sum;
    for row in local.tables["functions"].values().filter(|row| record_sum::present(row)) {
        let mut sites = Vec::new();
        super::dependency_upgrade::sites(&row["canonical_body"], "", &mut sites)?;
        if sites.iter().any(|(_, call)| call == required) {
            record_sum::check_declaration(local, name, row)?;
            return Ok(true);
        }
    }
    Ok(false)
}

fn requirements(local: &Package, slot: &str, pin: &str) -> Result<Vec<(PackageCall, FunctionSignature)>> {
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
        let Some(reference) = changes::retained_type_prototype(local, slot, interface)? else {
            continue;
        };
        let signature = retained_signature(local, &reference, native::LINUX_X86_64)?.signature;
        let mut pending = signature.typed["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| receiver_type(&p["type"]).map(|(h, _)| h.to_owned()))
            .collect::<Vec<_>>();
        if public_cases(local, &reference.required_contract_hash).is_some() {
            pending.extend(case_records(&signature)?);
        }
        // Explicit construction can return a different logical revision
        // from every input. Retain its full physical dependency closure.
        let all_sources = !pending.is_empty() && signature.typed["parameters"].as_array()
            .is_some_and(|args| args.iter().all(|a| a["type"]["struct_impl_hash"].is_string())
                || args.iter().all(|a| a["type"]["borrow"] == "shared")
                || record_call::mixed_owner(args.iter().map(|a| &a["type"])).is_some());
        // A constructor has no record receiver. Its by-value result is retained
        // through the public field relation, without granting a mutable loan.
        let scalar_inputs = signature.typed["parameters"].as_array()
            .is_some_and(|args| args.iter().all(|arg| arg["type"].is_string()));
        if (scalar_inputs || pending.len() == 1 || all_sources) && local.tables["contract_rules"].values()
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
                calls.push((reference, signature));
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
    let version = super::Server::unified_version_hash(owner)?;
    let manifest = &owner.tables["versions"][version]["selected_manifest"];
    let calls = requirements(&local, slot, pin)?;
    if calls.is_empty() {
        // A selected local operation can require the provider's type alone.
        // Check the actual owner selection, not every declaration in storage.
        // A package call still requires its own checked prototype below.
        return Ok(manifest["structures"]
            .as_array().is_some_and(|rows| rows.iter().any(|id| id == pin)));
    }
    let mut retained = false;
    for (reference, signature) in calls {
        // A valid sibling prototype must not mask a changed multi-value
        // binding that imports the same declaration.
        let copies = multiple_values(&signature);
        let relation = local.tables["contract_rules"].values().any(|r|
            r["contract_hash"] == reference.required_contract_hash && super::record_result::is_record_result(r));
        let cases = public_cases(&local, &reference.required_contract_hash).is_some();
        if !copies && !relation && !cases {
            // A stored callback prototype has no binding obligation of its
            // own. Its sort order must not affect a selected application.
            let callback = llmlang_spg::checked_callback::record_operand(&signature.typed).is_some()
                && signature.typed["parameters"].as_array().is_some_and(|args| args.len() == 1);
            if retained || callback && !manifest["interfaces"].as_array().is_some_and(|rows|
                rows.iter().any(|id| id == reference.required_interface_hash.as_str()))
            {
                continue;
            }
        }
        let qualified = &reference.qualified_interface;
        let binding = super::publication::select_package_binding(
            provider,
            &reference,
            qualified,
            native::LINUX_X86_64,
        )?;
        let callee = &provider.tables["functions"][binding.implementation_hash];
        let package = provider.package();
        let conforms = package.function_signature(callee).map_err(validation)? == signature;
        if cases {
            let exact = binding.interface_hash == reference.required_interface_hash
                && binding.pin.required_contract_hash == reference.required_contract_hash;
            if (!exact && !mixed_caller(&local, &owner.name, &reference)?)
                || !conforms
                || llmlang_spg::target_scope(callee).map_err(validation)? != native::LINUX_X86_64
            {
                return Err(validation("changed public record case prototype"));
            }
            retained = true;
        } else if relation && signature.typed["result"]["struct_impl_hash"] == pin
            && callee["named_text"]["record_constructor_type_hash"].is_string()
        {
            if binding.interface_hash != reference.required_interface_hash
                || callee["provided_contract_hash"] != reference.required_contract_hash
                || !conforms
                || callee["named_text"]["record_constructor_type_hash"] != ty
                || llmlang_spg::target_scope(callee).map_err(validation)? != native::LINUX_X86_64
                || super::structural_result::checked_row(&package, callee)?.is_none()
            {
                return Err(validation("changed exact record constructor or contract"));
            }
            retained = true;
        } else if binding.interface_hash == reference.required_interface_hash
            && callee["provided_contract_hash"] == reference.required_contract_hash
            && conforms
            && callee["canonical_body"]["body"]["kind"]
                == llmlang_spg::named_function_text::record_mutation::KIND
        {
            record_mutation::checked(&package, callee)?;
            retained = true;
        } else if binding.interface_hash == reference.required_interface_hash
            && callee["provided_contract_hash"] == reference.required_contract_hash
            && conforms
            && callee["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND
            && provider.tables["contract_rules"].values().any(|r|
                r["contract_hash"] == reference.required_contract_hash && super::record_result::is_record_result(r))
        {
            super::parent_record::checked(&package,callee)?;
            retained = true;
        } else if conforms && llmlang_spg::checked_record_transform::covers(&callee["canonical_body"])
            && super::dependency_upgrade::callbacks::records::retains_record(
                owner, &package, &reference, &binding, pin,
            )?
        {
            retained = true;
        } else if copies || relation {
            return Err(validation("changed selected multi-value record contract or provider"));
        }
    }
    Ok(retained)
}

/// Reopen a record call in its own namespace before linking providers.
/// Both arms of a conditional have already been required to agree.
pub(super) fn check_declaration(package: &Package, owner: &str, row: &Value) -> Result<()> {
    let sig = package.function_signature(row).map_err(validation)?;
    let source = row["named_text"]["text"].as_str()
        .ok_or_else(|| validation("missing named record call"))?;
    let requirement = if let Some(arms) = record_call::arms(&sig.typed, source).map_err(validation)? {
        let (name, ..) = record_call::arguments(&arms.signature.typed, &arms.yes).map_err(validation)?;
        changes::qualified_call_reference(package, owner, &name)?
    } else {
        arguments(package, &sig, source)?.requirement(package, owner)?
    };
    if requirement != external(row)? {
        return Err(validation("changed record call requirement"));
    }
    Ok(())
}

pub(super) fn external(row: &Value) -> Result<Option<PackageCall>> {
    let call = &row["canonical_body"]["body"]["call"];
    if tail(row) && call["kind"] == "package_call" {
        return Ok(Some(serde_json::from_value(call["reference"].clone())?));
    }
    Ok(None)
}

struct Arguments {
    name: String,
    slots: Vec<usize>,
    paths: Vec<Vec<String>>,
    types: Vec<Value>,
    receiver: Option<ReceiverMode>,
}

impl Arguments {
    fn requirement(&self, package: &Package, owner: &str) -> Result<Option<PackageCall>> {
        let reference = changes::qualified_call_reference(package, owner, &self.name)?;
        if self.receiver.is_some()
            && (reference.is_some()
                || native::associated_structure(&package.manifest.language_version, owner, &self.name).is_none())
        {
            return Err(validation("expected a local associated operation in the receiver edition"));
        }
        Ok(reference)
    }
}

fn arguments(package: &Package, sig: &FunctionSignature, source: &str) -> Result<Arguments> {
    let (target, slots, paths, shared) =
        record_call::operands(&sig.typed, source).map_err(validation)?;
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
    let (name, receiver) = match target {
        record_call::Target::Qualified(name) => (name, None),
        record_call::Target::Method(method) => {
            let (pin, mode) = types.first().and_then(receiver_type)
                .ok_or_else(|| validation("expected an exact method receiver"))?;
            let decl = super::native_record::declaration(package, pin)?;
            let selected = changes::structure_selections(package)?;
            let (arch, os) = native::LINUX_X86_64;
            if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                || decl.cleanup.is_some() || decl.resource.is_some()
                || selected.get(&(decl.name.clone(), arch.into(), os.into())).map(String::as_str) != Some(pin)
            {
                return Err(validation("method requires a selected data record revision"));
            }
            (format!("{}.{method}", decl.name), Some(mode))
        }
    };
    Ok(Arguments { name, slots, paths, types, receiver })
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
    let rules = super::record_result::ordinary_rules(package, provided);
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
    let args = arguments(package, sig, source)?;
    let Some(reference) = args.requirement(package, owner)? else {
        let (text, ast, _) = project(package, sig, provided, source, target, None)?;
        return Ok((text, ast));
    };
    let Arguments { slots, types, .. } = args;
    value_call(package, sig, provided)?;
    let required = retained_signature(package, &reference, target)?.signature;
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
    let Arguments { name, slots, paths, types, receiver } = arguments(package, sig, source)?;
    let provider = if let Some((r, id)) = &linked {
        let p = package.tables["functions"]
            .get(*id)
            .ok_or_else(|| validation("missing record provider"))?;
        if !llmlang_spg::unified_imports::same_qualified_path(&name, &r.qualified_interface).map_err(validation)?
            || r.required_contract_hash != provided
            || p["provided_contract_hash"] != provided
            || package.function_signature(p).map_err(validation)?
                != retained_signature(package, r, target)?.signature
            || p["impl_hash"] != *id
            || llmlang_spg::target_scope(p).map_err(validation)? != target
        {
            return Err(validation("changed selected record requirement"));
        }
        p
    } else {
        changes::named_local_provider(package, &name, provided)?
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
    let receiver_modes = if let Some(authored) = receiver {
        let first = &required.typed["parameters"][0];
        let (_, declared) = receiver_type(&first["type"])
            .ok_or_else(|| validation("missing exact receiver type"))?;
        if first["name"] != "self" || first["type"] != types[0] || linked.is_some()
            || required.typed.get("type_parameters").is_some()
            || required.typed.get("callable_kind").is_some()
            || required.typed["safety"] == "unsafe"
        {
            return Err(validation("changed associated receiver, role or provider signature"));
        }
        Some((authored, declared))
    } else { None };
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
        [syn::Stmt::Expr(syn::Expr::Return(ret), _)] => ret.expr.as_deref_mut(),
        [syn::Stmt::Expr(expr, None)] => Some(expr),
        _ => None,
    }.ok_or_else(|| validation("missing record tail call"))?;
    let function = native::source_symbol(pin);
    match (receiver_modes, &mut *call) {
        (None, syn::Expr::Call(c)) => c.func = Box::new(syn::parse_quote!(self::#function)),
        (Some((authored, declared)), syn::Expr::MethodCall(method)) => {
            let first = super::native_methods::explicit_receiver(
                &name, &method.receiver, authored, declared,
            )?;
            let args = &method.args;
            *call = syn::parse_quote!(self::#function(#first, #args));
        }
        _ => return Err(validation("changed record tail call shape")),
    }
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
        // Package sum bindings carry a distinct obligation per target.
        // Context-independent replay still needs a single exact provider.
        let count = if super::sum_call::covers(row) {
            super::sum_call::targets(llmlang_spg::target_scope(row).map_err(validation)?).count()
        } else {
            1
        };
        let pin = rows.next()
            .and_then(|o| o["callee_impl_hash"].as_str())
            .ok_or_else(|| validation("missing unique record call obligation"))?;
        let mut seen = 1;
        for obligation in rows {
            if obligation["callee_impl_hash"] != pin {
                return Err(validation("ambiguous provider across call obligations"));
            }
            seen += 1;
        }
        if count != seen {
            return Err(validation("wrong number of scoped call obligations"));
        }
        Some((r, pin))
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
    native::require_function_target(row, target)?;
    if (b.target_arch.as_str(), b.target_os.as_str()) != target
        || if super::sum_call::covers(row) {
            !llmlang_spg::BUILD_TARGETS.contains(&target)
                || !llmlang_spg::target_matches((&b.binding_arch, &b.binding_os), target)
        } else {
            target != native::LINUX_X86_64 || (b.binding_arch.as_str(), b.binding_os.as_str()) != target
        }
        || b.interface.name != r.qualified_interface
        || b.provider_inputs_hash.is_none()
    {
        return Err(validation("changed record provider interface or scope"));
    }
    if b.interface.interface_hash != r.required_interface_hash
        || b.interface.required_contract_hash != r.required_contract_hash
    {
        super::sum_call::observer_update(package, row, &r, package, pin, &b.interface)?;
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
    super::native_record::lower_receiver(package, row, &mut checked.outcome.body)?;
    for job in &mut checked.jobs {
        job["implementation_hash"] = row["impl_hash"].clone();
    }
    Ok(checked)
}

/// A by-value result can retain its provider's type without a receiver. The
/// caller must still agree on field encoding even when C geometry is identical.
#[test]
fn imported_scalar_constructor_requires_matching_field_encoding() -> Result<()> {
    use crate::{Program, Server, StateStore};
    let root = crate::tests::private_state_directory();
    let mut server = Server::open_with_store(root.path(), StateStore::Memory)?;
    let workspace = server.call("create_package", json!({
        "name":"frames", "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        "unified":true,
    }))?;
    let name = "frames.Counter";
    let abi = json!({"abi":llmlang_spg::LINUX_X86_64_C_ABI,"version":1});
    let declaration = json!({"op":"put_structure","id":"counter","name":name,
        "parents":[],"copy_policy":"copyable","fields":[{"name":"sequence","type":"U32"}]});
    let layout = |order: &str| json!({"op":"put_structure_layout","id":"layout",
        "structure":{"local":"counter"},"target_abi_profile":abi,
        "fields":[{"name":"sequence","options":[{"byte_order":order}]}]});
    let ty = json!({"op":"put_structure_type","id":"ty","layout":{"local":"layout"}});
    let types = server.call("apply_change_set", json!({
        "workspace_id":workspace["workspace_id"],"expected_revision":0,"idempotency_key":"types",
        "operations":[declaration, layout("net"), ty,
            {"op":"bind_structure_type","name":name,"target_abi_profile":abi,
             "chosen_type":{"local":"ty"},"expected_type":null}],
    }))?;
    let pin = types["identities"]["counter"].as_str().unwrap();
    let signature = format!(r#"(n: U32) -> {{"struct_impl_hash":"{pin}"}}"#);
    let contract = json!({"op":"put_contract","id":"result","rules":[
        {"kind":"ensures","predicate":"record_result(sequence = n)"}]});
    let interface = json!({"op":"put_interface","id":"api","name":"frames.make",
        "signature":signature,"public_contract":{"local":"result"}});
    let staged = server.call("apply_change_set", json!({
        "workspace_id":workspace["workspace_id"],"expected_revision":types["revision"],
        "idempotency_key":"constructor","operations":[contract, interface,
            {"op":"put_function","id":"make","signature":signature,
             "canonical_body":format!("{{ Record_{pin} {{ sequence: n }} }}"),
             "provided_contract":{"local":"result"},"arch":"x86_64","os":"linux"},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"make"},
             "expected_implementation":null,"arch":"x86_64","os":"linux"}],
    }))?;
    let scope = json!({"workspace_id":workspace["workspace_id"],"expected_revision":staged["revision"]});
    let verified = server.call("verify_workspace", scope.clone())?;
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    let published = server.call("commit_workspace", scope)?;
    let (_, provider) = server.active_unified("frames")?.unwrap();

    // Stage each importer independently before server admission so the negative
    // case exercises retain itself, without forging or editing a stored hash.
    for order in ["net", "le"] {
        let mut local = Package::empty(provider.manifest.clone()).as_unified_profile().map_err(validation)?;
        let mut selection = changes::Selection::default();
        let staged = changes::apply("reader", &mut local, &mut selection, json!([
            {"op":"put_import","library":"frames","type":"native_package","version":published["version_hash"]},
            declaration, layout(order), ty, contract, interface,
        ]), |_| Ok(vec![&provider.tables]))?;
        assert_eq!(staged.identities["counter"], pin);
        let caller = Program { name:"reader".into(), unified:true, selection,
            manifest:local.manifest, tables:local.tables };
        let result = retain(&server, &caller, pin, name, &caller.tables["structures"][pin]);
        if order == "net" {
            assert!(result?);
        } else {
            assert_eq!(result.unwrap_err().message, "expected exact selected provider structure type");
        }
    }
    Ok(())
}
