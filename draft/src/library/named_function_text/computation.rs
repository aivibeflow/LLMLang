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
    let mut positions = Vec::new();
    // No cold values can escape. Consumption at an
    // immutable binding or a return is admitted by this projection.
    for (i, statement) in syntax.stmts.iter_mut().enumerate() {
        let value = match statement {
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
            _ => return Err(invalid("expected straight-line computation")),
        };
        if let Expr::Await(wait) = value.as_ref() {
            if !matches!(wait.base.as_ref(), Expr::Call(_) | Expr::Path(_)) {
                return Err(invalid("expected a direct or stored computation"));
            }
            *value = wait.base.clone();
            positions.push(i);
        }
    }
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
    let ir = json!(ordinary_scalar::statements(&syntax, &BTreeMap::new())?);
    let mut body =
        crate::canonical_ast::project_scalar_ir_with_calls(&parameters, result, &ir, &catalog)?;
    body.callable_kind = ScalarCallableKind::Async;
    let mut stored = std::collections::BTreeSet::new();
    for index in positions {
        use crate::canonical_ast::{Expression, Statement};
        let value = match body.statements.get_mut(index) {
            Some(Statement::Let { initializer, .. }) => initializer,
            Some(Statement::Return { value }) => value,
            _ => return Err(invalid("await location changed during projection")),
        };
        if let Expression::Binding { id } = value {
            stored.insert(*id);
        }
        *value = Expression::Await {
            operand: Box::new(value.clone()),
        };
    }
    for step in &mut body.statements {
        if let crate::canonical_ast::Statement::Let { id, ty, .. } = step {
            if stored.remove(id) {
                let BodyType::Scalar(result) = *ty else {
                    return Err(invalid("non-scalar cold value"));
                };
                *ty = BodyType::Computation(result);
            }
        }
    }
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
