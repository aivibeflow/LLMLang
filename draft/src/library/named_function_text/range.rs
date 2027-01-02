//! Replay ordinary guarded comparisons of shared byte windows.
use crate::canonical_ast::{
    AuthoredExpression as E, AuthoredStatement as S, BodyType, BorrowRole,
    Comparison, GuardedByteRange, ScalarBody, ScalarType,
};
use crate::{invalid, Result};
use syn::{BinOp, Block, Expr, ExprIndex, Ident, Lit, Pat, RangeLimits, Stmt, Type};

fn unsupported() -> crate::Error {
    invalid("unsupported named guarded range expression or statement")
}

pub(super) fn word() -> BodyType {
    BodyType::Scalar(ScalarType::Usize)
}

pub(super) fn bytes() -> BodyType {
    BodyType::Sequence { element: Box::new(BodyType::Scalar(ScalarType::U8)), role: BorrowRole::Shared }
}

/// Skip grouping parentheses when identifying a shared window.
fn unparenthesized(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(paren) = expr {
        if !paren.attrs.is_empty() {
            break;
        }
        expr = &paren.expr;
    }
    expr
}

/// Lower a half-open window behind a shared reference.
fn window(index: &ExprIndex) -> Result<E> {
    let Expr::Range(range) = unparenthesized(&index.index) else { return Err(unsupported()); };
    if !index.attrs.is_empty() || !range.attrs.is_empty()
        || !matches!(range.limits, RangeLimits::HalfOpen(_))
        || (range.start.is_none() && range.end.is_none())
    {
        return Err(unsupported());
    }
    let start = range.start.as_deref().map(expression).transpose()?
        .unwrap_or_else(|| E::Integer { ty: ScalarType::Usize, value: "0".into() });
    Ok(E::RangeSlice {
        base: Box::new(expression(&index.expr)?),
        start: Box::new(start),
        end: range.end.as_deref().map(expression).transpose()?.map(Box::new),
    })
}

fn expression(value: &Expr) -> Result<E> {
    Ok(match value {
        Expr::Path(path) if path.qself.is_none() => E::Name(path.path.get_ident().ok_or_else(unsupported)?.to_string()),
        Expr::Paren(paren) => return expression(&paren.expr),
        Expr::Lit(literal) => match &literal.lit {
            Lit::Bool(value) => E::Bool(value.value),
            Lit::ByteStr(value) if value.suffix().is_empty() => E::ByteString(value.value()),
            Lit::Int(value) if matches!(value.suffix(), "" | "usize") => E::Integer {
                ty: ScalarType::Usize, value: value.base10_parse::<u64>().map_err(|_| unsupported())?.to_string(),
            },
            _ => return Err(unsupported()),
        },
        Expr::Call(call) => {
            let Expr::Path(path) = call.func.as_ref() else { return Err(unsupported()) };
            if path.qself.is_some() || path.path.leading_colon.is_some() || path.path.segments.len() != 2
                || path.path.segments[0].ident != "slice" || path.path.segments[1].ident != "len"
                || call.args.len() != 1
            {
                return Err(unsupported());
            }
            E::SliceLen { operand: Box::new(expression(&call.args[0])?) }
        }
        Expr::Reference(reference) if reference.attrs.is_empty() && reference.mutability.is_none() => {
            let Expr::Index(index) = unparenthesized(&reference.expr) else { return Err(unsupported()); };
            return window(index);
        }
        Expr::Binary(binary) => {
            let left = Box::new(expression(&binary.left)?);
            let right = Box::new(expression(&binary.right)?);
            let operator = match binary.op {
                BinOp::Or(_) => return Ok(E::LogicalOr { left, right }),
                BinOp::Ne(_) => Comparison::NotEqual,
                BinOp::Gt(_) => Comparison::Greater,
                BinOp::Lt(_) => Comparison::Less,
                BinOp::Ge(_) => Comparison::GreaterOrEqual,
                BinOp::Le(_) => Comparison::LessOrEqual,
                _ => return Err(unsupported()),
            };
            E::Compare { operator, left, right }
        }
        _ => return Err(unsupported()),
    })
}

fn statements(block: &Block) -> Result<Vec<S>> {
    block.stmts.iter().enumerate().map(|(index, statement)| {
        Ok(match statement {
            Stmt::Local(local) => {
                let (pat, annotation) = match &local.pat {
                    Pat::Type(typed) if typed.attrs.is_empty() => (typed.pat.as_ref(), Some(typed.ty.as_ref())),
                    pat => (pat, None),
                };
                let Pat::Ident(binding) = pat else { return Err(unsupported()); };
                if !binding.attrs.is_empty() || binding.mutability.is_some()
                    || binding.by_ref.is_some() || binding.subpat.is_some()
                {
                    return Err(unsupported());
                }
                let initializer = expression(&local.init.as_ref().ok_or_else(unsupported)?.expr)?;
                let ty = match initializer {
                    E::ByteString(_) => bytes(),
                    E::SliceLen { .. } => word(),
                    _ => return Err(unsupported()),
                };
                if let Some(annotation) = annotation {
                    if ty != word() || !matches!(annotation,
                        Type::Path(path) if path.qself.is_none() && path.path.is_ident("USize"))
                    {
                        return Err(invalid("named guarded range local annotation disagrees with its initializer"));
                    }
                }
                S::Let { name: binding.ident.to_string(), ty, initializer }
            }
            Stmt::Expr(Expr::If(branch), None) if branch.else_branch.is_none() => S::If {
                condition: expression(&branch.cond)?,
                then_branch: statements(&branch.then_branch)?,
                else_branch: Vec::new(),
            },
            Stmt::Expr(Expr::Return(ret), Some(_)) =>
                S::Return(expression(ret.expr.as_deref().ok_or_else(unsupported)?)?),
            Stmt::Expr(value, None) if index + 1 == block.stmts.len() => S::Return(expression(value)?),
            _ => return Err(unsupported()),
        })
    }).collect()
}

pub(super) fn project(block: &Block, parameters: &[(Ident, BodyType)]) -> Result<ScalarBody> {
    let parameters = parameters.iter().map(|(parameter, ty)| {
        (parameter.to_string(), ty.clone())
    }).collect::<Vec<_>>();
    let body = ScalarBody::normalize(&parameters, BodyType::Scalar(ScalarType::Bool), &statements(block)?)?;
    if GuardedByteRange::check(&body).is_none() {
        return Err(invalid("named guarded range requires the ordered bounds and exact shared window"));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotated_bound_and_grouped_window_replay_the_same_checked_prefix() {
        let source = r#"{
            let prefix = b"a";
            let width: USize = slice::len(prefix);
            if slice::len(input) <= width || &(input[(0)..(width)]) != prefix {
                return false;
            }
            true
        }"#;
        let input = (syn::parse_str("input").unwrap(), super::bytes());
        let replay = |source: &str| project(&syn::parse_str(source).unwrap(), std::slice::from_ref(&input));
        let expected = source.replace("width: USize", "width").replace("&(input[(0)..(width)])", "&input[..width]");
        assert_eq!(replay(source).unwrap(), replay(&expected).unwrap());
        assert!(replay(&source.replace("width: USize", "width: U64")).is_err());
        assert!(replay(&source.replace("slice::len(input) <= width || ", "")).is_err());
    }

    #[test]
    fn named_guarded_range_and_byte_record_retain_distinct_wire_identities() {
        use crate::canonical_ast::AstEnvelope;
        use crate::named_function_text::NamedFunctionText;
        use crate::record::{decode_unified_function_row, encode_unified_function_row};
        use crate::semantic_identity::SemanticFunction;
        use serde_json::json;
        let mut package = crate::Package::empty(crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        }).as_unified_profile().unwrap();
        let signature = crate::FunctionSignature { typed: json!({
            "parameters":[{"name":"source","type":"ByteSlice"}], "result":"Bool"
        }) };
        let pin = package.stage_function_signature(&signature.typed).unwrap();
        let text = r#"{
            let prefix = b"pub fn scalar";
            let width = slice::len(prefix);
            if slice::len(source) <= width || &source[..width] != prefix {
                return false;
            }
            true
        }"#;
        let range = AstEnvelope { encoding_version: 1,
            body: project(&syn::parse_str(text).unwrap(), &[(syn::parse_str("source").unwrap(), super::bytes())]).unwrap(),
        };
        let named = NamedFunctionText::from_typed_compound(text, &signature, &range).unwrap().unwrap();
        let (record, program) = NamedFunctionText::from_byte_record(&package, &signature, text, vec![]).unwrap();
        assert_eq!(named, record);
        let range = serde_json::to_value(range).unwrap();
        assert_ne!(range, program);
        let mut hashes = Vec::new();
        for body in [range, program] {
            let mut f = SemanticFunction::from_projection(
                &pin,
                body,
                crate::canonical_ast::empty_length_contract(),
                "x86_64",
                "linux",
                Some(named.clone()),
            )
            .unwrap();
            hashes.push(f.body_hash.clone());
            let row = f.to_row().unwrap();
            let bytes = encode_unified_function_row(&f.impl_hash, &row).unwrap();
            let (key, restored) = decode_unified_function_row(&bytes).unwrap();
            assert_eq!(key, f.impl_hash);
            assert_eq!(restored, row);
            assert_eq!(encode_unified_function_row(&key, &restored).unwrap(), bytes);
            f.named_text.as_mut().unwrap().text.push(' ');
            assert!(f.validate().is_err());
        }
        assert_ne!(hashes[0], hashes[1]);
    }
}
