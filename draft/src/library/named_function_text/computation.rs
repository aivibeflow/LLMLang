//! Named cold computations. Replay the checked scalar operations with their
//! exact direct references and preserve every await as a typed AST node.
use super::*;
use serde_json::json;
use syn::{Expr, Stmt};

impl NamedFunctionText {
    pub fn from_computation(
        source: &str,
        signature: &FunctionSignature,
        expected: &Value,
    ) -> Result<Self> {
        let text = compound::render(&compound::parse(source)?)?;
        let signature = crate::function_signature_text(&signature.typed)?;
        let references = ordinary_scalar::references(expected)?;
        if replay(&signature, &text, &references)? != *expected {
            return Err(invalid("named computation disagrees with the typed source"));
        }
        Ok(Self {
            version: TEXT_VERSION,
            text,
            scalar_signature: Some(signature),
            scalar_references: references,
            record_field_type: None,
            record_constructor_type_hash: None,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
        })
    }
}

pub(super) fn replay(signature: &str, text: &str, retained: &[ScalarReference]) -> Result<Value> {
    let prototype = signature
        .strip_prefix("async (")
        .ok_or_else(|| invalid("expected async signature"))?;
    let (parameters, result) = ordinary_scalar::parse_signature(&format!("({prototype}"))?;
    let mut syntax = compound::parse(text)?;
    compound::check_canonical(&syntax, text)?;
    // Only the outer result position may contain an implicit return.
    // Retain the original spelling in named text. The typed body stores
    // the same return statement as the callable source checker.
    if let Some(last @ Stmt::Expr(_, None)) = syntax.stmts.last_mut() {
        if let Stmt::Expr(value, None) = last {
            if !matches!(value, Expr::If(_) | Expr::While(_) | Expr::Return(_)) {
                *last = syn::parse_quote!(return #value;);
            }
        }
    }
    let mut positions = Vec::new();
    strip(&mut syntax, &mut positions)?;
    let mut catalog = BTreeMap::new();
    for entry in retained {
        let ScalarReference::Direct {
            reference,
            signature,
        } = entry
        else {
            return Err(invalid("expected a direct computation edge"));
        };
        reference.validate()?;
        catalog.insert(
            (
                reference.impl_hash.clone(),
                reference.required_contract_hash.clone(),
            ),
            signature.clone(),
        );
    }
    let ir = json!(ordinary_scalar::statement_ir(&syntax, &BTreeMap::new(), true)?);
    let mut body = crate::canonical_ast::project_named_scalar(
        &parameters, result, &ir, &catalog, &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new(), true,
    )?;
    body.callable_kind = ScalarCallableKind::Async;
    let mut stored = std::collections::BTreeSet::new();
    let mut positions = positions.into_iter();
    restore(&mut body.statements, &mut positions, &mut stored)?;
    if positions.next().is_some() {
        return Err(invalid("lost poll position"));
    }
    infer_moves(&mut body.statements, &mut stored)?;
    if !stored.is_empty() {
        return Err(invalid("await requires an owned local"));
    }
    let envelope = AstEnvelope {
        encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
        body,
    };
    envelope.validate()?;
    let ast = serde_json::to_value(envelope)?;
    if ordinary_scalar::references(&ast)? != retained {
        return Err(invalid("noncanonical computation references"));
    }
    Ok(ast)
}

use crate::canonical_ast::{Expression, Statement};
use std::collections::BTreeSet;

// Match poll sites in source order, descending into both arms. The
// ordinary scalar parser independently assigns canonical binding IDs.
fn strip(block: &mut syn::Block, sites: &mut Vec<bool>) -> Result<()> {
    for step in &mut block.stmts {
        let value = match step {
            Stmt::Expr(Expr::While(w), None) => {
                strip(&mut w.body, sites)?;
                continue;
            }
            Stmt::Expr(Expr::Break(_) | Expr::Continue(_) | Expr::Assign(_), Some(_)) => continue,
            Stmt::Expr(Expr::If(branch), None) => {
                // Preserve a single Boolean guard negation independently of
                // the branch poll positions. Restore it before typing.
                let negated = matches!(branch.cond.as_ref(), Expr::Unary(op)
                    if op.attrs.is_empty() && matches!(op.op, syn::UnOp::Not(_)));
                sites.push(negated);
                if negated {
                    let Expr::Unary(op) = branch.cond.as_ref() else { unreachable!() };
                    branch.cond = op.expr.clone();
                }
                strip(&mut branch.then_branch, sites)?;
                if let Some((_, other)) = &mut branch.else_branch {
                    let Expr::Block(other) = other.as_mut() else {
                        return Err(invalid("expected else block"));
                    };
                    strip(&mut other.block, sites)?;
                }
                continue;
            }
            Stmt::Local(local) => {
                &mut local
                    .init
                    .as_mut()
                    .ok_or_else(|| invalid("missing initializer"))?
                    .expr
            }
            Stmt::Expr(Expr::Return(ret), Some(_)) => {
                ret.expr.as_mut().ok_or_else(|| invalid("missing result"))?
            }
            _ => return Err(invalid("expected computation statement")),
        };
        sites.push(matches!(value.as_ref(), Expr::Await(_)));
        if let Expr::Await(wait) = value.as_ref() {
            if !matches!(wait.base.as_ref(), Expr::Call(_) | Expr::Path(_)) {
                return Err(invalid("expected a direct or stored computation"));
            }
            *value = wait.base.clone();
        }
    }
    Ok(())
}

fn restore(
    steps: &mut [Statement],
    sites: &mut impl Iterator<Item = bool>,
    stored: &mut BTreeSet<u32>,
) -> Result<()> {
    for step in steps {
        let value = match step {
            Statement::While { body, .. } => {
                restore(body, sites, stored)?;
                continue;
            }
            Statement::Break | Statement::Continue | Statement::Assign { .. } => continue,
            Statement::If {
                then_branch,
                else_branch,
                condition,
            } => {
                if sites.next().ok_or_else(|| invalid("missing computation guard"))? {
                    *condition = Expression::LogicalNot { operand: Box::new(condition.clone()) };
                }
                restore(then_branch, sites, stored)?;
                restore(else_branch, sites, stored)?;
                continue;
            }
            Statement::Let { initializer, .. } => initializer,
            Statement::Return { value } => value,
            _ => return Err(invalid("await location changed during projection")),
        };
        if sites
            .next()
            .ok_or_else(|| invalid("missing poll position"))?
        {
            if let Expression::Binding { id } = value {
                stored.insert(*id);
            }
            *value = Expression::Await {
                operand: Box::new(value.clone()),
            };
        }
    }
    Ok(())
}

// Walk backwards from every consuming poll to its originating call.
fn infer_moves(steps: &mut [Statement], stored: &mut BTreeSet<u32>) -> Result<()> {
    for step in steps.iter_mut().rev() {
        match step {
            Statement::While { body, .. } => infer_moves(body, stored)?,
            Statement::If {
                then_branch,
                else_branch,
                ..
            } => {
                infer_moves(then_branch, stored)?;
                infer_moves(else_branch, stored)?;
            }
            Statement::Let {
                id,
                ty,
                initializer,
            } if stored.remove(id) => {
                let BodyType::Scalar(result) = *ty else {
                    return Err(invalid("non-scalar cold value"));
                };
                *ty = BodyType::Computation(result);
                if let Expression::Binding { id: source } = initializer {
                    stored.insert(*source);
                }
            }
            _ => (),
        }
    }
    Ok(())
}
