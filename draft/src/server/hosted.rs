//! Validate every selected hosted operation before projecting a checked
//! typed row into the existing scoped/native resolver.
use super::{changes, native, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{hosted, PackageCall},
    named_function_text::NamedFunctionText,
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
        changes::pinned_package_requirement(package, "builtin", name)
            .map_err(|e| llmlang_spg::Error::Invalid(e.message))
    })
    .map_err(validation)?;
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
pub(super) fn selected(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<std::collections::BTreeSet<crate::obligations::ResolvedCall>> {
    let mut expected = refs(row)?;
    let mut cold = workers(&row["canonical_body"])?;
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
        } else if pin.name.split_once('.').map(|x| x.0) != Some(owner)
            || cold.remove(&pin.name)
                != provider["canonical_body"]["body"]["parameters"]
                    .as_array()
                    .map(Vec::len)
            || !covers(provider)
            || provider["canonical_body"]["body"]["mode"] != "task"
        {
            return Err(bad());
        }
    }
    if !expected.is_empty() || !cold.is_empty() {
        return Err(bad());
    }
    super::completion::local_ownership(&row["canonical_body"]["body"])?;
    Ok(calls)
}

// Local cold calls select a concrete async interface, unlike an imported
// hosted primitive. Include the selected worker in the native closure.
pub(super) fn workers(body: &Value) -> Result<std::collections::BTreeMap<String, usize>> {
    fn collect(v: &Value, result: &mut std::collections::BTreeMap<String, usize>) -> Result<()> {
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
                    let arity = v["arguments"]
                        .as_array()
                        .ok_or_else(|| validation("missing cold arguments"))?
                        .len();
                    if result
                        .insert(name.to_owned(), arity)
                        .is_some_and(|a| a != arity)
                    {
                        return Err(validation("inconsistent submitted callback arity"));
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
            if let syn::Expr::Path(p) = &*call.func {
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
    if !source.contains("builtin") {
        return false;
    }
    let Ok(mut body) = syn::parse_str::<syn::Block>(source) else {
        return false;
    };
    let mut calls = Calls(false);
    calls.visit_block_mut(&mut body);
    calls.0
}
