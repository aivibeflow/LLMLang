//! Replay ordinary guarded comparisons of shared byte windows.
use crate::canonical_ast::{
    AuthoredExpression as E, AuthoredStatement as S, BodyType, BorrowRole,
    Comparison, GuardedByteRange, ScalarBody, ScalarType,
};
use crate::{invalid, Result};
use syn::{BinOp, Block, Expr, Ident, Lit, Pat, RangeLimits, Stmt};

fn unsupported() -> crate::Error {
    invalid("unsupported named guarded range expression or statement")
}

fn word() -> BodyType {
    BodyType::Scalar(ScalarType::Usize)
}

fn bytes() -> BodyType {
    BodyType::Sequence { element: Box::new(BodyType::Scalar(ScalarType::U8)), role: BorrowRole::Shared }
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
        Expr::Reference(reference) if reference.mutability.is_none() => {
            let Expr::Index(index) = reference.expr.as_ref() else { return Err(unsupported()) };
            let Expr::Range(range) = index.index.as_ref() else { return Err(unsupported()) };
            if !matches!(range.limits, RangeLimits::HalfOpen(_)) {
                return Err(unsupported());
            }
            let start = range.start.as_deref().map(expression).transpose()?
                .unwrap_or_else(|| E::Integer { ty: ScalarType::Usize, value: "0".into() });
            E::RangeSlice {
                base: Box::new(expression(&index.expr)?),
                start: Box::new(start),
                end: range.end.as_deref().map(expression).transpose()?.map(Box::new),
            }
        }
        Expr::Binary(binary) => {
            let left = Box::new(expression(&binary.left)?);
            let right = Box::new(expression(&binary.right)?);
            let operator = match binary.op {
                BinOp::Or(_) => return Ok(E::LogicalOr { left, right }),
                BinOp::Ne(_) => Comparison::NotEqual,
                BinOp::Gt(_) => Comparison::Greater,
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
                let Pat::Ident(binding) = &local.pat else { return Err(unsupported()) };
                if binding.mutability.is_some() {
                    return Err(unsupported());
                }
                let initializer = expression(&local.init.as_ref().ok_or_else(unsupported)?.expr)?;
                let ty = match initializer {
                    E::ByteString(_) => bytes(),
                    E::SliceLen { .. } => word(),
                    _ => return Err(unsupported()),
                };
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

pub(super) fn project(block: &Block, parameters: &[Ident]) -> Result<ScalarBody> {
    let parameters = parameters.iter().enumerate().map(|(index, parameter)| {
        (parameter.to_string(), if index == 0 { bytes() } else { word() })
    }).collect::<Vec<_>>();
    let body = ScalarBody::normalize(&parameters, BodyType::Scalar(ScalarType::Bool), &statements(block)?)?;
    if GuardedByteRange::check(&body).is_none() {
        return Err(invalid("named guarded range requires the ordered bounds and exact shared window"));
    }
    Ok(body)
}
