//! Rust lowering for the pinned validator candidate and archival comparison.

use super::{canonical, validation, Result};
use canonical::{
    ArgumentRole, BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode, DirectCall,
    DirectCallSignature, Expression as E, Pattern, Place, ScalarError, ScalarType, Statement as S,
    ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ,
    ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT,
};
use quote::ToTokens;
use std::collections::BTreeMap;
use syn::{parse_quote, visit_mut::VisitMut, Block, ExprCall, Ident, ItemFn};

pub(crate) const PLACEHOLDERS: [&str; 4] = ["capacity", "layout", "stride", "signed_read"];

fn scalar_type(ty: ScalarType) -> Result<&'static str> {
    match ty {
        ScalarType::Bool => Ok("bool"),
        ScalarType::I32 => Ok("i32"),
        ScalarType::U8 => Ok("u8"),
        ScalarType::Usize => Ok("usize"),
        _ => Err(validation("unsupported validator scalar type")),
    }
}

fn rust_type(ty: &BodyType) -> Result<String> {
    match ty {
        BodyType::Scalar(ty) => Ok(scalar_type(*ty)?.into()),
        BodyType::Sequence {
            element,
            role: BorrowRole::Shared,
        } if **element == BodyType::Scalar(ScalarType::U8) => Ok("&[u8]".into()),
        BodyType::Array { element, length } => Ok(format!("[{}; {length}]", rust_type(element)?)),
        _ => Err(validation("unsupported validator binding type")),
    }
}

fn provider(
    reference: &DirectCall,
    signature: &DirectCallSignature,
) -> Result<(&'static str, bool)> {
    if reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT {
        return Err(validation("unexpected validator provider contract"));
    }
    use ScalarType::I32;
    let observes_error = matches!(signature, DirectCallSignature::Checked { .. });
    match (reference.impl_hash.as_str(), signature) {
        (
            ACTIVE_BOOTSTRAP_CAPACITY,
            DirectCallSignature::Checked {
                checked_scalar: scalar,
            }
            | DirectCallSignature::Scalar(scalar),
        ) if scalar.parameters == [I32, I32] && scalar.result == I32 => {
            Ok(("capacity", observes_error))
        }
        (
            ACTIVE_BOOTSTRAP_STRIDE,
            DirectCallSignature::Checked {
                checked_scalar: scalar,
            }
            | DirectCallSignature::Scalar(scalar),
        ) if scalar.parameters == [I32] && scalar.result == I32 => Ok(("stride", observes_error)),
        (
            implementation @ (ACTIVE_BOOTSTRAP_FRAME_LAYOUT | ACTIVE_BOOTSTRAP_SIGNED_READ),
            DirectCallSignature::Borrowed {
                parameters,
                argument_roles,
                result,
            },
        ) if matches!(parameters.as_slice(),
            [BodyType::Sequence { element, role: BorrowRole::Shared }, BodyType::Scalar(I32)]
                if **element == BodyType::Scalar(ScalarType::U8))
            && argument_roles == &[ArgumentRole::Shared, ArgumentRole::Value]
            && *result == BodyType::Scalar(I32) =>
        {
            let name = if implementation == ACTIVE_BOOTSTRAP_FRAME_LAYOUT {
                "layout"
            } else {
                "signed_read"
            };
            Ok((name, false))
        }
        _ => Err(validation(
            "unsupported validator provider or checked signature",
        )),
    }
}

fn joined(items: &[E]) -> Result<String> {
    Ok(items
        .iter()
        .map(expression)
        .collect::<Result<Vec<_>>>()?
        .join(", "))
}

fn binary(left: &E, operator: &str, right: &E) -> Result<String> {
    Ok(format!(
        "({} {operator} {})",
        expression(left)?,
        expression(right)?
    ))
}

fn expression(value: &E) -> Result<String> {
    match value {
        E::Bool { value } => Ok(value.to_string()),
        E::Integer { ty, value } => Ok(format!("({value}{})", scalar_type(*ty)?)),
        E::Binding { id } => Ok(format!("b{id}")),
        E::IntegerConversion {
            source,
            target,
            mode,
            operand,
        } => {
            if *mode == ConversionMode::Disable {
                return Err(validation(
                    "disabled validator integer conversions are unsupported",
                ));
            }
            // Keep the proof conversion checked in the witness so an injected
            // provider result outside the proof domain is observable.
            Ok(format!(
                "{{ let value: {} = {}; {}::try_from(value).map_err(|_| LlmlangError::ArithmeticOverflow)? }}",
                scalar_type(*source)?,
                expression(operand)?,
                scalar_type(*target)?,
            ))
        }
        E::Compare {
            operator,
            left,
            right,
        } => {
            let operator = match operator {
                Comparison::Equal => "==",
                Comparison::NotEqual => "!=",
                Comparison::Less => "<",
                Comparison::LessOrEqual => "<=",
                Comparison::Greater => ">",
                Comparison::GreaterOrEqual => ">=",
            };
            binary(left, operator, right)
        }
        E::CheckedArithmetic {
            operator,
            left,
            right,
        } => {
            let method = match operator {
                CheckedArithmetic::Add => "checked_add",
                CheckedArithmetic::Subtract => "checked_sub",
                CheckedArithmetic::Multiply => "checked_mul",
                CheckedArithmetic::Divide => "checked_div",
                CheckedArithmetic::Remainder => "checked_rem",
            };
            if matches!(
                operator,
                CheckedArithmetic::Divide | CheckedArithmetic::Remainder
            ) {
                return Ok(format!(
                    "{{ let (left, right) = ({}, {}); if right == 0 {{ return Err(LlmlangError::DivisionByZero); }} left.{method}(right).ok_or(LlmlangError::ArithmeticOverflow)? }}",
                    expression(left)?,
                    expression(right)?,
                ));
            }
            Ok(format!(
                "(({}).{method}({}).ok_or(LlmlangError::ArithmeticOverflow)?)",
                expression(left)?,
                expression(right)?,
            ))
        }
        E::LogicalAnd { left, right } => binary(left, "&&", right),
        E::LogicalOr { left, right } => binary(left, "||", right),
        E::LogicalNot { operand } => Ok(format!("(!({}))", expression(operand)?)),
        E::SliceLen { operand } => Ok(format!("({}).len()", expression(operand)?)),
        E::Index { base, index } => Ok(format!(
            "(*({}).get({}).ok_or(LlmlangError::InvalidInput)?)",
            expression(base)?,
            expression(index)?,
        )),
        E::ArrayLiteral { length, elements } if *length as u128 == elements.len() as u128 => {
            Ok(format!("[{}]", joined(elements)?))
        }
        E::DirectCall {
            reference,
            signature,
            arguments,
        } => {
            let (name, observed) = provider(reference, signature)?;
            let arguments = joined(arguments)?;
            if observed {
                Ok(format!("{name}({arguments})"))
            } else {
                Ok(format!("({name}({arguments})?)"))
            }
        }
        _ => Err(validation(format!(
            "unsupported validator expression: {value:?}"
        ))),
    }
}

fn pattern(value: &Pattern) -> Result<String> {
    match value {
        Pattern::Binding { id } => Ok(format!("b{id}")),
        Pattern::Wildcard => Ok("_".into()),
        Pattern::Ok { payload } => Ok(format!("Ok({})", pattern(payload)?)),
        Pattern::Err { payload } => Ok(format!("Err({})", pattern(payload)?)),
        Pattern::ByteRanges { ranges } if !ranges.is_empty() => {
            let alternatives = ranges
                .iter()
                .map(|range| {
                    if range.start == range.end {
                        format!("{}u8", range.start)
                    } else {
                        format!("{}u8..={}u8", range.start, range.end)
                    }
                })
                .collect::<Vec<_>>();
            Ok(alternatives.join(" | "))
        }
        _ => Err(validation(format!(
            "unsupported validator match pattern: {value:?}"
        ))),
    }
}

/// Reserve one mutable Rust local per validated join before its first enclosing branch.
fn collect_joins(nodes: &[S], joins: &mut BTreeMap<u32, BodyType>) -> Result<()> {
    for statement in nodes {
        match statement {
            S::TempLet { id, ty, .. } => {
                if joins.insert(*id, ty.clone()).is_some_and(|old| old != *ty) {
                    return Err(validation("validator join changes type between branches"));
                }
            }
            S::Block { statements }
            | S::While {
                body: statements, ..
            } => {
                collect_joins(statements, joins)?;
            }
            S::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_joins(then_branch, joins)?;
                collect_joins(else_branch, joins)?;
            }
            S::Match { arms, .. } => {
                for arm in arms {
                    collect_joins(&arm.statements, joins)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn emit_statements(out: &mut String, nodes: &[S], value_first: bool) -> Result<()> {
    for statement in nodes {
        match statement {
            S::Let {
                id,
                ty,
                initializer,
            } => {
                out.push_str(&format!(
                    "let mut b{id}: {} = {};\n",
                    rust_type(ty)?,
                    expression(initializer)?
                ));
            }
            S::TempLet {
                id, initializer, ..
            } => {
                out.push_str(&format!("b{id} = {};\n", expression(initializer)?));
            }
            S::Block { statements } => {
                out.push_str("{\n");
                emit_statements(out, statements, value_first)?;
                out.push_str("}\n");
            }
            S::If {
                condition,
                then_branch,
                else_branch,
            } => {
                out.push_str(&format!("if {} {{\n", expression(condition)?));
                emit_statements(out, then_branch, value_first)?;
                if !else_branch.is_empty() {
                    out.push_str("} else {\n");
                    emit_statements(out, else_branch, value_first)?;
                }
                out.push_str("}\n");
            }
            S::Match {
                scrutinee,
                arms,
                temporary,
            } => {
                let mut matched = expression(scrutinee)?;
                if let Some(id) = temporary {
                    out.push_str(&format!("let b{id} = {matched};\n"));
                    matched = format!("b{id}");
                }
                out.push_str(&format!("match {matched} {{\n"));
                for arm in arms {
                    out.push_str(&format!("{} => {{\n", pattern(&arm.pattern)?));
                    emit_statements(out, &arm.statements, value_first)?;
                    out.push_str("}\n");
                }
                out.push_str("}\n");
            }
            S::While {
                condition, body, ..
            } => {
                out.push_str(&format!("while {} {{\n", expression(condition)?));
                emit_statements(out, body, value_first)?;
                out.push_str("}\n");
            }
            S::Assign {
                place: Place::Local { id },
                value,
            } => {
                out.push_str(&format!("b{id} = {};\n", expression(value)?));
            }
            S::Assign {
                place: Place::Element { base, index },
                value,
            } => {
                let E::Binding { id } = base.as_ref() else {
                    return Err(validation(
                        "validator indexed assignment requires a local base",
                    ));
                };
                let value = expression(value)?;
                let index = expression(index)?;
                let operands = if value_first {
                    format!("let value = {value}; let index = {index};")
                } else {
                    format!("let index = {index}; let value = {value};")
                };
                out.push_str(&format!(
                    "{{ {operands} *b{id}.get_mut(index).ok_or(LlmlangError::InvalidInput)? = value; }}\n",
                ));
            }
            S::Return { value } => {
                out.push_str(&format!("return Ok({});\n", expression(value)?));
            }
            S::Fail { error } => {
                let variant = match error {
                    ScalarError::ArithmeticOverflow => "ArithmeticOverflow",
                    ScalarError::DivisionByZero => "DivisionByZero",
                    ScalarError::InvalidInput => "InvalidInput",
                };
                out.push_str(&format!("return Err(LlmlangError::{variant});\n"));
            }
            S::Discard { value } => out.push_str(&format!("let _ = {};\n", expression(value)?)),
            _ => {
                return Err(validation(format!(
                    "unsupported validator statement: {statement:?}"
                )))
            }
        }
    }
    Ok(())
}

fn emit(body: &canonical::ScalarBody, value_first: bool) -> Result<String> {
    body.validate().map_err(validation)?;
    if !matches!(body.parameters.as_slice(),
        [BodyType::Sequence { element, role: BorrowRole::Shared }, BodyType::Scalar(ScalarType::U8)]
            if **element == BodyType::Scalar(ScalarType::U8))
        || body.result != BodyType::Scalar(ScalarType::Bool)
    {
        return Err(validation(
            "unexpected native validator comparison signature",
        ));
    }
    let mut output =
        String::from("fn validate_candidate(b0: &[u8], b1: u8) -> Result<bool, LlmlangError> {\n");
    let mut joins = BTreeMap::new();
    collect_joins(&body.statements, &mut joins)?;
    for (id, ty) in joins {
        output.push_str(&format!("let mut b{id}: {};\n", rust_type(&ty)?));
    }
    emit_statements(&mut output, &body.statements, value_first)?;
    output.push_str("}\n");
    Ok(output)
}

/// Preserve the archival comparison's place-index-before-value convention.
#[cfg(test)]
pub(crate) fn emit_validator(body: &canonical::ScalarBody) -> Result<String> {
    emit(body, false)
}

/// Emit the pinned candidate with the checked VIR's value-before-place order.
pub(crate) fn ordinary_candidate(
    body: &canonical::ScalarBody,
    name: &Ident,
    symbols: &[Ident; 4],
) -> Result<ItemFn> {
    if body.body_hash().map_err(validation)? != canonical::frame_validator::ORDINARY_BODY_HASH {
        return Err(validation(
            "unexpected body for ordinary validator candidate",
        ));
    }
    let mut item = candidate_item(&emit(body, true)?, name, symbols)?;
    item.sig.inputs = parse_quote!(input: &[u8], callee_arity: u8);
    let statements = &item.block.stmts;
    let block: Block = parse_quote!({
        let (b0, b1) = (input, callee_arity);
        #(#statements)*
    });
    item.block = Box::new(block);
    Ok(item)
}

struct Relink<'a>(&'a [Ident; 4]);
impl VisitMut for Relink<'_> {
    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        if let syn::Expr::Path(path) = call.func.as_ref() {
            if let Some(index) = PLACEHOLDERS
                .iter()
                .position(|name| path.path.is_ident(name))
            {
                let symbol = &self.0[index];
                call.func = Box::new(parse_quote!(#symbol));
            }
        }
        syn::visit_mut::visit_expr_call_mut(self, call);
    }
}

/// Reconnect only helper names in the separate typed native comparison emitter.
pub(crate) fn candidate_item(
    generated: &str,
    name: &Ident,
    symbols: &[Ident; 4],
) -> Result<ItemFn> {
    let mut item: ItemFn = syn::parse_str(generated).map_err(validation)?;
    let expected: syn::Signature =
        parse_quote!(fn validate_candidate(b0: &[u8], b1: u8) -> Result<bool, LlmlangError>);
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "typed validator comparison has an unexpected ABI",
        ));
    }
    item.sig.ident = name.clone();
    item.sig.output = parse_quote!(-> core::result::Result<bool, LlmlangError>);
    Relink(symbols).visit_item_fn_mut(&mut item);
    Ok(item)
}
