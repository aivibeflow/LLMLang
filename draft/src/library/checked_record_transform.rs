//! Pure record reconstruction. The only operands are projections of argument zero.
//! Field order and exact field types are checked against the selected declaration.
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{Expr, Member};

pub fn covers(ast: &Value) -> bool {
    ast["body"]["kind"] == "record_callback_transform"
}

pub fn fields(ast: &Value) -> Result<Vec<(String, String)>> {
    let fields: Vec<(String, String)> = serde_json::from_value(ast["body"]["fields"].clone())?;
    if fields.is_empty()
        || fields.iter().any(|(a, b)| {
            [a, b]
                .iter()
                .any(|name| syn::parse_str::<syn::Ident>(name).is_err() || name.starts_with("r#"))
        })
    {
        return Err(invalid("expected named record projections"));
    }
    Ok(fields)
}

fn body(fields: &[(String, String)]) -> Value {
    json!({"encoding_version":crate::canonical_ast::AST_ENCODING_VERSION,
        "body":{"kind":"record_callback_transform","parameter":0,"fields":fields}})
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    Ok(body(&fields(ast)?))
}

pub fn project(typed: &Value, expr: &Expr) -> Result<Option<(String, Value)>> {
    let Some(record) = crate::checked_callback::record_operand(typed) else {
        return Ok(None);
    };
    let Expr::Struct(lit) = expr else {
        return Ok(None);
    };
    let mut pairs = Vec::new();
    let input = typed["parameters"][0]["name"]
        .as_str()
        .ok_or_else(|| invalid("missing record input"))?;
    let mut shown = Vec::new();
    for field in &lit.fields {
        let (Member::Named(out), Expr::Field(source)) = (&field.member, &field.expr) else {
            return Err(invalid("expected record field projection"));
        };
        let Member::Named(from) = &source.member else {
            return Err(invalid("expected named field"));
        };
        pairs.push((out.to_string(), from.to_string()));
        shown.push(format!("{out}: {input}.{from}"));
    }
    let text = format!("Record_{record} {{ {} }}", shown.join(", "));
    if syn::parse_str::<Expr>(&text)
        .map_err(|_| invalid("invalid record projection"))?
        .to_token_stream()
        .to_string()
        != expr.to_token_stream().to_string()
    {
        return Err(invalid(
            "record transformation must use the exact record and sole owned argument",
        ));
    }
    Ok(Some((text, body(&pairs))))
}

pub(crate) fn validate(tables: &crate::Tables, record: &str, ast: &Value) -> Result<()> {
    let d: crate::structure::Declaration =
        serde_json::from_value(tables["structures"][record]["canonical_declaration"].clone())?;
    let assignments = fields(ast)?;
    if !d.parents.is_empty()
        || d.contract_hash.is_some()
        || d.variants.is_some()
        || d.fields.len() != assignments.len()
        || d.fields
            .iter()
            .zip(assignments)
            .any(|(dest, (name, source))| {
                dest.name != name
                    || !d
                        .fields
                        .iter()
                        .any(|f| f.name == source && f.kind == dest.kind)
            })
    {
        return Err(invalid("record transformation requires complete ordered type-preserving projections of plain fields"));
    }
    Ok(())
}
