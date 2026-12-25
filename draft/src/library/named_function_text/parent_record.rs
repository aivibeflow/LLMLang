//! Explicit nested parent initializers with ordered, independently pinned subobjects.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{invalid, structure::source_record_pin, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use syn::{Expr, Stmt};

pub const KIND: &str = "parent_record";
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Initializer {
    Record {
        struct_impl_hash: String,
        members: Vec<(String, Initializer)>,
    },
    I64(i64),
}

impl Initializer {
    pub(super) fn parse(expr: &Expr) -> Result<Self> {
        let bad = || invalid("expected explicit parent record or I64 initializer");
        match expr {
            Expr::Struct(s)
                if s.attrs.is_empty()
                    && s.qself.is_none()
                    && s.rest.is_none()
                    && s.dot2_token.is_none() =>
            {
                let id = s.path.get_ident().ok_or_else(bad)?.to_string();
                let pin = source_record_pin(&id).ok_or_else(bad)?;
                let mut members = Vec::new();
                for field in &s.fields {
                    let syn::Member::Named(name) = &field.member else {
                        return Err(bad());
                    };
                    if !field.attrs.is_empty() || field.colon_token.is_none() {
                        return Err(bad());
                    }
                    members.push((name.to_string(), Self::parse(&field.expr)?));
                }
                Ok(Self::Record {
                    struct_impl_hash: pin.into(),
                    members,
                })
            }
            _ => {
                let (negative, x) = match expr {
                    Expr::Unary(u) if matches!(u.op, syn::UnOp::Neg(_)) && u.attrs.is_empty() => {
                        (true, &*u.expr)
                    }
                    _ => (false, expr),
                };
                let Expr::Lit(l) = x else { return Err(bad()) };
                let syn::Lit::Int(i) = &l.lit else {
                    return Err(bad());
                };
                if !l.attrs.is_empty() || i.suffix() != "i64" {
                    return Err(bad());
                }
                let n = i128::from(i.base10_parse::<u64>().map_err(|_| bad())?);
                Ok(Self::I64(
                    i64::try_from(if negative { -n } else { n }).map_err(|_| bad())?,
                ))
            }
        }
    }
    fn validate(&self) -> Result<()> {
        if let Self::Record {
            struct_impl_hash,
            members,
        } = self
        {
            crate::check_hash(struct_impl_hash)?;
            let mut seen = BTreeSet::new();
            for (name, node) in members {
                if !seen.insert(name) || syn::parse_str::<syn::Ident>(name).is_err() {
                    return Err(invalid("invalid or duplicate parent initializer"));
                }
                node.validate()?;
            }
        }
        Ok(())
    }
    pub fn ast(&self, ty: &str) -> Result<Value> {
        crate::check_hash(ty)?;
        self.validate()?;
        if !matches!(self,Self::Record{members,..} if members.iter().any(|(_,v)|matches!(v, Self::Record{..})))
        {
            return Err(invalid("missing parent initializer"));
        }
        Ok(json!({"encoding_version":1,"body":{"kind":KIND,"type_hash":ty,"initializer":self}}))
    }
}
pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    let node: Initializer = serde_json::from_value(ast["body"]["initializer"].clone())?;
    node.ast(
        ast["body"]["type_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing parent layout type"))?,
    )
}

pub fn project(sig: &Value, source: &str, ty: &str) -> Result<(NamedFunctionText, Initializer)> {
    let syntax = compound::parse(source)?;
    let [Stmt::Expr(e, None)] = syntax.stmts.as_slice() else {
        return Err(invalid("expected one complete parent record initializer"));
    };
    let node = Initializer::parse(e)?;
    let Initializer::Record {
        struct_impl_hash, ..
    } = &node
    else {
        return Err(invalid("missing parent record result"));
    };
    if sig["parameters"] != json!([])
        || sig["result"] != json!({"struct_impl_hash":struct_impl_hash})
        || sig.get("callable_kind").is_some()
        || sig.get("type_parameters").is_some()
        || sig["safety"] == "unsafe"
    {
        return Err(invalid("wrong parent record constructor prototype"));
    }
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text: compound::render(&syntax)?,
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: Vec::new(),
        scalar_signature: Some(crate::function_signature_text(sig)?),
        scalar_references: Vec::new(),
        record_field_type: None,
        record_constructor_type_hash: Some(ty.into()),
    };
    Ok((named, node))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(ty) = named.record_constructor_type_hash.as_deref() else {
        return Ok(None);
    };
    let syntax = compound::parse(&named.text)?;
    if !matches!(syntax.stmts.as_slice(), [Stmt::Expr(Expr::Struct(root),None)] if root.fields.iter().any(|field|matches!(field.expr,Expr::Struct(_))))
    {
        return Ok(None);
    }
    let sig = crate::signature::decode_signature(
        named
            .scalar_signature
            .as_deref()
            .ok_or_else(|| invalid("missing parent signature"))?,
    )?;
    let (expected, node) = project(&sig, &named.text, ty)?;
    if &expected != named {
        return Err(invalid("parent initializer replay mismatch"));
    }
    node.ast(ty).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn parent_occurrences_preserve_names_order_and_revisions() -> Result<()> {
        let root = "a".repeat(64);
        let child = "b".repeat(64);
        let ty = "c".repeat(64);
        let sig = json!({"parameters":[],"result":{"struct_impl_hash":root}});
        let source=format!("{{ Record_{root} {{ left: Record_{child} {{ x: -1i64 }}, right: Record_{child} {{ x: 0i64 }} }} }}");
        let (named, node) = project(&sig, &source, &ty)?;
        let ast = node.ast(&ty)?;
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let mut swapped = ast.clone();
        let members = &mut swapped["body"]["initializer"]["record"]["members"];
        members.as_array_mut().unwrap().swap(0, 1);
        assert_ne!(encode_body(&swapped)?, encode_body(&ast)?);
        for (path, value) in [
            ("/body/initializer/record/members/1/0", json!("left")),
            (
                "/body/initializer/record/members/1/1/record/struct_impl_hash",
                json!("stale"),
            ),
            ("/body/type_hash", json!("stale")),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = value;
            assert!(encode_body(&forged).is_err());
        }
        Ok(())
    }
}
