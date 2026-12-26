//! Ordinary floating bodies retain canonical named source. Cross-check the
//! verifier's independent reader against the typed projection before use.
use super::{
    builtin,
    float_verification::{self, Reader, Tail},
};
use crate::{validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{self, FloatCallCatalog},
    named_function_text::{floating, NamedFunctionText, ScalarReference},
    FunctionSignature,
};
use serde_json::{json, Value};

pub(super) fn source(row: &Value) -> Option<&str> {
    let text = &row["named_text"];
    if row["canonical_body"].is_object() && floating::recognizes(text["scalar_signature"].as_str()?)
    {
        text["text"].as_str()
    } else {
        None
    }
}

pub(super) fn author(
    package: &Package,
    parsed: &FunctionSignature,
    source: &str,
    provided: &str,
    target: (&str, &str),
) -> Result<(NamedFunctionText, Value)> {
    let sig =
        floating::signature(parsed).ok_or_else(|| validation("invalid floating signature"))?;
    let syntax = syn::parse_str::<syn::Block>(source).map_err(validation)?;
    let mut ir = float_verification::block(&syntax, Tail::Function, Reader::ProofFragment)
        .ok_or_else(|| validation("unsupported floating proof expression"))?;
    let hardware = builtin::uses_cpu_supports(source) || builtin::uses_register_asm(source);
    if hardware
        && (target != ("x86_64", "linux")
            || !llmlang_spg::supports_simd(&package.manifest.language_version)
            || !float_verification::has_f16c_operations(source))
    {
        return Err(validation(
            "F16C requires x86_64 Linux SIMD profile and feature query",
        ));
    }
    fn guarded(ir: &Value) -> bool {
        ir.as_array().is_some_and(|items| {
            items.first() == Some(&json!("guarded_float")) || items.iter().any(guarded)
        })
    }
    if guarded(&ir)
        && !package.tables["contract_rules"].values().any(|r| {
            r["contract_hash"] == provided
                && r["kind"] == "ensures"
                && r["check_boundary"].is_null()
        })
    {
        return Err(validation(
            "guarded float operations require a body proof contract",
        ));
    }
    // Resolve only calls in this body. A named reference cannot authorize
    // its own signature, target scope or required contract on replay.
    fn resolve(package: &Package, ir: &mut Value, catalog: &mut FloatCallCatalog) -> Result<()> {
        let Some(items) = ir.as_array_mut() else {
            return Ok(());
        };
        // Only project the named call. Keep its spelling in the stored
        // source for catalog selection, proof expansion and native emission.
        // An explicit direct call still needs the exact provided contract.
        let named = match items.as_slice() {
            [tag, name, _, _] if tag == "call" => name
                .as_str()
                .and_then(|s| s.strip_prefix("libm::"))
                .and_then(floating::portable_call),
            _ => None,
        };
        if let Some([implementation, required]) = named {
            items[0] = json!("direct_call");
            items[1] = json!(implementation);
            items.insert(2, json!(required));
            super::changes::check_exact_function_contract(package, required)?;
        }
        if let [tag, pin, required, _, _] = items.as_slice() {
            if tag == "direct_call" {
                let key = pin
                    .as_str()
                    .ok_or_else(|| validation("missing float implementation"))?;
                let row = package.tables["functions"]
                    .get(key)
                    .filter(|row| {
                        self::source(row).is_some()
                            && row["arch"] == ""
                            && row["os"] == ""
                            && (named.is_some() || row["provided_contract_hash"] == *required)
                    })
                    .ok_or_else(|| validation("unresolved exact float call"))?;
                let signature = package.function_signature(row).map_err(validation)?;
                let sig = floating::signature(&signature)
                    .ok_or_else(|| validation("invalid float callee signature"))?;
                let contract = required
                    .as_str()
                    .ok_or_else(|| validation("missing float contract"))?;
                catalog.insert((key.to_owned(), contract.to_owned()), sig);
            }
        }
        for item in items {
            resolve(package, item, catalog)?;
        }
        Ok(())
    }
    let mut catalog = FloatCallCatalog::new();
    resolve(package, &mut ir, &mut catalog)?;
    let (text, ast) =
        NamedFunctionText::from_floating(parsed, &syntax, &catalog).map_err(validation)?;
    let params = parsed.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing float parameters"))?
        .iter()
        .zip(sig.parameters)
        .map(|(p, t)| {
            p["name"]
                .as_str()
                .map(|name| (name.to_owned(), t))
                .ok_or_else(|| validation("missing float parameter name"))
        })
        .collect::<Result<Vec<_>>>()?;
    if canonical_ast::project_float_ir_with_calls(&params, sig.result, &ir, &catalog)
        .map_err(validation)?
        != ast.body
    {
        return Err(validation(
            "floating proof projection differs from named source",
        ));
    }
    Ok((text, serde_json::to_value(ast)?))
}

pub(super) fn references(package: &Package, row: &Value) -> Result<Value> {
    let parsed = package.function_signature(row).map_err(validation)?;
    let (text, ast) = author(
        package,
        &parsed,
        source(row).ok_or_else(|| validation("missing named float body"))?,
        row["provided_contract_hash"].as_str().unwrap_or_default(),
        (
            row["arch"].as_str().unwrap_or_default(),
            row["os"].as_str().unwrap_or_default(),
        ),
    )?;
    if row["canonical_body"] != ast || row["named_text"] != serde_json::to_value(&text)? {
        return Err(validation(
            "floating projection differs from stored function",
        ));
    }
    let mut pins = if uses_conversion(row) {
        conversion_pins(package, &text.text)?
    } else {
        Vec::new()
    };
    for entry in text.scalar_references {
        let ScalarReference::FloatDirect { reference, .. } = entry else {
            return Err(validation("invalid floating call"));
        };
        pins.push(json!({"callee_impl_hash":reference.impl_hash,"required_contract_hash":reference.required_contract_hash}));
    }
    Ok(Value::Array(pins))
}

// These are ordinary calls, not intrinsic operations. The projection erases
// the truncation call, so recover BOTH edges from the replayed proof reader.
// The current portable libm selection is checked against numerical_plan in
// the MCP test. A pin never substitutes for the provider's proof.
pub(super) fn uses_conversion(row: &Value) -> bool {
    row["named_text"]["text"]
        .as_str()
        .is_some_and(|s| s.contains("libm::"))
        && source(row).is_some()
}

fn conversion_names(source: &str) -> Result<std::collections::BTreeSet<String>> {
    fn collect(ir: &Value, names: &mut std::collections::BTreeSet<String>) {
        if let Some(items) = ir.as_array() {
            if let [tag, name, _, _] = items.as_slice() {
                if tag == "call" {
                    if let Some(op) = name.as_str().and_then(|s| s.strip_prefix("libm::")) {
                        names.insert(op.into());
                    }
                }
            }
            for item in items {
                collect(item, names);
            }
        }
    }
    let syntax = syn::parse_str(source).map_err(validation)?;
    let ir = float_verification::block(&syntax, Tail::Function, Reader::ProofFragment)
        .ok_or_else(|| validation("invalid F80 conversion"))?;
    let mut names = std::collections::BTreeSet::new();
    collect(&ir, &mut names);
    Ok(names)
}

fn reviewed() -> Result<Value> {
    let mut pins: serde_json::Map<String, Value> =
        serde_json::from_str(include_str!("f80_conversion_pins.json"))?;
    let widening: serde_json::Map<String, Value> =
        serde_json::from_str(include_str!("f80_widening_pins.json"))?;
    for (name, pin) in widening {
        if pins.insert(name, pin).is_some() {
            return Err(validation("duplicate F80 provider"));
        }
    }
    Ok(Value::Object(pins))
}

// The native and proof readers share this catalog. A platform override
// could make authoring resolution differ from emission on another target.
pub(super) fn check_catalog(
    row: &Value,
    catalog: &super::native::Catalog,
    functions: &llmlang_spg::Rows,
) -> Result<()> {
    let reviewed = reviewed()?;
    let text = source(row).ok_or_else(|| validation("missing conversion source"))?;
    for name in conversion_names(text)? {
        let portable = floating::portable_call(&name);
        let bad = || {
            if portable.is_some() {
                validation(format!("wrong portable float binding for libm::{name}"))
            } else {
                validation(format!("wrong portable F80 binding for libm::{name}"))
            }
        };
        let pin = match portable {
            Some([implementation, _]) => implementation.as_str(),
            None => reviewed[&name].as_str().ok_or_else(bad)?,
        };
        let provider = functions.get(pin).ok_or_else(bad)?;
        let binding = catalog.get(&format!("libm.{name}")).ok_or_else(bad)?;
        let targets = &binding.implementations;
        if targets.len() != 1
            || targets
                .get("")
                .is_none_or(|os| os.len() != 1 || os.get("").map(String::as_str) != Some(pin))
            || match portable {
                Some([_, required]) => *required != binding.pin.required_contract_hash,
                None => provider["provided_contract_hash"] != binding.pin.required_contract_hash,
            }
            || llmlang_spg::target_scope(provider).map_err(validation)? != ("", "")
        {
            return Err(bad());
        }
    }
    Ok(())
}

fn conversion_pins(package: &Package, source: &str) -> Result<Vec<Value>> {
    let reviewed = reviewed()?;
    // Portable calls are already present as typed exact references.
    conversion_names(source)?
        .into_iter()
        .filter(|n| floating::portable_call(n).is_none())
        .map(|name| {
            let bad = || validation(format!("missing exact portable libm::{name} provider"));
            let pin = reviewed[&name].as_str().ok_or_else(bad)?;
            let provider = package.tables["functions"].get(pin).ok_or_else(bad)?;
            let required = provider["provided_contract_hash"]
                .as_str()
                .ok_or_else(bad)?;
            if self::source(provider).is_none()
                || llmlang_spg::target_scope(provider).map_err(validation)? != ("", "")
            {
                return Err(bad());
            }
            super::changes::check_exact_function_contract(package, required)?;
            Ok(json!({"callee_impl_hash":pin, "required_contract_hash":required}))
        })
        .collect()
}

pub(super) fn selected(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &super::native::CallBindings,
) -> Result<std::collections::BTreeSet<super::obligations::ResolvedCall>> {
    let text = source(row).ok_or_else(|| validation("missing conversion source"))?;
    let mut projected = row.clone();
    projected["canonical_body"] = json!(text);
    super::native::resolved_calls(owner, package, &projected, bindings)
}
