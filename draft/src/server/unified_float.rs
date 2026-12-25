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
    let ir = float_verification::block(&syntax, Tail::Function, Reader::ProofFragment)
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
    fn resolve(package: &Package, ir: &Value, catalog: &mut FloatCallCatalog) -> Result<()> {
        let Some(items) = ir.as_array() else {
            return Ok(());
        };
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
                            && row["provided_contract_hash"] == *required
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
    resolve(package, &ir, &mut catalog)?;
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
    let mut pins = Vec::new();
    for entry in text.scalar_references {
        let ScalarReference::FloatDirect { reference, .. } = entry else {
            return Err(validation("invalid floating call"));
        };
        pins.push(json!({"callee_impl_hash":reference.impl_hash,"required_contract_hash":reference.required_contract_hash}));
    }
    Ok(Value::Array(pins))
}
