//! Straight-line updates of disjoint record arguments. Slots, never local
//! spellings, identify the owner of a place and the source of each read.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{Expr, Stmt};

pub const KIND: &str = "record_mutation";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    kind: String,
    pub parameters: Vec<Value>,
    pub steps: Vec<Step>,
    pub result: Value,
    pub returned: Read,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    Bind(Read),
    ParentWrite {
        path: Vec<String>,
        value: i64,
    },
    Write {
        slot: usize,
        field: String,
        value: Read,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Read {
    Slot(usize),
    Field { slot: usize, field: String },
    Bool(bool),
    I64(i64),
    Unit,
}
pub fn scalar(t: &Value) -> bool {
    matches!(
        t.as_str(),
        Some("Bool" | "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64")
    )
}

impl Body {
    fn validate(&self) -> Result<()> {
        let mut owned = None;
        for (i, t) in self.parameters.iter().enumerate() {
            if let Some((pin, mode)) = receiver_type(t) {
                crate::check_hash(pin)?;
                if mode == ReceiverMode::Owned && owned.replace(i).is_some() {
                    return Err(invalid("one owned record must transfer to the result"));
                }
            } else if !scalar(t) {
                return Err(invalid("expected scalar or exact record argument"));
            }
        }
        let mut count = self.parameters.len();
        let mut wrote = false;
        let valid = |s: &str| {
            syn::parse_str::<syn::Ident>(s)
                .is_ok_and(|id| id.to_string() == s && !s.starts_with("r#"))
        };
        let check = |read: &Read, n: usize| match read {
            Read::Field { slot, field } => {
                valid(field) && self.parameters.get(*slot).and_then(receiver_type).is_some()
            }
            Read::Slot(i) => *i < n && self.parameters.get(*i).is_none_or(scalar),
            Read::Unit => false,
            _ => true,
        };
        if matches!(self.steps.first(), Some(Step::ParentWrite { .. })) {
            let mut parent = None;
            if self.kind != KIND
                || self.result != "Unit"
                || !matches!(self.returned, Read::Unit)
                || self.parameters.len() != 1
                || !matches!(
                    receiver_type(&self.parameters[0]),
                    Some((_, ReceiverMode::Exclusive))
                )
                || self.steps.len() > 2
                || !self.steps.iter().all(|step| {
                    let Step::ParentWrite { path, .. } = step else {
                        return false;
                    };
                    if path.len() < 2 || !path.iter().all(|name| valid(name)) {
                        return false;
                    }
                    let prefix = &path[..path.len() - 1];
                    parent.replace(prefix).is_none_or(|p| p == prefix)
                })
            {
                return Err(invalid(
                    "expected one exclusive argument and writes to one explicit parent",
                ));
            }
            return Ok(());
        }
        for step in &self.steps {
            match step {
                Step::Bind(read) if check(read, count) => count += 1,
                Step::Write { slot, field, value }
                    if valid(field)
                        && check(value, count)
                        && matches!(
                            self.parameters.get(*slot).and_then(receiver_type),
                            Some((_, ReceiverMode::Exclusive | ReceiverMode::Owned))
                        ) =>
                {
                    wrote = true
                }
                _ => {
                    return Err(invalid(
                        "record writes require an owned or exclusive parameter and scalar reads",
                    ))
                }
            }
        }
        if !wrote || self.kind != KIND {
            return Err(invalid("missing record update"));
        }
        match owned {
            Some(i)
                if matches!(self.returned,Read::Slot(j) if j==i)
                    && self.parameters[i] == self.result =>
            {
                Ok(())
            }
            None if self.result == "Unit" && matches!(self.returned, Read::Unit) => Ok(()),
            None if scalar(&self.result) && check(&self.returned, count) => Ok(()),
            _ => Err(invalid(
                "expected a scalar result or exactly one owned record transfer",
            )),
        }
    }
    pub fn ast(&self) -> Result<Value> {
        self.validate()?;
        Ok(json!({"encoding_version":1,"body":self}))
    }
}
pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}

fn read(e: &Expr, names: &[String]) -> Result<Read> {
    let bad = || invalid("expected a direct record field, scalar binding, Bool or I64 literal");
    match e {
        Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() => {
            let name = p.path.get_ident().ok_or_else(bad)?.to_string();
            Ok(Read::Slot(
                names.iter().position(|x| x == &name).ok_or_else(bad)?,
            ))
        }
        Expr::Field(f) if f.attrs.is_empty() => {
            let syn::Member::Named(id) = &f.member else {
                return Err(bad());
            };
            let Read::Slot(slot) = read(&f.base, names)? else {
                return Err(bad());
            };
            Ok(Read::Field {
                slot,
                field: id.to_string(),
            })
        }
        Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
            syn::Lit::Bool(b) => Ok(Read::Bool(b.value)),
            syn::Lit::Int(i) if i.suffix() == "i64" => {
                Ok(Read::I64(i.base10_parse().map_err(|_| bad())?))
            }
            _ => Err(bad()),
        },
        _ => Err(bad()),
    }
}

pub fn candidate(sig: &Value, source: &str) -> bool {
    sig["parameters"]
        .as_array()
        .is_some_and(|args| args.iter().any(|a| receiver_type(&a["type"]).is_some()))
        && compound::parse(source).is_ok_and(|b| {
            b.stmts.iter().any(
                |s| matches!(s,Stmt::Expr(Expr::Assign(a),_) if matches!(*a.left,Expr::Field(_))),
            )
        })
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Body)> {
    let bad = || invalid("expected straight-line record mutation with explicit disjoint arguments");
    if sig.get("type_parameters").is_some()
        || sig.get("callable_kind").is_some()
        || sig["safety"] == "unsafe"
    {
        return Err(bad());
    }
    let mut names = Vec::new();
    let mut parameters = Vec::new();
    let push = |names: &mut Vec<String>, name: String| -> Result<()> {
        if names.contains(&name)
            || name.starts_with("r#")
            || (syn::parse_str::<syn::Ident>(&name).is_err()
                && !(names.is_empty() && name == "self"))
        {
            return Err(bad());
        }
        names.push(name);
        Ok(())
    };
    for arg in sig["parameters"].as_array().ok_or_else(bad)? {
        push(&mut names, arg["name"].as_str().ok_or_else(bad)?.into())?;
        parameters.push(arg["type"].clone());
    }
    let syntax = compound::parse(source)?;
    let (last, prefix) = syntax.stmts.split_last().ok_or_else(bad)?;
    let prefix = if sig["result"] == "Unit" {
        &syntax.stmts[..]
    } else {
        prefix
    };
    let mut steps = Vec::new();
    for stmt in prefix {
        steps.push(match stmt {
            Stmt::Local(l) if l.attrs.is_empty() => {
                let syn::Pat::Ident(id) = &l.pat else {
                    return Err(bad());
                };
                let init = l.init.as_ref().ok_or_else(bad)?;
                if init.diverge.is_some()
                    || !id.attrs.is_empty()
                    || id.by_ref.is_some()
                    || id.mutability.is_some()
                    || id.subpat.is_some()
                {
                    return Err(bad());
                }
                let value = read(&init.expr, &names)?;
                push(&mut names, id.ident.to_string())?;
                Step::Bind(value)
            }
            Stmt::Expr(Expr::Assign(a), Some(_)) if a.attrs.is_empty() => {
                if matches!(&*a.left,Expr::Field(f) if matches!(*f.base,Expr::Field(_))) {
                    let mut path = Vec::new();
                    let mut base = &*a.left;
                    while let Expr::Field(f) = base {
                        if !f.attrs.is_empty() {
                            return Err(bad());
                        }
                        let syn::Member::Named(field) = &f.member else {
                            return Err(bad());
                        };
                        path.push(field.to_string());
                        base = &f.base;
                    }
                    path.reverse();
                    if !matches!(read(base, &names)?, Read::Slot(0)) {
                        return Err(bad());
                    }
                    let super::parent_record::Initializer::I64(value) =
                        super::parent_record::Initializer::parse(&a.right)?
                    else {
                        return Err(bad());
                    };
                    Step::ParentWrite { path, value }
                } else {
                    let Read::Field { slot, field } = read(&a.left, &names)? else {
                        return Err(bad());
                    };
                    Step::Write {
                        slot,
                        field,
                        value: read(&a.right, &names)?,
                    }
                }
            }
            _ => return Err(bad()),
        });
    }
    let returned = if sig["result"] == "Unit" {
        Read::Unit
    } else {
        let tail = match last {
            Stmt::Expr(Expr::Return(r), _) if r.attrs.is_empty() => {
                r.expr.as_deref().ok_or_else(bad)?
            }
            Stmt::Expr(e, None) => e,
            _ => return Err(bad()),
        };
        read(tail, &names)?
    };
    let body = Body {
        kind: KIND.into(),
        parameters,
        steps,
        result: sig["result"].clone(),
        returned,
    };
    body.validate()?;
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(crate::function_signature_text(sig)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        body,
    ))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(text) = named
        .scalar_signature
        .as_deref()
        .filter(|t| t.contains("struct_impl_hash") && named.text.contains('='))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(text)?;
    if !candidate(&sig, &named.text) {
        return Ok(None);
    }
    let (canonical, body) = project(&sig, &named.text)?;
    if &canonical != named {
        return Err(invalid("noncanonical record mutation source or metadata"));
    }
    body.ast().map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canonical_ast::{decode_body, encode_body},
        semantic_identity::body_hash,
    };

    fn signature() -> Value {
        let pin = json!({"struct_impl_hash":"a".repeat(64)});
        json!({"parameters":[{"name":"a","type":{"borrow":"shared","type":pin}},
                             {"name":"b","type":{"borrow":"exclusive","type":pin}}],"result":"I64"})
    }

    #[test]
    fn binding_order_and_borrow_mode_survive_replay() -> Result<()> {
        let sig = signature();
        let source = "{ let old = b.low; b.low = a.low; b.high = a.high; return old; }";
        let (mut named, body) = project(&sig, source)?;
        let ast = body.ast()?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(named.project(&"b".repeat(64))?, ast);
        assert_eq!(
            project(&sig, &source.replace("old", "prior"))?.1.ast()?,
            ast
        );
        let swapped = source.replace(
            "b.low = a.low; b.high = a.high;",
            "b.high = a.high; b.low = a.low;",
        );
        assert_ne!(
            body_hash(&ast)?,
            body_hash(&project(&sig, &swapped)?.1.ast()?)?
        );
        let mut exclusive = sig.clone();
        exclusive["parameters"][0]["type"]["borrow"] = json!("exclusive");
        assert_ne!(
            body_hash(&ast)?,
            body_hash(&project(&exclusive, source)?.1.ast()?)?
        );
        assert!(named
            .check_signature(&crate::FunctionSignature { typed: exclusive })
            .is_err());
        named.text = source.into();
        assert!(named.project(&"b".repeat(64)).is_err());
        Ok(())
    }

    #[test]
    fn forged_slots_and_aggregate_aliases_fail_closed() -> Result<()> {
        let sig = signature();
        let ast = project(&sig, "{ b.low = a.low; return b.low; }")?.1.ast()?;
        for (path, replacement) in [
            ("/body/steps/0/write/slot", json!(0)),
            ("/body/steps/0/write/value", json!({"slot":2})),
            ("/body/steps/0/write/value", json!({"slot":0})),
            ("/body/returned", json!({"slot":1})),
            ("/body/parameters/0/type/struct_impl_hash", json!("stale")),
            ("/body/steps/0/write/field", json!("alias.value")),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = replacement;
            assert!(encode_body(&forged).is_err(), "{forged}");
        }
        Ok(())
    }
}
