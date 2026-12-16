//! A scalar member read consumes a plain record parameter by value.
use crate::canonical_ast::{AuthoredExpression, AuthoredStatement, BodyType, ScalarBody, ScalarType};
use crate::{invalid, Result};
use serde_json::Value;
use syn::{Block, Expr, Ident, Member, Stmt};

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordFieldType {
    pub type_hash: String,
    pub result: ScalarType,
}

pub fn parameter(typed: &Value) -> Option<(&str, &str, ScalarType)> {
    let [input] = typed["parameters"].as_array()?.as_slice() else { return None };
    let pin = input["type"]["struct_impl_hash"].as_str()?;
    if ["callable_kind", "safety", "type_parameters"].iter().any(|field| typed.get(field).is_some()) {
        return None;
    }
    let result = typed["result"].as_str()?;
    let BodyType::Scalar(result) = crate::canonical_ast::parse_body_type_annotation(result).ok()? else { return None };
    Some((input["name"].as_str()?, pin, result))
}

pub(super) fn member(syntax: &Block) -> Result<(&Ident, &Ident)> {
    let unsupported = || invalid("expected one direct read of a named scalar record member");
    let field = match syntax.stmts.as_slice() {
        [Stmt::Expr(Expr::Field(field), None)] => field,
        [Stmt::Expr(Expr::Return(ret), Some(_))] if ret.attrs.is_empty() => {
            let Some(Expr::Field(field)) = ret.expr.as_deref() else { return Err(unsupported()) };
            field
        }
        _ => return Err(unsupported()),
    };
    let (Expr::Path(base), Member::Named(field_name)) = (field.base.as_ref(), &field.member)
        else { return Err(unsupported()) };
    if !field.attrs.is_empty() || base.qself.is_some() || !base.attrs.is_empty() {
        return Err(unsupported());
    }
    Ok((base.path.get_ident().ok_or_else(unsupported)?, field_name))
}

pub(super) fn body(syntax: &Block, reference: &RecordFieldType) -> Result<ScalarBody> {
    crate::check_hash(&reference.type_hash)?;
    let (base, field) = member(syntax)?;
    let name = base.to_string();
    let result = BodyType::Scalar(reference.result);
    ScalarBody::normalize(
        &[(name.clone(), BodyType::Record(reference.type_hash.clone()))],
        result.clone(),
        &[AuthoredStatement::Return(AuthoredExpression::FieldAccess {
            base: Box::new(AuthoredExpression::Name(name)),
            field: field.to_string(),
            ty: result,
        })],
    )
}
