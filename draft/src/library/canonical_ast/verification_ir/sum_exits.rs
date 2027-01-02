//! Source inspection only. No path is assumed feasible and no contract
//! predicate, language error, or verification result is inferred here.
use super::terms::{Sort, Term};
use super::{
    parse_unified_body_type_annotation_in, AstEnvelope, BodyType as Ty, Expression as E,
    ScalarCallableForm, ScalarCallableKind, ScalarType, Statement as S,
};
use crate::canonical_ast::{MatchArm, Pattern as P};
use crate::{function_signature_text, invalid, FunctionSignature, Result};
use std::collections::BTreeMap;

/// Integer terms denote mathematical values in the indicated source type.
/// The source type remains significant even when two VIR sorts coincide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scalar {
    pub ty: ScalarType,
    pub term: Term,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Returned {
    Some(Scalar),
    None,
    Ok(Scalar),
    Err(Scalar),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Exit {
    /// Conjunction in evaluation order. Empty means unconditional.
    pub conditions: Vec<Term>,
    pub value: Returned,
}

#[derive(Debug)]
pub struct Projection {
    /// Private positional symbols, including the exact source domains.
    pub inputs: BTreeMap<String, ScalarType>,
    pub exits: Vec<Exit>,
}

fn unsupported() -> crate::Error {
    invalid("expected pure scalar sum exits with explicit control and binding-only propagation")
}

fn sort(ty: ScalarType) -> Result<Sort> {
    match ty {
        ScalarType::Bool => Ok(Sort::Bool),
        t if t.integer_bounds().is_some() => Ok(Sort::Int),
        _ => Err(unsupported()),
    }
}

fn scalar(ty: &Ty) -> Result<ScalarType> {
    let Ty::Scalar(t) = ty else {
        return Err(unsupported());
    };
    sort(*t)?;
    Ok(*t)
}

fn negated(term: Term) -> Term {
    Term::apply("not", Sort::Bool, vec![term])
}

#[derive(Clone)]
enum Slot {
    Scalar(Scalar),
    Known(Returned),
    Sum(Term, Returned, Returned),
}

#[derive(Clone, Default)]
struct Path {
    slots: BTreeMap<u32, Slot>,
    conditions: Vec<Term>,
}

impl Path {
    fn bind(&mut self, id: u32, value: Slot) -> Result<()> {
        if self.slots.insert(id, value).is_some() {
            return Err(unsupported());
        }
        Ok(())
    }

    fn lookup(&self, expr: &E) -> Result<Slot> {
        let E::Binding { id } = expr else {
            return Err(unsupported());
        };
        self.slots.get(id).cloned().ok_or_else(unsupported)
    }

    fn emit(&self, value: Returned, exits: &mut Vec<Exit>) {
        exits.push(Exit {
            conditions: self.conditions.clone(),
            value,
        });
    }

    fn atom(&self, expr: &E) -> Result<Scalar> {
        match expr {
            E::Binding { .. } => match self.lookup(expr)? {
                Slot::Scalar(value) => Ok(value),
                _ => Err(unsupported()),
            },
            E::Bool { value } => Ok(Scalar {
                ty: ScalarType::Bool,
                term: Term {
                    atom: (*value).into(),
                    ..Term::apply("bool", Sort::Bool, vec![])
                },
            }),
            E::Integer { ty, value } => Ok(Scalar {
                ty: *ty,
                term: Term {
                    atom: value
                        .parse::<serde_json::Number>()
                        .map_err(|_| unsupported())?
                        .into(),
                    ..Term::integer(0)
                },
            }),
            E::I64 { value } => Ok(Scalar {
                ty: ScalarType::I64,
                term: Term {
                    atom: (*value).into(),
                    ..Term::integer(0)
                },
            }),
            E::LogicalNot { operand } => {
                let v = self.atom(operand)?;
                if v.ty != ScalarType::Bool {
                    return Err(unsupported());
                }
                Ok(Scalar {
                    ty: v.ty,
                    term: negated(v.term),
                })
            }
            _ => Err(unsupported()),
        }
    }

    // A residual terminates the path before the next statement or enclosing
    // constructor. The AST validator checks exact enclosing sum equality.
    fn payload(&mut self, expr: &E, exits: &mut Vec<Exit>) -> Result<Option<Scalar>> {
        let E::Try { operand } = expr else {
            return self.atom(expr).map(Some);
        };
        let success = match self.lookup(operand)? {
            Slot::Sum(tag, yes, no) => {
                self.conditions.push(negated(tag.clone()));
                self.emit(no, exits);
                self.conditions.pop();
                self.conditions.push(tag);
                yes
            }
            Slot::Known(value) => value,
            Slot::Scalar(_) => return Err(unsupported()),
        };
        match success {
            Returned::Some(v) | Returned::Ok(v) => Ok(Some(v)),
            residual => {
                self.emit(residual, exits);
                Ok(None)
            }
        }
    }

    fn dispatch(
        mut self,
        value: Returned,
        temp: Option<u32>,
        arms: &[MatchArm],
        exits: &mut Vec<Exit>,
    ) -> Result<Option<Self>> {
        if let Some(id) = temp {
            self.bind(id, Slot::Known(value.clone()))?;
        }
        for arm in arms {
            let binding = match (&arm.pattern, &value) {
                (P::Some { payload }, Returned::Some(v))
                | (P::Ok { payload }, Returned::Ok(v))
                | (P::Err { payload }, Returned::Err(v)) => Some((&**payload, v)),
                (P::None, Returned::None) => None,
                (P::Binding { .. } | P::Wildcard, _) => return Err(unsupported()),
                _ => continue,
            };
            if let Some((pattern, v)) = binding {
                match pattern {
                    P::Binding { id } => self.bind(*id, Slot::Scalar(v.clone()))?,
                    P::Wildcard => (),
                    _ => return Err(unsupported()),
                }
            }
            // Guard fallthrough is already a match on the bound temporary.
            return self.walk(&arm.statements, exits);
        }
        Err(unsupported())
    }

    // At most one live continuation per statement. No join, mutation or
    // implicit duplication of a suffix containing further observations.
    fn walk(mut self, rows: &[S], exits: &mut Vec<Exit>) -> Result<Option<Self>> {
        for row in rows {
            match row {
                S::Let {
                    id,
                    ty: Ty::Scalar(_),
                    initializer,
                } => {
                    let Some(v) = self.payload(initializer, exits)? else {
                        return Ok(None);
                    };
                    self.bind(*id, Slot::Scalar(v))?;
                }
                S::Discard {
                    value: v @ E::Try { .. },
                } => {
                    if self.payload(v, exits)?.is_none() {
                        return Ok(None);
                    }
                }
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let test = self.atom(condition)?.term;
                    let mut yes = self.clone();
                    yes.conditions.push(test.clone());
                    self.conditions.push(negated(test));
                    let left = yes.walk(then_branch, exits)?;
                    let right = self.walk(else_branch, exits)?;
                    self = match (left, right) {
                        (None, None) => return Ok(None),
                        (Some(path), None) | (None, Some(path)) => path,
                        _ => return Err(unsupported()),
                    };
                }
                S::Match {
                    scrutinee,
                    temporary,
                    arms,
                } => {
                    match self.lookup(scrutinee)? {
                        Slot::Sum(tag, yes, no) => {
                            let mut hit = self.clone();
                            hit.conditions.push(tag.clone());
                            self.conditions.push(negated(tag));
                            if hit.dispatch(yes, *temporary, arms, exits)?.is_some()
                                || self.dispatch(no, *temporary, arms, exits)?.is_some()
                            {
                                return Err(unsupported());
                            }
                        }
                        Slot::Known(v) => {
                            if self.dispatch(v, *temporary, arms, exits)?.is_some() {
                                return Err(unsupported());
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                    return Ok(None);
                }
                S::Return { value } => {
                    match value {
                        E::Binding { .. } => match self.lookup(value)? {
                            Slot::Sum(tag, yes, no) => {
                                self.conditions.push(tag.clone());
                                self.emit(yes, exits);
                                self.conditions.pop();
                                self.conditions.push(negated(tag));
                                self.emit(no, exits);
                            }
                            Slot::Known(v) => self.emit(v, exits),
                            _ => return Err(unsupported()),
                        },
                        E::None { .. } | E::OptionNone { .. } => self.emit(Returned::None, exits),
                        E::Some { operand }
                        | E::SomeInteger { operand, .. }
                        | E::Ok { operand }
                        | E::Err { operand } => {
                            if let Some(v) = self.payload(operand, exits)? {
                                self.emit(
                                    match value {
                                        E::Ok { .. } => Returned::Ok(v),
                                        E::Err { .. } => Returned::Err(v),
                                        _ => Returned::Some(v),
                                    },
                                    exits,
                                );
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                    return Ok(None);
                }
                _ => return Err(unsupported()),
            }
        }
        Ok(Some(self))
    }
}

/// Inspect a validated synchronous positional body. Sum inputs are only
/// the concrete bindings already supported by structural sum lowering.
/// This does not admit these inputs to contract predicates.
pub fn project(ast: &AstEnvelope, signature: &FunctionSignature) -> Result<Projection> {
    function_signature_text(&signature.typed)?;
    ast.validate()?;
    let body = &ast.body;
    let sig = &signature.typed;
    let read = |v: &serde_json::Value| {
        let text = v.as_str().ok_or_else(unsupported)?;
        if text.starts_with("Result<") && !text.contains(", ") {
            return parse_unified_body_type_annotation_in(&text.replace(',', ", "), &[]);
        }
        parse_unified_body_type_annotation_in(text, &[])
    };
    let params = sig["parameters"].as_array().ok_or_else(unsupported)?;
    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || sig.as_object().ok_or_else(unsupported)?.len() != 2
        || params.len() != body.parameters.len()
        || read(&sig["result"])? != body.result
    {
        return Err(unsupported());
    }
    let (ok, err) = match &body.result {
        Ty::Option(t) => (scalar(t)?, None),
        Ty::Result(t, e) => (scalar(t)?, Some(scalar(e)?)),
        _ => return Err(unsupported()),
    };
    let mut inputs = BTreeMap::new();
    let mut path = Path::default();
    for (i, (param, ty)) in params.iter().zip(&body.parameters).enumerate() {
        if read(&param["type"])? != *ty {
            return Err(unsupported());
        }
        let mut symbol = |suffix: &str, ty| -> Result<Scalar> {
            let name = format!("arg{i}{suffix}");
            inputs.insert(name.clone(), ty);
            Ok(Scalar {
                ty,
                term: Term::symbol(&name, sort(ty)?),
            })
        };
        // Keep the tag Boolean. Each payload retains its own source
        // width and signedness even when both have the VIR sort Int.
        let payload = |ty: &Ty| {
            let t = scalar(ty)?;
            (t != ScalarType::Usize).then_some(t).ok_or_else(unsupported)
        };
        let slot = match ty {
            Ty::Scalar(t) => Slot::Scalar(symbol("", *t)?),
            Ty::Option(t) => Slot::Sum(
                symbol("_tag", ScalarType::Bool)?.term,
                Returned::Some(symbol("_success", payload(t)?)?),
                Returned::None,
            ),
            Ty::Result(t, e) => Slot::Sum(
                symbol("_tag", ScalarType::Bool)?.term,
                Returned::Ok(symbol("_success", payload(t)?)?),
                Returned::Err(symbol("_error", payload(e)?)?),
            ),
            _ => return Err(unsupported()),
        };
        path.bind(u32::try_from(i).map_err(|_| unsupported())?, slot)?;
    }
    let mut exits = vec![];
    if path.walk(&body.statements, &mut exits)?.is_some() || exits.is_empty() {
        return Err(unsupported());
    }
    let names = inputs
        .iter()
        .map(|(name, t)| Ok((name.as_str(), sort(*t)?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    for exit in &exits {
        for test in &exit.conditions {
            if test.sort != Sort::Bool {
                return Err(unsupported());
            }
            test.validate_symbols(&names)?;
        }
        let v = match &exit.value {
            Returned::Some(v) if err.is_none() && v.ty == ok => v,
            Returned::None if err.is_none() => continue,
            Returned::Ok(v) if err.is_some() && v.ty == ok => v,
            Returned::Err(v) if err == Some(v.ty) => v,
            _ => return Err(unsupported()),
        };
        if v.term.sort != sort(v.ty)? {
            return Err(unsupported());
        }
        v.term.validate_symbols(&names)?;
    }
    Ok(Projection { inputs, exits })
}

#[cfg(test)]
mod tests;
