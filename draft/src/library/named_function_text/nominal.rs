//! ADR-066 leaf constructors and exhaustive scalar projections.
//! A payload slot is relative to one pattern, never a raw discriminant.
use super::{
    compound,
    parent_record::{Initializer, Pod},
    NamedFunctionText, TEXT_VERSION,
};
use super::{record_call::Reference, ScalarReference};
use crate::canonical_ast::DirectCall;
use crate::{constant::source_constant_pin, invalid, structure::Variant, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use syn::visit_mut::VisitMut;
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
    Package {
        kind: String,
        slots: Vec<usize>,
        reference: crate::canonical_ast::PackageCall,
    },
    Forward {
        kind: String,
        name: String,
        slots: Vec<usize>,
        reference: DirectCall,
    },
    Construct {
        variant: String,
        values: Vec<Leaf>,
    },
    Match {
        slot: usize,
        arms: Vec<Arm>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arm {
    pub variant: String,
    arity: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<Payload>,
    pub value: Leaf,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Leaf {
    Match { slot: usize, arms: Vec<Arm> },
    Parameter(usize),
    Payload(Payload),
    Bool(bool),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
}

// Keep the original local encoding. An outer reference counts enclosing
// arms from the immediate parent, never sibling or inactive alternatives.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Payload {
    Local(usize),
    Outer { depth: usize, field: usize },
}
impl Payload {
    pub fn resolve<T>(self, frames: &[T]) -> Option<(&T, usize)> {
        let (depth, field) = match self {
            Self::Local(i) => (0, i),
            Self::Outer { depth, field } if depth > 0 => (depth, field),
            _ => return None,
        };
        Some((frames.get(depth)?, field))
    }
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
    (count == 1 || (count > 1 && scalar(&sig["result"]).is_some()))
        && ["callable_kind", "type_parameters", "safety"]
            .iter()
            .all(|k| sig.get(k).is_none())
}

fn variant(path: &syn::Path, pin: &str) -> Result<String> {
    if path.leading_colon.is_some()
        || path.segments.len() != 2
        || path.segments.iter().any(|p| !p.arguments.is_none())
        || source_constant_pin(&path.segments[0].ident.to_string()) != Some(pin)
    {
        return Err(invalid("variant must belong to the exact nominal enum"));
    }
    Ok(path.segments[1].ident.to_string())
}

fn leaf(expr: &Expr, params: &[String], payload: &[&[String]]) -> Result<Leaf> {
    if let Expr::Path(p) = expr {
        if !p.attrs.is_empty() || p.qself.is_some() {
            return Err(bad());
        }
        let name = p.path.get_ident().ok_or_else(bad)?.to_string();
        for (depth, frame) in payload.iter().enumerate() {
            if let Some(field) = frame.iter().position(|s| s == &name) {
                return Ok(Leaf::Payload(if depth == 0 {
                    Payload::Local(field)
                } else {
                    Payload::Outer { depth, field }
                }));
            }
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
        Initializer::Pod(Pod::I8(v)) => Leaf::I8(v),
        Initializer::Pod(Pod::I16(v)) => Leaf::I16(v),
        Initializer::Pod(Pod::I32(v)) => Leaf::I32(v),
        Initializer::Pod(Pod::U8(v)) => Leaf::U8(v),
        Initializer::Pod(Pod::U16(v)) => Leaf::U16(v),
        Initializer::Pod(Pod::U32(v)) => Leaf::U32(v),
        Initializer::Pod(Pod::U64(v)) => Leaf::U64(v),
        _ => return Err(bad()),
    })
}

fn matching(
    m: &syn::ExprMatch,
    params: &[String],
    args: &[Value],
    outer: &[&[String]],
) -> Result<(usize, Vec<Arm>)> {
    if !m.attrs.is_empty() {
        return Err(bad());
    }
    // Resolve in the enclosing arms before requiring an enum parameter.
    // An identically named scalar payload must hide that parameter here too.
    let Leaf::Parameter(slot) = leaf(&m.expr, params, outer)? else {
        return Err(bad());
    };
    let pin = args[slot]["type"]["constant_hash"]
        .as_str()
        .ok_or_else(bad)?;
    Ok((
        slot,
        m.arms
            .iter()
            .map(|a| arm(a, params, pin, args, outer))
            .collect::<Result<_>>()?,
    ))
}

fn arm(
    node: &syn::Arm,
    params: &[String],
    pin: &str,
    args: &[Value],
    outer: &[&[String]],
) -> Result<Arm> {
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
                {
                    return Err(bad());
                }
                names.push(name);
            }
            &p.path
        }
        _ => return Err(bad()),
    };
    let scope = [&[names.as_slice()][..], outer].concat();
    let guard = if let Some((_, expr)) = &node.guard {
        let Leaf::Payload(i) = leaf(expr, &[], &scope)? else {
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
        value: if let Expr::Match(m) = node.body.as_ref() {
            let (slot, arms) = matching(m, params, args, &scope)?;
            Leaf::Match { slot, arms }
        } else {
            leaf(&node.body, params, &scope)?
        },
    })
}

impl Body {
    pub fn ast(&self) -> Result<Value> {
        crate::check_hash(&self.constant_hash)?;
        let ty = json!({"constant_hash":self.constant_hash});
        if self.kind != KIND {
            return Err(bad());
        }
        let valid_types = self.parameters.iter().all(|t| {
            scalar(t).is_some()
                || t["constant_hash"].as_str().is_some_and(|h| {
                    crate::check_hash(h).is_ok() && t == &json!({"constant_hash":h})
                })
        });
        if !valid_types {
            return Err(bad());
        }
        let in_scope = |v: &Leaf| match v {
            Leaf::Match { .. } | Leaf::Payload(_) => false,
            Leaf::Parameter(i) => self.parameters.get(*i).and_then(scalar).is_some(),
            _ => true,
        };
        match &self.operation {
            Operation::Construct { variant, values }
                if self.result == ty
                    && crate::structure::identifier(variant)
                    && self.parameters.iter().all(|t| scalar(t).is_some())
                    && values.iter().all(in_scope) =>
            {
                ()
            }
            Operation::Match { slot, arms }
                if self.parameters.get(*slot) == Some(&ty)
                    && self.valid_match(*slot, arms, &[]) =>
            {
                ()
            }
            Operation::Package {
                kind,
                slots,
                reference,
            } if kind == "package_call"
                && reference.validate().is_ok()
                && scalar(&self.result).is_some()
                && self
                    .parameters
                    .iter()
                    .find(|t| t["constant_hash"].is_string())
                    == Some(&ty)
                && slots.len() == self.parameters.len()
                && slots.iter().copied().collect::<BTreeSet<_>>() == (0..slots.len()).collect() =>
            {
                ()
            }
            Operation::Forward {
                kind,
                name,
                slots,
                reference,
            } if kind == "interface_call"
                && scalar(&self.result).is_some()
                && crate::check_hash(&reference.impl_hash).is_ok()
                && crate::check_hash(&reference.required_contract_hash).is_ok()
                && name.contains('.')
                && name.split('.').all(crate::structure::identifier)
                && self
                    .parameters
                    .iter()
                    .find(|t| t["constant_hash"].is_string())
                    == Some(&ty)
                && slots.len() == self.parameters.len()
                && slots.iter().copied().collect::<BTreeSet<_>>() == (0..slots.len()).collect() =>
            {
                ()
            }
            _ => return Err(bad()),
        }
        Ok(json!({"encoding_version":1,"body":self}))
    }

    fn valid_match(&self, slot: usize, arms: &[Arm], outer: &[usize]) -> bool {
        self.parameters
            .get(slot)
            .is_some_and(|t| t["constant_hash"].is_string())
            && scalar(&self.result).is_some()
            && !arms.is_empty()
            && arms.iter().all(|a| {
                let frames = [&[a.arity][..], outer].concat();
                let valid = |p: Payload| p.resolve(&frames).is_some_and(|(n, k)| k < *n);
                crate::structure::identifier(&a.variant)
                    && a.guard.is_none_or(valid)
                    && match &a.value {
                        Leaf::Match { slot, arms } => self.valid_match(*slot, arms, &frames),
                        Leaf::Parameter(i) => self.parameters.get(*i).and_then(scalar).is_some(),
                        Leaf::Payload(i) => valid(*i),
                        _ => true,
                    }
            })
    }
    pub fn check(&self, declarations: &BTreeMap<String, Vec<Variant>>) -> Result<()> {
        self.ast()?;
        match &self.operation {
            Operation::Match { slot, arms } => self.check_match(*slot, arms, declarations, &[])?,
            Operation::Construct { variant, values } => {
                let variants = declarations.get(&self.constant_hash).ok_or_else(bad)?;
                let types = payload(variants, variant)?;
                if values.len() != types.len() {
                    return Err(invalid("wrong enum constructor arity"));
                }
                for (v, t) in values.iter().zip(types) {
                    self.check_leaf(v, &[], t)?;
                }
            }
            Operation::Forward { .. } | Operation::Package { .. } => (),
        }
        Ok(())
    }
    fn check_leaf(&self, v: &Leaf, locals: &[&[String]], expected: &str) -> Result<()> {
        let ty = match v {
            Leaf::Match { .. } => None,
            Leaf::Payload(i) => i
                .resolve(locals)
                .and_then(|(types, k)| types.get(k))
                .map(String::as_str),
            Leaf::Parameter(i) => self.parameters.get(*i).and_then(Value::as_str),
            Leaf::Bool(_) => Some("Bool"),
            Leaf::I8(_) => Some("I8"),
            Leaf::I16(_) => Some("I16"),
            Leaf::I32(_) => Some("I32"),
            Leaf::I64(_) => Some("I64"),
            Leaf::U8(_) => Some("U8"),
            Leaf::U16(_) => Some("U16"),
            Leaf::U32(_) => Some("U32"),
            Leaf::U64(_) => Some("U64"),
        };
        if ty != Some(expected) {
            return Err(invalid("wrong nominal enum scalar type"));
        }
        Ok(())
    }
    fn check_match(
        &self,
        slot: usize,
        arms: &[Arm],
        declarations: &BTreeMap<String, Vec<Variant>>,
        outer: &[&[String]],
    ) -> Result<()> {
        let pin = self.parameters[slot]["constant_hash"]
            .as_str()
            .ok_or_else(bad)?;
        let variants = declarations.get(pin).ok_or_else(bad)?;
        let mut covered = BTreeSet::new();
        for a in arms {
            let types = payload(variants, &a.variant)?;
            if a.arity != types.len() || covered.contains(&a.variant) {
                return Err(invalid("unreachable enum arm or wrong arity"));
            }
            let frames = [&[types][..], outer].concat();
            if let Some(i) = a.guard {
                self.check_leaf(&Leaf::Payload(i), &frames, "Bool")?;
            } else {
                covered.insert(&a.variant);
            }
            if let Leaf::Match { slot, arms } = &a.value {
                self.check_match(*slot, arms, declarations, &frames)?;
            } else {
                self.check_leaf(&a.value, &frames, self.result.as_str().ok_or_else(bad)?)?;
            }
        }
        if covered.len() != variants.len() {
            return Err(invalid("non-exhaustive nominal enum match"));
        }
        Ok(())
    }
}
fn payload<'a>(variants: &'a [Variant], name: &str) -> Result<&'a [String]> {
    variants
        .iter()
        .find(|v| v.name == name)
        .map(|v| v.payload.as_slice())
        .ok_or_else(|| invalid("unknown enum variant"))
}
pub fn project(
    sig: &Value,
    source: &str,
    resolve: impl FnOnce(&str) -> Option<Reference>,
) -> Result<(NamedFunctionText, Body)> {
    if !covers(sig) {
        return Err(bad());
    }
    let args = sig["parameters"].as_array().ok_or_else(bad)?;
    // Nominal variants are qualified. Bare names, including Rust prelude
    // variants, denote data here. Native emission escapes parameters and
    // payload bindings together to preserve nested shadowing.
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
    let mut syntax = compound::parse(source)?;
    crate::canonical_ast::lexical::Ungroup.visit_block_mut(&mut syntax);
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
    } else if let Expr::Call(call) = tail {
        let Expr::Path(p) = call.func.as_ref() else {
            return Err(bad());
        };
        if !call.attrs.is_empty() { return Err(bad()); }
        let name = compound::plain_qualified_call(p).ok_or_else(bad)?;
        let slots = call
            .args
            .iter()
            .map(|e| match leaf(e, &params, &[])? {
                Leaf::Parameter(i) => Ok(i),
                _ => Err(bad()),
            })
            .collect::<Result<Vec<_>>>()?;
        let reference = resolve(&name).ok_or_else(|| invalid("expected exact nominal binding"))?;
        (
            args.iter()
                .find_map(|p| p["type"]["constant_hash"].as_str())
                .ok_or_else(bad)?,
            match reference {
                Reference::Direct(reference) => Operation::Forward {
                    kind: "interface_call".into(),
                    name,
                    slots,
                    reference,
                },
                Reference::Package(reference)
                    if crate::unified_imports::same_qualified_path(&name, &reference.qualified_interface)? => {
                    Operation::Package {
                        kind: "package_call".into(),
                        slots,
                        reference,
                    }
                }
                _ => return Err(bad()),
            },
        )
    } else {
        let Expr::Match(m) = tail else {
            return Err(bad());
        };
        let (slot, arms) = matching(m, &params, args, &[])?;
        (
            args[slot]["type"]["constant_hash"]
                .as_str()
                .ok_or_else(bad)?,
            Operation::Match { slot, arms },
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
            package_references: if let Operation::Package { reference, .. } = &body.operation {
                vec![reference.clone()]
            } else {
                vec![]
            },
            scalar_references: if let Operation::Forward {
                reference, slots, ..
            } = &body.operation
            {
                vec![ScalarReference::NominalDirect {
                    reference: reference.clone(),
                    parameters: slots
                        .iter()
                        .map(|i| {
                            let ty = &body.parameters[*i];
                            if let Some(h) = ty["constant_hash"].as_str() {
                                format!("Constant_{h}")
                            } else {
                                ty.as_str().unwrap().to_owned()
                            }
                        })
                        .collect(),
                    result: body.result.as_str().unwrap().to_owned(),
                }]
            } else {
                vec![]
            },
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
    let (fresh, body) = project(&sig, &named.text, |_| {
        match named.scalar_references.as_slice() {
            [ScalarReference::NominalDirect { reference, .. }] => {
                Some(Reference::Direct(reference.clone()))
            }
            [] if named.package_references.len() == 1 => {
                Some(Reference::Package(named.package_references[0].clone()))
            }
            _ => None,
        }
    })?;
    if fresh != *named {
        return Err(bad());
    }
    body.ast().map(Some)
}
