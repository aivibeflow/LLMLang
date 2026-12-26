//! ADR-066 leaf constructors and exhaustive scalar projections.
//! A payload slot is relative to one pattern, never a raw discriminant.
use super::{
    compound,
    parent_record::{Initializer, Pod},
    NamedFunctionText, TEXT_VERSION,
};
use crate::{constant::source_constant_pin, invalid, structure::Variant, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use syn::{Expr, Pat, Stmt};

pub const KIND: &str = "nominal_enum";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    kind: String,
    pub constant_hash: String,
    pub parameters: Vec<Value>,
    pub result: Value,
    pub operation: Operation,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Construct { variant: String, values: Vec<Leaf> },
    Match { slot: usize, arms: Vec<Arm> },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arm {
    pub variant: String,
    arity: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<usize>,
    pub value: Leaf,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Leaf {
    Parameter(usize),
    Payload(usize),
    Bool(bool),
    I32(i32),
    I64(i64),
}

fn bad() -> crate::Error {
    invalid("expected a closed nominal enum constructor or exhaustive scalar projection")
}

pub fn scalar(ty: &Value) -> Option<&'static str> {
    if ty == "Bool" {
        Some("bool")
    } else {
        crate::scalar_integer_kind(ty.as_str()?)
    }
}

pub fn covers(sig: &Value) -> bool {
    let Some(params) = sig["parameters"].as_array() else {
        return false;
    };
    let mut count = 0;
    for ty in params.iter().map(|p| &p["type"]).chain([&sig["result"]]) {
        if ty["constant_hash"].is_string() {
            count += 1;
        } else if scalar(ty).is_none() {
            return false;
        }
    }
    count == 1
        && ["callable_kind", "type_parameters", "safety"]
            .iter()
            .all(|k| sig.get(k).is_none())
}

fn variant(path: &syn::Path, pin: &str) -> Result<String> {
    if path.leading_colon.is_some()
        || path.segments.len() != 2
        || path.segments.iter().any(|p| !p.arguments.is_empty())
        || source_constant_pin(&path.segments[0].ident.to_string()) != Some(pin)
    {
        return Err(invalid("variant must belong to the exact nominal enum"));
    }
    Ok(path.segments[1].ident.to_string())
}

fn leaf(expr: &Expr, params: &[String], payload: &[String]) -> Result<Leaf> {
    if let Expr::Path(p) = expr {
        if !p.attrs.is_empty() || p.qself.is_some() {
            return Err(bad());
        }
        let name = p.path.get_ident().ok_or_else(bad)?.to_string();
        if let Some(slot) = payload.iter().position(|s| s == &name) {
            return Ok(Leaf::Payload(slot));
        }
        return params
            .iter()
            .position(|s| s == &name)
            .map(Leaf::Parameter)
            .ok_or_else(|| invalid("scalar binding is outside its enum arm"));
    }
    Ok(match Initializer::parse(expr)? {
        Initializer::Bool(v) => Leaf::Bool(v),
        Initializer::I64(v) => Leaf::I64(v),
        Initializer::Pod(Pod::I32(v)) => Leaf::I32(v),
        _ => return Err(bad()),
    })
}

fn arm(node: &syn::Arm, params: &[String], pin: &str) -> Result<Arm> {
    if !node.attrs.is_empty() {
        return Err(bad());
    }
    let mut names = Vec::new();
    let path = match &node.pat {
        Pat::Path(p) if p.attrs.is_empty() && p.qself.is_none() => &p.path,
        Pat::TupleStruct(p) if p.attrs.is_empty() && p.qself.is_none() && !p.elems.is_empty() => {
            for pat in &p.elems {
                let Pat::Ident(id) = pat else {
                    return Err(bad());
                };
                let name = id.ident.to_string();
                if id.by_ref.is_some()
                    || id.mutability.is_some()
                    || id.subpat.is_some()
                    || !id.attrs.is_empty()
                    || name.starts_with("r#")
                    || names.contains(&name)
                    || params.contains(&name)
                {
                    return Err(bad());
                }
                names.push(name);
            }
            &p.path
        }
        _ => return Err(bad()),
    };
    let guard = if let Some((_, expr)) = &node.guard {
        let Leaf::Payload(i) = leaf(expr, &[], &names)? else {
            return Err(bad());
        };
        Some(i)
    } else {
        None
    };
    Ok(Arm {
        variant: variant(path, pin)?,
        arity: names.len(),
        guard,
        value: leaf(&node.body, params, &names)?,
    })
}

impl Body {
    pub fn ast(&self) -> Result<Value> {
        crate::check_hash(&self.constant_hash)?;
        let ty = json!({"constant_hash":self.constant_hash});
        if self.kind != KIND {
            return Err(bad());
        }
        let in_scope = |v: &Leaf, n| match v {
            Leaf::Payload(i) => *i < n,
            Leaf::Parameter(i) => self.parameters.get(*i).and_then(scalar).is_some(),
            _ => true,
        };
        match &self.operation {
            Operation::Construct { variant, values }
                if self.result == ty
                    && crate::structure::identifier(variant)
                    && self.parameters.iter().all(|t| scalar(t).is_some())
                    && values.iter().all(|v| in_scope(v, 0)) =>
            {
                ()
            }
            Operation::Match { slot, arms }
                if self.parameters.get(*slot) == Some(&ty)
                    && scalar(&self.result).is_some()
                    && self
                        .parameters
                        .iter()
                        .enumerate()
                        .all(|(i, t)| i == *slot || scalar(t).is_some())
                    && !arms.is_empty()
                    && arms.iter().all(|a| {
                        crate::structure::identifier(&a.variant)
                            && a.guard.is_none_or(|i| i < a.arity)
                            && in_scope(&a.value, a.arity)
                    }) =>
            {
                ()
            }
            _ => return Err(bad()),
        }
        Ok(json!({"encoding_version":1,"body":self}))
    }

    pub fn check(&self, variants: &[Variant]) -> Result<()> {
        self.ast()?;
        let payload = |name: &str| {
            variants
                .iter()
                .find(|v| v.name == name)
                .map(|v| v.payload.as_slice())
                .ok_or_else(|| invalid("unknown enum variant"))
        };
        let check = |v: &Leaf, locals: &[String], expected: &str| {
            let ty = match v {
                Leaf::Payload(i) => locals.get(*i).map(String::as_str),
                Leaf::Parameter(i) => self.parameters.get(*i).and_then(Value::as_str),
                Leaf::Bool(_) => Some("Bool"),
                Leaf::I32(_) => Some("I32"),
                Leaf::I64(_) => Some("I64"),
            };
            if ty != Some(expected) {
                return Err(invalid("wrong nominal enum scalar type"));
            }
            Ok(())
        };
        match &self.operation {
            Operation::Construct { variant, values } => {
                let types = payload(variant)?;
                if values.len() != types.len() {
                    return Err(invalid("wrong enum constructor arity"));
                }
                for (v, t) in values.iter().zip(types) {
                    check(v, &[], t)?;
                }
            }
            Operation::Match { arms, .. } => {
                let mut covered = BTreeSet::new();
                for a in arms {
                    let types = payload(&a.variant)?;
                    if a.arity != types.len() || covered.contains(&a.variant) {
                        return Err(invalid("unreachable enum arm or wrong arity"));
                    }
                    if let Some(i) = a.guard {
                        check(&Leaf::Payload(i), types, "Bool")?;
                    } else {
                        covered.insert(&a.variant);
                    }
                    check(&a.value, types, self.result.as_str().ok_or_else(bad)?)?;
                }
                if covered.len() != variants.len() {
                    return Err(invalid("non-exhaustive nominal enum match"));
                }
            }
        }
        Ok(())
    }
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Body)> {
    if !covers(sig) {
        return Err(bad());
    }
    let args = sig["parameters"].as_array().ok_or_else(bad)?;
    let mut params = Vec::new();
    for p in args {
        let name = p["name"].as_str().ok_or_else(bad)?.to_owned();
        if syn::parse_str::<syn::Ident>(&name).is_err()
            || name.starts_with("r#")
            || params.contains(&name)
        {
            return Err(bad());
        }
        params.push(name);
    }
    let syntax = compound::parse(source)?;
    let tail = match syntax.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(ret), _)] if ret.attrs.is_empty() => {
            ret.expr.as_deref().ok_or_else(bad)?
        }
        [Stmt::Expr(expr, None)] => expr,
        _ => return Err(bad()),
    };
    let (pin, operation) = if let Some(pin) = sig["result"]["constant_hash"].as_str() {
        let (callee, values) = match tail {
            Expr::Call(c) if c.attrs.is_empty() && !c.args.is_empty() => (
                c.func.as_ref(),
                c.args
                    .iter()
                    .map(|e| leaf(e, &params, &[]))
                    .collect::<Result<Vec<_>>>()?,
            ),
            Expr::Path(_) => (tail, vec![]),
            _ => return Err(bad()),
        };
        let Expr::Path(p) = callee else {
            return Err(bad());
        };
        if !p.attrs.is_empty() || p.qself.is_some() {
            return Err(bad());
        }
        (
            pin,
            Operation::Construct {
                variant: variant(&p.path, pin)?,
                values,
            },
        )
    } else {
        let Expr::Match(m) = tail else {
            return Err(bad());
        };
        if !m.attrs.is_empty() {
            return Err(bad());
        }
        let Leaf::Parameter(slot) = leaf(&m.expr, &params, &[])? else {
            return Err(bad());
        };
        let pin = args[slot]["type"]["constant_hash"]
            .as_str()
            .ok_or_else(bad)?;
        (
            pin,
            Operation::Match {
                slot,
                arms: m
                    .arms
                    .iter()
                    .map(|a| arm(a, &params, pin))
                    .collect::<Result<_>>()?,
            },
        )
    };
    let body = Body {
        kind: KIND.into(),
        constant_hash: pin.into(),
        parameters: args.iter().map(|p| p["type"].clone()).collect(),
        result: sig["result"].clone(),
        operation,
    };
    body.ast()?;
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            scalar_signature: Some(crate::function_signature_text(sig)?),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        body,
    ))
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(text) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.contains("constant_hash"))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(text)?;
    if !covers(&sig) {
        return Ok(None);
    }
    let (fresh, body) = project(&sig, &named.text)?;
    if fresh != *named {
        return Err(bad());
    }
    body.ast().map(Some)
}
