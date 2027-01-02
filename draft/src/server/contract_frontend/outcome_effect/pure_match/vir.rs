//! Conditional, declaration-level definedness in the existing VIR v3.
//! No assertion of postcondition truth, trace coverage or source refinement.
use super::{Constructor, Demand, Expression, Sort, TypedArm, TypedMatch};
use crate::{Result, ServerError};
use llmlang_spg::canonical_ast::{
    parse_unified_body_type_annotation_in,
    verification_ir::terms::{Obligation, Sort as Vir, Term},
    AstEnvelope, BodyType, Pattern, ScalarCallableForm, ScalarCallableKind, ScalarType,
};
use std::collections::BTreeMap;

fn unsupported() -> ServerError {
    ServerError::new(
        "UnsupportedProfile",
        "match outside the VIR v3 scalar fragment",
    )
}

fn pred(op: &str, args: Vec<Term>) -> Term {
    Term::apply(op, Vir::Bool, args)
}

fn boolean(value: bool) -> Term {
    Term {
        atom: value.into(),
        ..pred("bool", vec![])
    }
}

fn sort(s: Sort) -> Vir {
    match s {
        Sort::Bool => Vir::Bool,
        Sort::Int => Vir::Int,
    }
}

// Terms denote mathematical integers. Only input slots have machine ranges.
// Entry extents are fixed USize, independent of host pointer size.
fn domain(value: &Term, ty: ScalarType) -> Result<Term> {
    if ty == ScalarType::Bool {
        return Ok(boolean(true));
    }
    let (lo, hi) = ty.integer_bounds().ok_or_else(unsupported)?;
    let lo = Term {
        atom: i64::try_from(lo).map_err(|_| unsupported())?.into(),
        ..Term::integer(0)
    };
    let hi = Term::integer(u64::try_from(hi).map_err(|_| unsupported())?);
    Ok(pred(
        "and",
        vec![
            pred("le", vec![lo, value.clone()]),
            pred("le", vec![value.clone(), hi]),
        ],
    ))
}

// Return the value and its demand condition together. Validate all children
// before using short circuiting. No arithmetic exception semantics from the
// program language are imported into the contract.
fn lower(
    expr: &Expression,
    slots: &BTreeMap<u32, (Term, Term)>,
    depth: usize,
) -> Result<(Term, Term)> {
    if depth > 64 {
        return Err(unsupported());
    }
    let (operator, result, operands) = match expr {
        Expression::Boolean(b) => return Ok((boolean(*b), boolean(true))),
        Expression::Integer(n) => {
            return Ok((
                Term::integer(n.parse().map_err(|_| unsupported())?),
                boolean(true),
            ))
        }
        Expression::Variable { slot, .. } | Expression::EntryLength { slot } => {
            let expected = match expr {
                Expression::Variable { sort: ty, .. } => sort(*ty),
                _ => Vir::Int,
            };
            return slots
                .get(slot)
                .filter(|(v, _)| v.sort == expected)
                .cloned()
                .ok_or_else(unsupported);
        }
        Expression::Apply {
            operator,
            sort: ty,
            operands,
        } => (*operator, sort(*ty), operands),
    };
    if operands.is_empty() || (matches!(operator, "and" | "or") && operands.len() > 64) {
        return Err(unsupported());
    }
    let (values, mut conditions): (Vec<_>, Vec<_>) = operands
        .iter()
        .map(|(_, arg)| lower(arg, slots, depth + 1))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .unzip();
    // D(a && b) = D(a) && (a => D(b)), dual for ||. Right fold
    // keeps every later demand inside *all* earlier guards of a flat chain.
    let mut defined = conditions.pop().ok_or_else(unsupported)?;
    for (i, left) in conditions.into_iter().enumerate().rev() {
        if let Demand::IfPrevious(required) = operands[i + 1].0 {
            let guard = values[i].clone();
            let when = if required {
                guard
            } else {
                pred("not", vec![guard])
            };
            defined = pred("implies", vec![when, defined]);
        }
        defined = pred("and", vec![left, defined]);
    }
    let op = match operator {
        "+" => "add",
        "-" => "sub",
        "negate" => "neg",
        "*" if values.iter().any(|t| t.op == "int") => "mul",
        "and" | "or" | "not" => operator,
        "==" | "!=" => "eq",
        "<" | ">=" => "lt",
        "<=" => "le",
        ">" => "gt",
        // In particular, ADR-037 quotient is total but has no v3 operator.
        _ => return Err(unsupported()),
    };
    let value = Term::apply(op, result, values);
    let value = if matches!(operator, "!=" | ">=") {
        pred("not", vec![value])
    } else {
        value
    };
    Ok((value, defined))
}

fn annotation(text: &str) -> Result<BodyType> {
    parse_unified_body_type_annotation_in(text, &[]).map_err(|_| unsupported())
}

fn case(parameters: &[BodyType], arm: &TypedArm) -> Result<(Constructor, Term, Obligation)> {
    let constructor = match arm.pattern {
        Pattern::None => Constructor::None,
        Pattern::Some { .. } => Constructor::Some,
        Pattern::Ok { .. } => Constructor::Ok,
        Pattern::Err { .. } => Constructor::Err,
        _ => return Err(unsupported()),
    };
    let mut declarations = Vec::new();
    let mut premises = Vec::new();
    let mut slots = BTreeMap::new();
    let mut bind = |slot: Option<u32>, name: String, ty: ScalarType| -> Result<()> {
        let s = if ty == ScalarType::Bool {
            Vir::Bool
        } else {
            Vir::Int
        };
        let value = Term::symbol(&name, s);
        let valid = domain(&value, ty)?;
        declarations.push((name, s));
        if s == Vir::Int {
            premises.push(valid.clone());
        }
        if let Some(index) = slot {
            if slots.insert(index, (value, valid)).is_some() {
                return Err(unsupported());
            }
        }
        Ok(())
    };
    for (index, ty) in parameters.iter().enumerate() {
        let slot = Some(u32::try_from(index).map_err(|_| unsupported())?);
        match ty {
            BodyType::Scalar(t) => bind(slot, format!("arg{index}"), *t)?,
            BodyType::Sequence { element, .. } if **element == BodyType::Scalar(ScalarType::U8) => {
                bind(slot, format!("len{index}"), ScalarType::Usize)?
            }
            _ => return Err(unsupported()),
        }
    }
    if let Some(payload) = &arm.payload_type {
        let BodyType::Scalar(ty) = annotation(payload)? else {
            return Err(unsupported());
        };
        let pattern = match &arm.pattern {
            Pattern::Some { payload } | Pattern::Ok { payload } | Pattern::Err { payload } => {
                payload
            }
            _ => return Err(unsupported()),
        };
        // A later arm may skip a slot allocated by the other constructor.
        let slot = match **pattern {
            Pattern::Binding { id } => Some(id),
            Pattern::Wildcard => None,
            _ => return Err(unsupported()),
        };
        bind(slot, "payload".into(), ty)?;
    }
    let (value, defined) = lower(&arm.expression, &slots, 0)?;
    let q = Obligation::new(declarations, premises, pred("not", vec![defined]))
        .map_err(|_| unsupported())?;
    // Check the separate Boolean value against the same VIR declarations.
    // Neither value nor definedness is a premise of the other.
    value.validate_in(&q).map_err(|_| unsupported())?;
    let bytes = q.encode().map_err(|_| unsupported())?;
    Ok((
        constructor,
        value,
        Obligation::decode(&bytes).map_err(|_| unsupported())?,
    ))
}

impl TypedMatch {
    /// Emit constructor, Boolean value and definedness violation in arm order, independently
    /// of the body's exits. Typed entry and payload domains are premises.
    /// For valid fixed extents these pure operations are total. No live
    /// loan, physical validity, or initialization follows from an Int range.
    /// The AST supplies the checked parameter and result types only.
    pub fn definedness(&self, ast: &AstEnvelope) -> Result<[(Constructor, Term, Obligation); 2]> {
        if self.origin().is_none() {
            return Err(ServerError::new(
                "ValidationFailed",
                "unbound match occurrence",
            ));
        }
        let mismatch = || ServerError::new("ValidationFailed", "AST and match signature disagree");
        ast.validate().map_err(|_| mismatch())?;
        let body = &ast.body;
        if body.callable_form != ScalarCallableForm::Ordinary
            || body.callable_kind != ScalarCallableKind::Synchronous
        {
            return Err(unsupported());
        }
        let sig = &self.signature().typed;
        let params = sig["parameters"].as_array().ok_or_else(mismatch)?;
        if params.len() != body.parameters.len()
            || annotation(sig["result"].as_str().ok_or_else(unsupported)?)? != body.result
        {
            return Err(mismatch());
        }
        for (p, ty) in params.iter().zip(&body.parameters) {
            if annotation(p["type"].as_str().ok_or_else(unsupported)?)? != *ty {
                return Err(mismatch());
            }
        }
        let [a, b] = self.arms();
        Ok([case(&body.parameters, a)?, case(&body.parameters, b)?])
    }
}
