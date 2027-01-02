//! Pure reconstruction of an owned record. A nested constructor projects
//! from the corresponding subobject of the same sole argument.
use crate::{
    invalid,
    structure::{Declaration, MemberType},
    Result,
};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{Expr, Member};

pub fn covers(ast: &Value) -> bool {
    ast["body"]["kind"] == "record_callback_transform"
}

// Keep original whole-field copies byte-for-byte unchanged.
#[derive(Serialize, Deserialize, Debug)]
#[serde(untagged, deny_unknown_fields)]
pub enum Projection {
    Copy(String),
    Rebuild {
        record: String,
        fields: Vec<(String, String)>,
    },
}

fn name(s: &str) -> bool {
    syn::parse_str::<syn::Ident>(s).is_ok() && !s.starts_with("r#")
}

pub fn fields(ast: &Value) -> Result<Vec<(String, Projection)>> {
    let fields: Vec<(String, Projection)> = serde_json::from_value(ast["body"]["fields"].clone())?;
    if fields.is_empty()
        || fields.iter().any(|(dest, src)| {
            !name(dest)
                || match src {
                    Projection::Copy(from) => !name(from),
                    Projection::Rebuild { record, fields } => {
                        crate::check_hash(record).is_err()
                            || fields.is_empty()
                            || fields.iter().any(|(a, b)| !name(a) || !name(b))
                    }
                }
        })
    {
        return Err(invalid("expected named record projections"));
    }
    Ok(fields)
}

fn body(fields: &[(String, Projection)]) -> Value {
    json!({"encoding_version":crate::canonical_ast::AST_ENCODING_VERSION,
        "body":{"kind":"record_callback_transform","parameter":0,"fields":fields}})
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    Ok(body(&fields(ast)?))
}

fn member(m: &Member) -> Result<String> {
    let Member::Named(n) = m else {
        return Err(invalid("expected named field"));
    };
    Ok(n.to_string())
}

fn from(expr: &Expr) -> Result<String> {
    let Expr::Field(f) = expr else {
        return Err(invalid("expected field projection"));
    };
    member(&f.member)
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
        let out = member(&field.member)?;
        if let Expr::Struct(inner) = &field.expr {
            let pin = inner
                .path
                .get_ident()
                .and_then(|id| id.to_string().strip_prefix("Record_").map(str::to_owned))
                .ok_or_else(|| invalid("expected exact nested record"))?;
            crate::check_hash(&pin)?;
            let mut fields = Vec::new();
            let mut parts = Vec::new();
            for f in &inner.fields {
                let (key, src) = (member(&f.member)?, from(&f.expr)?);
                parts.push(format!("{key}: {input}.{out}.{src}"));
                fields.push((key, src));
            }
            shown.push(format!("{out}: Record_{pin} {{ {} }}", parts.join(", ")));
            pairs.push((
                out,
                Projection::Rebuild {
                    record: pin,
                    fields,
                },
            ));
        } else {
            let src = from(&field.expr)?;
            shown.push(format!("{out}: {input}.{src}"));
            pairs.push((out, Projection::Copy(src)));
        }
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

fn declaration(tables: &crate::Tables, record: &str) -> Result<Declaration> {
    let d: Declaration = serde_json::from_value(
        tables["structures"]
            .get(record)
            .ok_or_else(|| invalid("unknown constructor record"))?["canonical_declaration"]
            .clone(),
    )?;
    if !d.parents.is_empty()
        || d.contract_hash.is_some()
        || d.variants.is_some()
        || d.resource.is_some()
        || d.cleanup.is_some()
        || d.copy_policy != crate::structure::CopyPolicy::Copyable
    {
        return Err(invalid(
            "expected plain copyable record without state or cleanup",
        ));
    }
    Ok(d)
}

pub fn validate(tables: &crate::Tables, record: &str, ast: &Value) -> Result<()> {
    let d = declaration(tables, record)?;
    let assignments = fields(ast)?;
    let fail = || {
        invalid("record transformation requires complete ordered type-preserving projections of plain fields")
    };
    if d.fields.len() != assignments.len() || body(&assignments) != *ast {
        return Err(fail());
    }
    for (dest, (key, projection)) in d.fields.iter().zip(assignments) {
        if dest.name != key {
            return Err(fail());
        }
        match projection {
            Projection::Copy(src)
                if d.fields
                    .iter()
                    .any(|f| f.name == src && f.kind == dest.kind) =>
            {
                ()
            }
            Projection::Rebuild { record, fields } if matches!(&dest.kind,MemberType::Structure{struct_impl_hash} if *struct_impl_hash==record) =>
            {
                let inner = declaration(tables, &record)?;
                if inner.fields.len() != fields.len()
                    || inner.fields.iter().zip(fields).any(|(f, (name, src))| {
                        name != f.name
                            || !inner
                                .fields
                                .iter()
                                .any(|v| v.name == src && v.kind == f.kind)
                    })
                {
                    return Err(fail());
                }
            }
            _ => return Err(fail()),
        }
    }
    Ok(())
}
