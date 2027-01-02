//! Rust lowering for the pinned validator candidate.

use super::{canonical, validation, Result};
use canonical::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode,
    DirectCallSignature, Expression as E, Pattern, Place, ScalarError, ScalarType, Statement as S,
};
use std::collections::BTreeMap;
use syn::{parse_quote, Block, Ident, ItemFn};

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
            // The resolved call supplies the exact symbol. The signature
            // controls whether the caller observes or propagates errors.
            llmlang_spg::check_hash(&reference.impl_hash).map_err(validation)?;
            let name = crate::native::source_symbol(&reference.impl_hash);
            let observed = matches!(signature, DirectCallSignature::Checked { .. });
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

fn emit_statements(out: &mut String, nodes: &[S]) -> Result<()> {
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
                emit_statements(out, statements)?;
                out.push_str("}\n");
            }
            S::If {
                condition,
                then_branch,
                else_branch,
            } => {
                out.push_str(&format!("if {} {{\n", expression(condition)?));
                emit_statements(out, then_branch)?;
                if !else_branch.is_empty() {
                    out.push_str("} else {\n");
                    emit_statements(out, else_branch)?;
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
                    emit_statements(out, &arm.statements)?;
                    out.push_str("}\n");
                }
                out.push_str("}\n");
            }
            S::While {
                condition, body, ..
            } => {
                out.push_str(&format!("while {} {{\n", expression(condition)?));
                emit_statements(out, body)?;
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
                out.push_str(&format!(
                    "{{ let value = {value}; let index = {index}; *b{id}.get_mut(index).ok_or(LlmlangError::InvalidInput)? = value; }}\n",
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

/// Lower a verified, call-free scalar block. Bind all inputs together so
/// authored argument names cannot shadow a later argument during rebinding.
pub(crate) fn scalar_block(body: &canonical::ScalarBody, inputs: &[Ident]) -> Result<Block> {
    body.validate().map_err(validation)?;
    if inputs.len() != body.parameters.len() {
        return Err(validation("scalar entry arity differs from typed parameters"));
    }
    let names = (0..inputs.len()).map(|i| quote::format_ident!("b{i}"));
    let mut source = String::from("{");
    emit_statements(&mut source, &body.statements)?;
    source.push('}');
    let mut block: Block = syn::parse_str(&source).map_err(validation)?;
    block.stmts.insert(0, parse_quote!(let (#(#names,)*) = (#(#inputs,)*);));
    Ok(block)
}

fn emit(body: &canonical::ScalarBody) -> Result<Block> {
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
    let mut output = String::from("{");
    let mut joins = BTreeMap::new();
    collect_joins(&body.statements, &mut joins)?;
    for (id, ty) in joins {
        output.push_str(&format!("let mut b{id}: {};\n", rust_type(&ty)?));
    }
    emit_statements(&mut output, &body.statements)?;
    output.push_str("}\n");
    syn::parse_str(&output).map_err(validation)
}

/// Emit the pinned candidate with the checked VIR's value-before-place order.
pub(crate) fn ordinary_candidate(
    entry: &crate::frame_validator::ResolvedEntry,
    name: &Ident,
) -> Result<ItemFn> {
    let body = entry.body();
    let block = emit(body)?;
    let statements = &block.stmts;
    let inputs = entry.inputs();
    let locals = (0..inputs.len()).map(|i| quote::format_ident!("b{i}"));
    let ty = |value| syn::parse_str::<syn::Type>(&rust_type(value)?).map_err(validation);
    let types = body.parameters.iter().map(ty).collect::<Result<Vec<_>>>()?;
    let result = ty(&body.result)?;
    Ok(parse_quote! {
        fn #name(#(#inputs: #types),*) -> core::result::Result<#result, LlmlangError> {
            let (#(#locals),*) = (#(#inputs),*);
            #(#statements)*
        }
    })
}
