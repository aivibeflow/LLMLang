//! Closed, Copy enum leaf operations with scalar-only contracts.
use super::{
    changes, native, native_constant, validation, FunctionSignature, NamedFunctionText, Package,
    Result,
};
use llmlang_spg::{
    constant::{Declaration, Variant},
    named_function_text::nominal::{self, Arm, Body, Leaf, Operation},
    structure::CopyPolicy,
};
use serde_json::{json, Value};

use crate::{decimal_write, obligations::ResolvedCall};
use llmlang_spg::canonical_ast::DirectCall;
use std::collections::BTreeMap;
type Declarations = BTreeMap<String, Vec<Variant>>;

pub(crate) fn project(
    package: &Package,
    owner: Option<&str>,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: (&str, &str),
) -> Result<(NamedFunctionText, Body, Declarations)> {
    if target != native::LINUX_X86_64
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(validation("unsupported nominal enum edition or target"));
    }
    changes::check_exact_function_contract(package, provided)?;
    let rules = package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == provided)
        .collect::<Vec<_>>();
    super::proof::check_clauses(&sig.typed, &rules)?;
    let (text, body) = nominal::project(&sig.typed, source, |name| {
        if owner.is_some_and(|o| name.split_once('.').map(|p| p.0) != Some(o)) {
            return None;
        }
        let provider = decimal_write::provider(package, name, provided).ok()?;
        Some(DirectCall {
            impl_hash: provider["impl_hash"].as_str()?.into(),
            required_contract_hash: provided.into(),
        })
    })
    .map_err(validation)?;
    let mut declarations = Declarations::new();
    for pin in body
        .parameters
        .iter()
        .chain([&body.result])
        .filter_map(|t| t["constant_hash"].as_str())
    {
        if declarations.contains_key(pin) {
            continue;
        }
        let Declaration::Enum {
            variants,
            copy_policy: CopyPolicy::Copyable,
        } = native_constant::declaration(package, pin)?
        else {
            return Err(validation("expected a Copyable closed enum"));
        };
        llmlang_spg::structure::variant_layout(&variants).map_err(validation)?;
        declarations.insert(pin.into(), variants);
    }
    body.check(&declarations).map_err(validation)?;
    if let Operation::Forward {
        slots, reference, ..
    } = &body.operation
    {
        let provider = &package.tables["functions"][&reference.impl_hash];
        // Only a selected closed match may receive a forwarded tuple.
        let node = &provider["canonical_body"]["body"];
        if node["kind"] != nominal::KIND
            || !node["operation"]["match"].is_object()
            || provider["named_text"]["scalar_references"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        {
            return Err(validation("expected a closed nominal match provider"));
        }
        let callee = package
            .function_signature(provider)
            .map_err(validation)?
            .typed;
        let params = callee["parameters"].as_array().ok_or_else(bad)?;
        if callee["result"] != body.result
            || params.len() != slots.len()
            || params
                .iter()
                .zip(slots)
                .any(|(p, i)| p["type"] != body.parameters[*i])
        {
            return Err(validation("wrong ordered nominal argument types"));
        }
    }
    Ok((text, body, declarations))
}
pub(crate) fn checked(package: &Package, row: &Value) -> Result<(Body, Declarations)> {
    let sig = package.function_signature(row).map_err(validation)?;
    let (text, body, variants) = project(
        package,
        None,
        &sig,
        row["provided_contract_hash"].as_str().ok_or_else(bad)?,
        row["named_text"]["text"].as_str().ok_or_else(bad)?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if serde_json::to_value(text)? != row["named_text"]
        || body.ast().map_err(validation)? != row["canonical_body"]
    {
        return Err(bad());
    }
    Ok((body, variants))
}
fn bad() -> crate::ServerError {
    validation("invalid nominal enum projection")
}

pub(crate) fn forwarding(row: &Value) -> bool {
    let node = &row["canonical_body"]["body"];
    node["kind"] == nominal::KIND && node["operation"]["forward"].is_object()
}

pub(crate) fn select(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<Vec<ResolvedCall>> {
    let (body, _) = checked(package, row)?;
    let Operation::Forward {
        name, reference, ..
    } = body.operation
    else {
        return Err(bad());
    };
    let catalog = bindings
        .interfaces
        .get(row["impl_hash"].as_str().ok_or_else(bad)?)
        .ok_or_else(bad)?;
    let call = ResolvedCall {
        callee_impl_hash: reference.impl_hash,
        required_contract_hash: reference.required_contract_hash,
        binding: None,
    };
    decimal_write::select_named_bindings(package, catalog, [call], [&name])
}

pub(super) fn lower(package: &Package, row: &Value) -> Result<syn::Block> {
    let (body, _) = checked(package, row)?;
    if let Operation::Forward {
        slots, reference, ..
    } = body.operation
    {
        let signature = package.function_signature(row).map_err(validation)?.typed;
        let args = slots
            .iter()
            .map(|i| {
                syn::parse_str::<syn::Ident>(
                    signature["parameters"][*i]["name"]
                        .as_str()
                        .ok_or_else(bad)?,
                )
                .map_err(validation)
            })
            .collect::<Result<Vec<_>>>()?;
        let symbol = native::source_symbol(&reference.impl_hash);
        return Ok(syn::parse_quote!({ #symbol(#(#args),*) }));
    }
    syn::parse_str(row["named_text"]["text"].as_str().ok_or_else(bad)?).map_err(validation)
}

// One expansion per source slot, including repeated types. Re-matching
// the same parameter reads the original choices and payload variables.
struct Input<'a> {
    variants: &'a [Variant],
    prefix: String,
    components: Vec<Value>,
}
impl Input<'_> {
    fn field(&self, i: usize, k: usize) -> Value {
        json!(["var", format!("{}{i}_{k}", self.prefix)])
    }
    fn choice(&self, i: usize) -> Value {
        json!(["var", format!("{}choose_{i}", self.prefix)])
    }
}
fn branches(inputs: &[Input], slot: usize, arms: &[Arm]) -> Result<Value> {
    let input = &inputs[slot];
    let mut path = Value::Null;
    for (i, v) in input.variants.iter().enumerate().rev() {
        let mut branch = Value::Null;
        for a in arms.iter().rev().filter(|a| a.variant == v.name) {
            let ret = match &a.value {
                Leaf::Match { slot, arms } => branches(inputs, *slot, arms)?,
                value => {
                    let term = match value {
                        Leaf::Parameter(j) => inputs[*j].components[0].clone(),
                        Leaf::Payload(j) => input.field(i, *j),
                        Leaf::Bool(b) => json!(["bool", b]),
                        Leaf::I32(n) => json!(["i32", n]),
                        Leaf::I64(n) => json!(["i64", n]),
                        Leaf::Match { .. } => return Err(bad()),
                    };
                    json!([["return", term]])
                }
            };
            branch = if let Some(k) = a.guard {
                json!([["if", input.field(i, k), ret, branch]])
            } else {
                ret
            };
        }
        path = if i + 1 == input.variants.len() {
            branch
        } else {
            json!([["if", input.choice(i), branch, path]])
        };
    }
    Ok(path)
}

pub(super) fn proof(package: &Package, row: &Value, sig: &Value) -> Result<(Value, Value)> {
    let (body, declarations) = checked(package, row)?;
    let params = sig["parameters"].as_array().ok_or_else(bad)?;
    let mut prefix = "enum_".to_owned();
    while params
        .iter()
        .any(|p| p["name"].as_str().is_some_and(|n| n.starts_with(&prefix)))
    {
        prefix.push('_')
    }
    let multiple = body
        .parameters
        .iter()
        .filter(|t| t["constant_hash"].is_string())
        .count()
        > 1;
    // Keep the previous scalar-first projection for existing single-enum VCs.
    let mut expanded: Vec<_> = params
        .iter()
        .filter_map(|p| nominal::scalar(&p["type"]).map(|t| json!([p["name"], t])))
        .collect();
    let mut inputs = Vec::new();
    for (slot, p) in params.iter().enumerate() {
        let mut input = Input {
            prefix: if multiple {
                format!("{prefix}slot{slot}_")
            } else {
                prefix.clone()
            },
            variants: &[],
            components: vec![],
        };
        let mut declare = |term: Value, kind: &str| {
            expanded.push(json!([term[1], kind]));
            term
        };
        if nominal::scalar(&p["type"]).is_some() {
            input.components.push(json!(["var", p["name"]]));
        } else {
            input.variants = declarations
                .get(p["type"]["constant_hash"].as_str().ok_or_else(bad)?)
                .ok_or_else(bad)?;
            for (i, v) in input.variants.iter().enumerate().rev() {
                for (k, t) in v.payload.iter().enumerate() {
                    input.components.push(declare(
                        input.field(i, k),
                        nominal::scalar(&json!(t)).ok_or_else(bad)?,
                    ));
                }
                if i + 1 < input.variants.len() {
                    input.components.push(declare(input.choice(i), "bool"));
                }
            }
        }
        inputs.push(input);
    }
    let path = match body.operation {
        Operation::Construct { .. } => json!([["return", ["bool", true]]]),
        Operation::Match { slot, arms } => branches(&inputs, slot, &arms)?,
        Operation::Forward {
            slots, reference, ..
        } => {
            let args = slots
                .iter()
                .filter(|i| inputs[**i].variants.is_empty())
                .chain(slots.iter().filter(|i| !inputs[**i].variants.is_empty()))
                .flat_map(|i| &inputs[*i].components)
                .collect::<Vec<_>>();
            json!([["return",{"callee_impl_hash":reference.impl_hash,"required_contract_hash":reference.required_contract_hash,"arguments":args}]])
        }
    };
    Ok((
        json!({"params":expanded,"result":nominal::scalar(&body.result).unwrap_or("bool")}),
        path,
    ))
}
