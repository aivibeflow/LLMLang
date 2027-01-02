//! Direct call occurrences in ordinary named scalar bodies. Paths are JSON
//! pointers into canonical_body, before expansion or binding-name lowering.
//! These are static sites, not a trace or a claim about branch reachability.

use crate::canonical_ast::{
    AstEnvelope, BodyType, DirectCall, DirectCallSignature, Expression as E, ScalarCallSignature,
    ScalarConstant, Statement as S,
};
use crate::{invalid, semantic_identity::SemanticFunction, CallableKind, Package, Result};

/// The enclosing AST checks each argument against the corresponding parameter.
/// The embedded prototype still needs resolution against the selected callee.
#[derive(Debug, PartialEq, Eq)]
pub struct Occurrence {
    pub source: String,
    pub reference: DirectCall,
    pub signature: ScalarCallSignature,
    pub arguments: Vec<E>,
}

/// Replay the caller's immutable named projection. Only direct scalar calls
/// are representable here. Reject an unsupported subtree even in a dead arm.
pub fn project(package: &Package, caller: &str) -> Result<Vec<Occurrence>> {
    let row = package
        .tables
        .get("functions")
        .and_then(|rows| rows.get(caller))
        .ok_or_else(|| invalid("missing scalar caller"))?;
    let function = SemanticFunction::from_row(caller, row)?;
    if function.named_text.is_none() {
        return Err(invalid("expected named scalar body"));
    }
    if !package.tables.contains_key("function_signatures") {
        return Err(invalid("missing function_signatures table"));
    }
    let signature = package.function_signature(row)?;
    // Keep the original expression, including its declaration pin, in
    // Occurrence. Check the selected declaration even in an unvisited arm.
    for (constant_hash, ty) in crate::constant::scalar_constant_types(&function.canonical_body)? {
        let rows = package
            .tables
            .get("constants")
            .ok_or_else(|| invalid("missing constants table"))?;
        crate::constant::scalar_literal(rows, &ScalarConstant { constant_hash }, ty)?;
    }
    let envelope: AstEnvelope = serde_json::from_value(function.canonical_body)?;
    envelope.validate()?;
    let body = &envelope.body;
    if !package.is_unified_profile()
        || signature.callable_kind() != CallableKind::Synchronous
        || !body.has_ordinary_scalar_signature()
    {
        return Err(invalid("expected ordinary synchronous scalar function"));
    }
    let mut sites = Vec::new();
    statements(&body.statements, "/body/statements", &mut sites)?;
    Ok(sites)
}

fn statements(block: &[S], path: &str, sites: &mut Vec<Occurrence>) -> Result<()> {
    for (index, statement) in block.iter().enumerate() {
        let at = format!("{path}/{index}");
        match statement {
            S::Let {
                ty: BodyType::Scalar(_),
                initializer,
                ..
            } => expression(initializer, &format!("{at}/initializer"), sites)?,
            S::Block { statements: inner } => {
                statements(inner, &format!("{at}/statements"), sites)?
            }
            S::If {
                condition,
                then_branch,
                else_branch,
            } => {
                expression(condition, &format!("{at}/condition"), sites)?;
                statements(then_branch, &format!("{at}/then_branch"), sites)?;
                statements(else_branch, &format!("{at}/else_branch"), sites)?;
            }
            S::Return { value } | S::Discard { value } => {
                expression(value, &format!("{at}/value"), sites)?
            }
            S::Fail { .. } => {}
            _ => return Err(invalid("unsupported statement in scalar call projection")),
        }
    }
    Ok(())
}

fn expression(expr: &E, at: &str, sites: &mut Vec<Occurrence>) -> Result<()> {
    match expr {
        E::Bool { .. }
        | E::I64 { .. }
        | E::Integer { .. }
        | E::Binding { .. }
        | E::Constant { .. } => {}
        E::IntegerConversion { operand, .. } | E::LogicalNot { operand } => {
            expression(operand, &format!("{at}/operand"), sites)?
        }
        E::Compare { left, right, .. }
        | E::CheckedArithmetic { left, right, .. }
        | E::LogicalAnd { left, right }
        | E::LogicalOr { left, right } => {
            expression(left, &format!("{at}/left"), sites)?;
            expression(right, &format!("{at}/right"), sites)?;
        }
        E::DirectCall {
            reference,
            signature: DirectCallSignature::Scalar(signature),
            arguments,
        } => {
            for (index, arg) in arguments.iter().enumerate() {
                expression(arg, &format!("{at}/arguments/{index}"), sites)?;
            }
            sites.push(Occurrence {
                source: at.into(),
                reference: reference.clone(),
                signature: signature.clone(),
                arguments: arguments.clone(),
            });
        }
        _ => return Err(invalid("unsupported expression in scalar call projection")),
    }
    Ok(())
}
