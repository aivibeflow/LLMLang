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

pub(super) fn member(syntax: &Block) -> Result<(&Ident, Option<&Ident>, &Ident)> {
    let unsupported = || invalid("expected a scalar record member read from the parameter or its moved alias");
    let (alias, read) = match syntax.stmts.as_slice() {
        [read] => (None, read),
        [Stmt::Local(local), read] if local.attrs.is_empty() => (Some(local), read),
        _ => return Err(unsupported()),
    };
    let field = match read {
        Stmt::Expr(Expr::Field(field), None) => field,
        Stmt::Expr(Expr::Return(ret), Some(_)) if ret.attrs.is_empty() => {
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
    let base = base.path.get_ident().ok_or_else(unsupported)?;
    let Some(local) = alias else { return Ok((base, None, field_name)); };
    let syn::Pat::Ident(binding) = &local.pat else { return Err(unsupported()); };
    if &binding.ident != base || binding.mutability.is_some() || binding.by_ref.is_some()
        || binding.subpat.is_some() || !binding.attrs.is_empty() || base.to_string().starts_with("r#")
    {
        return Err(unsupported());
    }
    let init = local.init.as_ref().filter(|init| init.diverge.is_none()).ok_or_else(unsupported)?;
    let Expr::Path(path) = init.expr.as_ref() else { return Err(unsupported()); };
    let parameter = path.path.get_ident().filter(|parameter| *parameter != base
        && path.qself.is_none() && path.attrs.is_empty()).ok_or_else(unsupported)?;
    Ok((parameter, Some(base), field_name))
}

pub(super) fn body(syntax: &Block, reference: &RecordFieldType) -> Result<ScalarBody> {
    crate::check_hash(&reference.type_hash)?;
    let (input, alias, field) = member(syntax)?;
    let name = input.to_string();
    let record = BodyType::Record(reference.type_hash.clone());
    let result = BodyType::Scalar(reference.result);
    let mut statements = Vec::new();
    if let Some(alias) = alias {
        statements.push(AuthoredStatement::Let {
            name: alias.to_string(),
            ty: record.clone(),
            initializer: AuthoredExpression::Name(name.clone()),
        });
    }
    statements.push(AuthoredStatement::Return(AuthoredExpression::FieldAccess {
        base: Box::new(AuthoredExpression::Name(alias.unwrap_or(input).to_string())),
        field: field.to_string(),
        ty: result.clone(),
    }));
    ScalarBody::normalize(
        &[(name, record)], result, &statements,
    )
}
