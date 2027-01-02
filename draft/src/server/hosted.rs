//! Validate every selected hosted operation before projecting a checked
//! typed row into the existing scoped/native resolver.
use super::{changes, native, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{hosted, PackageCall},
    named_function_text::NamedFunctionText,
    unified_imports::{same_qualified_path, slot_prefixes_interface},
};
use serde_json::{json, Value};

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == hosted::KIND
}
pub(super) fn source(row: &Value) -> Option<&str> {
    if covers(row) {
        row["named_text"]["text"].as_str()
    } else {
        None
    }
}
pub(super) fn refs(row: &Value) -> Result<Vec<PackageCall>> {
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    if hosted::replay(&text).map_err(validation)? != row["canonical_body"] {
        return Err(validation("changed hosted body"));
    }
    Ok(text.package_references)
}
pub(super) fn author(
    package: &Package,
    signature: &str,
    source: &str,
    contract: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    if target != native::LINUX_X86_64 {
        return Err(validation("hosted execution requires Linux x86-64"));
    }
    changes::check_exact_function_contract(package, contract)?;
    let (text, body) = hosted::project(signature, source, |name| {
        changes::qualified_package_requirement(package, name, || validation("missing hosted prototype"))
            .and_then(|selection| selection.map(|(call, _)| call)
                .ok_or_else(|| validation("missing hosted import")))
            .map_err(|e| llmlang_spg::Error::Invalid(e.message))
    })
    .map_err(validation)?;
    if let Some(pin) = owner_pin(&body["body"]) {
        if !package.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == contract && r["kind"] == "ensures")
        {
            return Err(validation("hosted owner requires result verification and has no selected frame release under a scheduling-only contract"));
        }
        super::parent_record::frame_release(package, pin)?;
    }
    if body["body"]["mode"] != "scope"
        && package.tables["contract_rules"].values().any(|r| {
            r["contract_hash"] == contract
                && (r["kind"] != "ensures" || !r["check_boundary"].is_null())
        })
    {
        return Err(validation(
            "hosted completion contracts support result-only ensures",
        ));
    }
    Ok((text, body))
}
pub(super) fn projected(row: &Value) -> Result<Value> {
    refs(row)?;
    let mut projected = row.clone();
    let signature = row["named_text"]["scalar_signature"]
        .as_str()
        .ok_or_else(|| validation("missing hosted signature"))?;
    let source = hosted::lowering(&row["canonical_body"], Some(signature)).map_err(validation)?;
    projected["canonical_body"] = json!(source);
    Ok(projected)
}

// Imported prototypes cannot supply or shadow a local worker.
// Resolve before merging provider tables, including on cold admission.
pub(super) fn check_declaration(package: &Package, owner: &str, row: &Value) -> Result<()> {
    for name in workers(&row["canonical_body"])?.keys() {
        if changes::qualified_call_reference(package, owner, name)?.is_some()
            || changes::local_interface(package, name)?.is_none()
        {
            return Err(validation("hosted driver requires a local worker interface"));
        }
    }
    Ok(())
}

pub(super) fn worker_binding<'a>(
    catalog: &'a native::Catalog,
    name: &str,
) -> Result<&'a native::InterfaceBinding> {
    let retained = changes::selected_local_name(catalog, name)?;
    let binding = catalog
        .get(retained)
        .ok_or_else(|| validation("missing local hosted callback"))?;
    if binding.associated {
        return Err(validation("hosted worker must be a free interface"));
    }
    Ok(binding)
}

pub(super) fn selected(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<std::collections::BTreeSet<crate::obligations::ResolvedCall>> {
    let mut expected = refs(row)?;
    let mut cold = workers(&row["canonical_body"])?;
    let frame = frame_release(package, row)?;
    let mut transferred = false;
    let calls = native::resolved_calls(owner, package, row, bindings)?;
    let bad = || validation("wrong selected hosted provider or callback");
    for call in &calls {
        let binding = call.binding.as_ref().ok_or_else(bad)?;
        let pin = &binding.interface;
        let provider = package.tables["functions"]
            .get(&call.callee_impl_hash)
            .ok_or_else(bad)?;
        if (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
            || provider["provided_contract_hash"] != call.required_contract_hash
            || pin.required_contract_hash != call.required_contract_hash
        {
            return Err(bad());
        }
        if let Some(raw) = hosted::registration(&pin.name) {
            let pos = expected
                .iter()
                .position(|r| {
                    r.qualified_interface == pin.name
                        && r.required_interface_hash == pin.interface_hash
                        && r.required_contract_hash == call.required_contract_hash
                        && provider["function_signature_hash"] == r.function_signature_hash
                })
                .ok_or_else(bad)?;
            expected.remove(pos);
            if super::unified_source::primitive_name(provider)? != Some(raw.as_str()) {
                return Err(bad());
            }
        } else if !slot_prefixes_interface(owner, &pin.name).map_err(validation)?
            || cold.remove(&pin.name.replace("::", ".")).as_ref()
                != Some(&provider["canonical_body"]["body"]["parameters"])
            || !covers(provider)
            || provider["canonical_body"]["body"]["mode"] != "task"
        {
            return Err(bad());
        } else if let Some(release) = frame_release(package, provider)? {
            if frame.as_ref() != Some(&release) || transferred {
                return Err(bad());
            }
            let worker = super::completion::owner_worker(&row["canonical_body"]["body"])?;
            if !same_qualified_path(worker, &pin.name).map_err(validation)? {
                return Err(bad());
            }
            transferred = true;
        }
    }
    if frame.is_some() && row["canonical_body"]["body"]["mode"] == "driver" && !transferred {
        return Err(bad());
    }
    if !expected.is_empty() || !cold.is_empty() {
        return Err(bad());
    }
    super::completion::local_ownership(&row["canonical_body"]["body"])?;
    Ok(calls)
}

// Local cold calls select a concrete async interface, unlike an imported
// hosted primitive. Include the selected worker in the native closure.
pub(super) fn workers(body: &Value) -> Result<std::collections::BTreeMap<String, Value>> {
    fn collect(v: &Value, result: &mut std::collections::BTreeMap<String, Value>) -> Result<()> {
        match v {
            Value::Array(items) => {
                for item in items {
                    collect(item, result)?
                }
            }
            Value::Object(fields) => {
                if v["kind"] == "cold" {
                    let name = v["operation"]
                        .as_str()
                        .ok_or_else(|| validation("missing cold target"))?;
                    let parameters = match v["arguments"]
                        .as_array()
                        .ok_or_else(|| validation("missing cold arguments"))?
                        .as_slice()
                    {
                        [] => json!([]),
                        [arg] if arg["kind"] == "borrow" => json!(["TaskCancelRef"]),
                        [control, arg]
                            if control["kind"] == "borrow"
                                && arg["kind"] == "move"
                                && arg["type"]["struct_impl_hash"].is_string() =>
                        {
                            json!(["TaskCancelRef", arg["type"]])
                        }
                        [arg]
                            if arg["kind"] == "move"
                                && arg["type"]["struct_impl_hash"].is_string() =>
                        {
                            json!([arg["type"]])
                        }
                        _ => return Err(validation("invalid cold capture")),
                    };
                    if result
                        .insert(name.to_owned(), parameters.clone())
                        .is_some_and(|a| a != parameters)
                    {
                        return Err(validation("inconsistent submitted callback signature"));
                    }
                }
                for child in fields.values() {
                    collect(child, result)?
                }
            }
            _ => {}
        }
        Ok(())
    }
    let mut out = std::collections::BTreeMap::new();
    collect(&body["body"]["statements"], &mut out)?;
    Ok(out)
}

pub(super) fn check_registration(
    package: &Package,
    row: &Value,
    target: native::Target<'_>,
    name: &str,
    evidence: Value,
) -> Result<()> {
    let entry = llmlang_spg::primitive::registration(
        name,
        row["provided_contract_hash"].as_str().unwrap_or_default(),
    )
    .map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    if target != native::LINUX_X86_64
        || llmlang_spg::target_scope(row).map_err(validation)? != target
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
            != entry["signature"]
        || evidence != entry["model"]
    {
        return Err(validation(
            "hosted registration differs from the exact Linux provider",
        ));
    }
    Ok(())
}

pub(super) fn uses_operations(source: &str) -> bool {
    use syn::visit_mut::VisitMut;
    struct Calls(bool);
    impl VisitMut for Calls {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let syn::Expr::Path(p) =
                llmlang_spg::canonical_ast::byte_expression_source::unparenthesized(&call.func)
            {
                let name = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect::<Vec<_>>()
                    .join(".");
                self.0 |= hosted::registration(&name).is_some();
            }
            syn::visit_mut::visit_expr_call_mut(self, call);
        }
    }
    if !source.contains("::") {
        return false;
    }
    let Ok(mut body) = syn::parse_str::<syn::Block>(source) else {
        return false;
    };
    let mut calls = Calls(false);
    calls.visit_block_mut(&mut body);
    calls.0
}

pub(super) fn owner_pin(body: &Value) -> Option<&str> {
    body["parameters"].as_array()?.last()?["struct_impl_hash"].as_str()
}

pub(super) fn frame_release(package: &Package, row: &Value) -> Result<Option<Value>> {
    if !covers(row) {
        return Ok(None);
    }
    let body = &row["canonical_body"]["body"];
    let Some(pin) = owner_pin(body) else {
        return Ok(None);
    };
    refs(row)?;
    let sig = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || sig.typed["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| &p["type"])
            .ne(body["parameters"].as_array().into_iter().flatten())
        || (sig.callable_kind() == llmlang_spg::CallableKind::Async) != (body["mode"] == "task")
        || sig.typed["result"] != "I64"
        || !package.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == row["provided_contract_hash"] && r["kind"] == "ensures")
    {
        return Err(validation("unverified hosted frame signature or result"));
    }
    super::parent_record::frame_release(package, pin).map(Some)
}

// A bounded release is compiled and checked in isolation by the ordinary
// cleanup verifier. In the mixed artifact permit only that exact body,
// the verified local pair closure and its pinned builtin operations.
pub(super) fn check_frame_artifact(
    server: &crate::Server,
    program: &crate::Program,
    package: &Package,
    output: &native::Output,
    target: native::Target<'_>,
) -> Result<()> {
    let bad = || validation("unclassified mixed frame cleanup artifact");
    if !output.local_tasks
        || !output.requires_state_verification
        || package.tables["contract_rules"]
            .values()
            .any(|rule| rule["kind"] == "only_features")
        || output.executable
        || output.stackful
        || !output.imports.is_empty()
        || !output.native_resolutions.is_empty()
        || target != native::LINUX_X86_64
        || output.record_cleanups.is_empty()
    {
        return Err(bad());
    }
    let root = output.calls.keys().filter_map(|id| program.tables["functions"].get(id))
        .filter(|row| covers(row)).find_map(|row| owner_pin(&row["canonical_body"]["body"])).ok_or_else(bad)?;
    let edge = super::parent_record::frame_release(package, root)?;
    // The emitted map is keyed by declaration. The ownership receipt
    // above remains keyed by occurrence, even for equal sibling types.
    let mut releases = std::collections::BTreeSet::new();
    let mut declarations = std::collections::BTreeSet::new();
    for entry in super::parent_record::frame_operations(&edge) {
        let pin = entry["struct_impl_hash"].as_str().ok_or_else(bad)?;
        let id = entry["callee_impl_hash"].as_str().ok_or_else(bad)?;
        if output.record_cleanups.get(pin).map(String::as_str) != Some(id)
            || !output.calls.get(id).is_some_and(|calls| calls.is_empty())
        { return Err(bad()); }
        releases.insert(id);
        declarations.insert(pin);
    }
    if declarations.len() != output.record_cleanups.len() { return Err(bad()); }
    let bindings = server.native_catalogs(program)?;
    let mut captured = false;
    for (caller, calls) in &output.calls {
        if releases.contains(caller.as_str()) {
            continue;
        }
        let row = program.tables["functions"].get(caller).ok_or_else(bad)?;
        if !covers(row)
            || row["canonical_body"]["body"]["mode"] == "scope"
            || &selected(&program.name, package, row, &bindings)? != calls
            || calls.iter().any(|call| {
                call.binding.as_ref().is_none_or(|b| {
                    hosted::registration(&b.interface.name).is_none()
                        && !output.calls.contains_key(&call.callee_impl_hash)
                })
            })
        {
            return Err(bad());
        }
        if let Some(observed) = frame_release(package, row)? {
            if observed != edge {
                return Err(bad());
            }
            captured |= row["canonical_body"]["body"]["mode"] == "task";
        }
    }
    if !captured {
        return Err(bad());
    }
    Ok(())
}
