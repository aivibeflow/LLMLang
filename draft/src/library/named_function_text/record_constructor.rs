//! Replay a plain record literal with the exact result type and unsigned field expressions.
use super::ordinary_scalar;
use crate::canonical_ast::{
    AstEnvelope, AuthoredExpression as Expr, AuthoredRecordField, AuthoredStatement as Stmt,
    BodyType, CheckedArithmetic, ConversionMode, ScalarBody, ScalarType, AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use std::collections::BTreeMap;

fn unsigned(name: &str) -> Option<ScalarType> {
    match name {
        "U8" | "u8" => Some(ScalarType::U8),
        "U16" | "u16" => Some(ScalarType::U16),
        "U32" | "u32" => Some(ScalarType::U32),
        "U64" | "u64" => Some(ScalarType::U64),
        _ => None,
    }
}

fn initializer(value: &syn::Expr, inputs: &BTreeMap<&str, ScalarType>) -> Result<(Expr, ScalarType)> {
    let unsupported = || invalid("expected unsigned record initializer arithmetic");
    match value {
        syn::Expr::Paren(value) if value.attrs.is_empty() => initializer(&value.expr, inputs),
        syn::Expr::Path(value) if value.attrs.is_empty() && value.qself.is_none() => {
            let name = value.path.get_ident().ok_or_else(unsupported)?.to_string();
            let ty = *inputs.get(name.as_str()).ok_or_else(unsupported)?;
            Ok((Expr::Name(name), ty))
        }
        syn::Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::Int(value) }) if attrs.is_empty() => {
            let ty = unsigned(value.suffix()).ok_or_else(unsupported)?;
            let value = value.base10_parse::<u64>().map_err(|error| invalid(error.to_string()))?.to_string();
            ty.validate_integer(&value)?;
            Ok((Expr::Integer { ty, value }, ty))
        }
        syn::Expr::Binary(value) if value.attrs.is_empty() => {
            let operator = match value.op {
                syn::BinOp::Add(_) => CheckedArithmetic::Add,
                syn::BinOp::Sub(_) => CheckedArithmetic::Subtract,
                syn::BinOp::Mul(_) => CheckedArithmetic::Multiply,
                syn::BinOp::Div(_) => CheckedArithmetic::Divide,
                _ => return Err(unsupported()),
            };
            let (left, ty) = initializer(&value.left, inputs)?;
            let (right, other) = initializer(&value.right, inputs)?;
            if ty != other {
                return Err(invalid("record arithmetic operand widths differ"));
            }
            Ok((Expr::CheckedArithmetic { operator, left: Box::new(left), right: Box::new(right) }, ty))
        }
        syn::Expr::Cast(value) if value.attrs.is_empty() => {
            let syn::Type::Path(path) = value.ty.as_ref() else { return Err(unsupported()); };
            let target = path.path.get_ident().filter(|_| path.qself.is_none())
                .and_then(|kind| unsigned(&kind.to_string())).ok_or_else(unsupported)?;
            let (operand, source) = initializer(&value.expr, inputs)?;
            Ok((Expr::IntegerConversion {
                source, target, mode: ConversionMode::Proof, operand: Box::new(operand),
            }, target))
        }
        _ => Err(unsupported()),
    }
}

/// The existing proof adapter consumes the same ordered literal as replay.
pub fn returned_literal(block: &syn::Block) -> Option<&syn::ExprStruct> {
    returned_record(block).map(|(literal, _)| literal)
}

fn returned_record(block: &syn::Block) -> Option<(&syn::ExprStruct, Option<&syn::Ident>)> {
    fn result(stmt: &syn::Stmt) -> Option<&syn::Expr> {
        match stmt {
            syn::Stmt::Expr(syn::Expr::Return(ret), Some(_)) if ret.attrs.is_empty() => ret.expr.as_deref(),
            syn::Stmt::Expr(value, None) => Some(value),
            _ => None,
        }
    }
    if let [stmt] = block.stmts.as_slice() {
        let syn::Expr::Struct(literal) = result(stmt)? else { return None; };
        return Some((literal, None));
    }
    let [syn::Stmt::Local(local), tail] = block.stmts.as_slice() else { return None; };
    let syn::Pat::Ident(binding) = &local.pat else { return None; };
    if !local.attrs.is_empty() || !binding.attrs.is_empty() || binding.mutability.is_some()
        || binding.by_ref.is_some() || binding.subpat.is_some()
    {
        return None;
    }
    let init = local.init.as_ref().filter(|init| init.diverge.is_none())?;
    let syn::Expr::Struct(literal) = init.expr.as_ref() else { return None; };
    let syn::Expr::Path(path) = result(tail)? else { return None; };
    (path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident(&binding.ident))
        .then_some((literal, Some(&binding.ident)))
}

pub(super) fn body(block: &syn::Block, signature: &str, type_hash: &str) -> Result<AstEnvelope> {
    crate::check_hash(type_hash)?;
    let (parameters, result) = signature.split_once(") -> ")
        .ok_or_else(|| invalid("missing named record constructor signature"))?;
    let result: serde_json::Value = serde_json::from_str(result)?;
    let pin = result["struct_impl_hash"].as_str()
        .filter(|_| result.as_object().is_some_and(|object| object.len() == 1))
        .ok_or_else(|| invalid("expected an exact record constructor result"))?;
    crate::check_hash(pin)?;
    // Only the parameter projection is used here. The literal supplies the
    // independent record result, with the type resolved by the package.
    let (parameters, _) = ordinary_scalar::parse_signature(&format!("{parameters}) -> U8"))?;
    let inputs = parameters.iter().map(|(name, ty)| (name.as_str(), *ty)).collect::<BTreeMap<_, _>>();
    if inputs.values().any(|ty| !matches!(ty, ScalarType::U8 | ScalarType::U16 | ScalarType::U32 | ScalarType::U64)) {
        return Err(invalid("record constructors require unsigned scalar parameters"));
    }
    let (literal, binding) = returned_record(block).ok_or_else(|| invalid("expected a returned record literal"))?;
    if literal.qself.is_some() || literal.rest.is_some() || !literal.attrs.is_empty()
        || !literal.path.is_ident(&format!("Record_{pin}"))
    {
        return Err(invalid("record literal requires the exact result pin and explicit fields"));
    }
    let fields = literal.fields.iter().map(|field| {
        let syn::Member::Named(name) = &field.member else { return Err(invalid("expected a named record field")); };
        if field.colon_token.is_none() || !field.attrs.is_empty() {
            return Err(invalid("expected an explicit record initializer"));
        }
        let (value, ty) = initializer(&field.expr, &inputs)?;
        Ok(AuthoredRecordField { name: name.to_string(), ty: BodyType::Scalar(ty), value })
    }).collect::<Result<Vec<_>>>()?;
    let record_type = BodyType::Record(type_hash.to_owned());
    let value = Expr::RecordLiteral { type_hash: type_hash.to_owned(), fields };
    let statements = if let Some(binding) = binding {
        let name = binding.to_string();
        vec![
            Stmt::Let { name: name.clone(), ty: record_type.clone(), initializer: value },
            Stmt::Return(Expr::Name(name)),
        ]
    } else {
        vec![Stmt::Return(value)]
    };
    let body = ScalarBody::normalize(
        &parameters.into_iter().map(|(name, ty)| (name, BodyType::Scalar(ty))).collect::<Vec<_>>(),
        record_type,
        &statements,
    )?;
    Ok(AstEnvelope { encoding_version: AST_ENCODING_VERSION, body })
}
