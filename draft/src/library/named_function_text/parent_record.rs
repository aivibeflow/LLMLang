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
    Fallible {
        complete: Box<Initializer>,
        initialized: usize,
        error: i32,
    },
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
        if matches!(self, Self::Fallible { .. }) {
            return Err(invalid("nested failure point"));
        }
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
        if let Self::Fallible {
            complete,
            initialized,
            error,
        } = self
        {
            let Self::Record { members, .. } = complete.as_ref() else {
                return Err(invalid("expected complete record"));
            };
            if *error < 0
                || *initialized
                    > members
                        .iter()
                        .take_while(|(_, v)| matches!(v, Self::Record { .. }))
                        .count()
            {
                return Err(invalid("invalid initialized prefix"));
            }
            complete.ast(ty)?;
            return Ok(
                json!({"encoding_version":1,"body":{"kind":KIND,"type_hash":ty,"initializer":self}}),
            );
        }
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

// A guarded early return between complete parent initializations. Locals
// are linear and can only occur once, in prefix order in the success literal.
fn guarded(sig: &Value, syntax: &syn::Block) -> Result<Initializer> {
    let bad = || {
        invalid("expected a linear initialized parent prefix, Bool guard and Result constructor")
    };
    let [param] = sig["parameters"].as_array().ok_or_else(bad)?.as_slice() else {
        return Err(bad());
    };
    let flag = param["name"].as_str().ok_or_else(bad)?;
    if param["type"] != "Bool" || matches!(flag, "Ok" | "Err" | "self") {
        return Err(bad());
    }
    let [locals @ .., Stmt::Expr(Expr::If(branch), None), Stmt::Expr(Expr::Call(ok), None)] =
        syntax.stmts.as_slice()
    else {
        return Err(bad());
    };
    let named = |e: &Expr, n: &str| matches!(e,Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident(n));
    let [Stmt::Expr(Expr::Return(ret), Some(_))] = branch.then_branch.stmts.as_slice() else {
        return Err(bad());
    };
    let Some(Expr::Call(err)) = ret.expr.as_deref() else {
        return Err(bad());
    };
    if !branch.attrs.is_empty()
        || branch.else_branch.is_some()
        || !named(&branch.cond, flag)
        || !ret.attrs.is_empty()
        || !ok.attrs.is_empty()
        || !err.attrs.is_empty()
        || !named(&ok.func, "Ok")
        || !named(&err.func, "Err")
        || ok.args.len() != 1
        || err.args.len() != 1
    {
        return Err(bad());
    }
    let Expr::Lit(lit) = &err.args[0] else {
        return Err(bad());
    };
    let syn::Lit::Int(code) = &lit.lit else {
        return Err(bad());
    };
    if !lit.attrs.is_empty() || code.suffix() != "i32" {
        return Err(bad());
    }
    let mut root = ok.args[0].clone();
    let Expr::Struct(record) = &mut root else {
        return Err(bad());
    };
    if locals.len() > record.fields.len() {
        return Err(bad());
    }
    let mut names = BTreeSet::from([flag.to_string(), "Ok".into(), "Err".into()]);
    for (stmt, field) in locals.iter().zip(&mut record.fields) {
        let Stmt::Local(l) = stmt else {
            return Err(bad());
        };
        let syn::Pat::Ident(id) = &l.pat else {
            return Err(bad());
        };
        let init = l.init.as_ref().ok_or_else(bad)?;
        let name = id.ident.to_string();
        if !l.attrs.is_empty()
            || !id.attrs.is_empty()
            || id.mutability.is_some()
            || id.by_ref.is_some()
            || id.subpat.is_some()
            || init.diverge.is_some()
            || !matches!(*init.expr, Expr::Struct(_))
            || !names.insert(name.clone())
            || !named(&field.expr, &name)
        {
            return Err(bad());
        }
        field.expr = (*init.expr).clone();
    }
    let complete = Initializer::parse(&root)?;
    let Initializer::Record {
        struct_impl_hash, ..
    } = &complete
    else {
        return Err(bad());
    };
    if sig["result"] != json!({"result":[{"struct_impl_hash":struct_impl_hash},"I32"]}) {
        return Err(bad());
    }
    Ok(Initializer::Fallible {
        complete: Box::new(complete),
        initialized: locals.len(),
        error: code.base10_parse().map_err(|_| bad())?,
    })
}

pub fn project(sig: &Value, source: &str, ty: &str) -> Result<(NamedFunctionText, Initializer)> {
    let syntax = compound::parse(source)?;
    let node = if sig["result"]["result"].is_array() {
        guarded(sig, &syntax)?
    } else {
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
        {
            return Err(invalid("wrong parent record constructor prototype"));
        }
        node
    };
    if sig.get("callable_kind").is_some()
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
    if !matches!(syntax.stmts.last(),Some(Stmt::Expr(Expr::Call(c),None)) if matches!(&*c.func,Expr::Path(p) if p.path.is_ident("Ok")))
        && !matches!(syntax.stmts.as_slice(), [Stmt::Expr(Expr::Struct(root),None)] if root.fields.iter().any(|field|matches!(field.expr,Expr::Struct(_))))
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

    #[test]
    fn guarded_initializer_tracks_prefix_and_linear_moves() -> Result<()> {
        let root = "a".repeat(64);
        let child = "b".repeat(64);
        let ty = "c".repeat(64);
        let sig = json!({"parameters":[{"name":"fail","type":"Bool"}],"result":{"result":[{"struct_impl_hash":root},"I32"]}});
        let source=format!("{{ let old = Record_{child} {{ x: 3i64 }}; if fail {{ return Err(2i32); }} Ok(Record_{root} {{ first: old, second: Record_{child} {{ x: 9i64 }} }}) }}");
        let (text, node) = project(&sig, &source, &ty)?;
        let ast = node.ast(&ty)?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(text.project(&"d".repeat(64))?, ast);
        let renamed = source.replace("old", "tmp");
        assert_eq!(project(&sig, &renamed, &ty)?.1.ast(&ty)?, ast);
        let mut changed = ast.clone();
        changed["body"]["initializer"]["fallible"]["initialized"] = json!(3);
        assert!(encode_body(&changed).is_err());
        let reused = source.replace(&format!("Record_{child} {{ x: 9i64 }}"), "old");
        assert!(project(&sig, &reused, &ty).is_err());
        Ok(())
    }
}
