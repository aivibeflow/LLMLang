//! A complete input is consumed at one explicit initializer position.
//! The selected layout and cleanup operations determine guard eligibility.
use super::*;

pub(super) fn slot(e: &Expr, owners: &[Value]) -> Option<usize> {
    let Expr::Path(p) = e else { return None };
    if !p.attrs.is_empty() || p.qself.is_some() {
        return None;
    }
    let name = p.path.get_ident()?.to_string();
    owners.iter().position(|p| p["name"] == name)
}

fn direct(block: &syn::Block) -> Option<&Expr> {
    match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(r), Some(_))] if r.attrs.is_empty() => r.expr.as_deref(),
        [Stmt::Expr(e, None)] => Some(e),
        _ => None,
    }
}
fn has_move(block: &syn::Block, args: &[Value]) -> bool {
    matches!(direct(block),Some(Expr::Struct(s)) if s.fields.iter().any(|f| slot(&f.expr,args).is_some()))
}
pub(super) fn candidate(named: &NamedFunctionText, block: &syn::Block) -> bool {
    let Some(Expr::Struct(_)) = direct(block) else {
        return false;
    };
    named
        .scalar_signature
        .as_deref()
        .and_then(|s| crate::signature::decode_signature(s).ok())
        .is_some_and(|sig| {
            sig["parameters"][0]["type"]["struct_impl_hash"].is_string()
                && sig["parameters"]
                    .as_array()
                    .is_some_and(|a| has_move(block, a))
        })
}
fn bad() -> crate::Error {
    invalid("expected each owned parameter exactly once in a complete record initializer")
}
pub(super) fn project(sig: &Value, block: &syn::Block) -> Result<Option<Initializer>> {
    let args = sig["parameters"].as_array().ok_or_else(bad)?;
    let fallible = sig["result"]["result"].is_array();
    if !sig["parameters"][0]["type"]["struct_impl_hash"].is_string()
        || (!fallible && !has_move(block, args))
    {
        return Ok(None);
    }
    let inputs = &args[..args.len() - usize::from(fallible)];
    let mut seen = BTreeSet::new();
    let owners = inputs
        .iter()
        .map(|p| {
            let pin = p["type"]["struct_impl_hash"].as_str().ok_or_else(bad)?;
            let name = p["name"].as_str().ok_or_else(bad)?;
            if p["type"] != json!({"struct_impl_hash":pin})
                || !seen.insert(name)
                || matches!(name, "self" | "Ok" | "Err")
            {
                return Err(bad());
            }
            Ok(pin.to_string())
        })
        .collect::<Result<Vec<_>>>()?;
    let value = if fallible {
        guarded(sig, block, None, inputs)?
    } else {
        let node = Initializer::parse_members(direct(block).ok_or_else(bad)?, None, inputs)?;
        let Initializer::Record {
            struct_impl_hash, ..
        } = &node
        else {
            return Err(bad());
        };
        if sig["result"] != json!({"struct_impl_hash":struct_impl_hash}) {
            return Err(bad());
        }
        node
    };
    validate(&owners, &value)?;
    Ok(Some(Initializer::Assembly {
        owners,
        value: Box::new(value),
    }))
}

pub(super) fn validate(owners: &[String], node: &Initializer) -> Result<()> {
    let (complete, limit) = match node {
        Initializer::Fallible {
            complete,
            initialized,
            error,
        } if *error >= 0 => (complete.as_ref(), Some(*initialized)),
        _ => (node, None),
    };
    let Initializer::Record {
        struct_impl_hash,
        members,
    } = complete
    else {
        return Err(bad());
    };
    crate::check_hash(struct_impl_hash)?;
    if owners.is_empty() || limit.is_some_and(|n| n > members.len()) {
        return Err(bad());
    }
    for pin in owners {
        crate::check_hash(pin)?
    }
    let mut names = BTreeSet::new();
    let mut moved = BTreeSet::new();
    for (index, (name, member)) in members.iter().enumerate() {
        if !names.insert(name) || syn::parse_str::<syn::Ident>(name).is_err() {
            return Err(bad());
        }
        match member {
            Initializer::Input(i) => {
                if *i >= owners.len() || !moved.insert(*i) {
                    return Err(bad());
                }
            }
            Initializer::Record { .. } => member.validate(0)?,
            Initializer::Bool(_) | Initializer::I64(_) | Initializer::Pod(_)
                if !limit.is_some_and(|n| index < n) =>
            {
                ()
            }
            _ => return Err(bad()),
        }
    }
    if moved.len() != owners.len() {
        return Err(bad());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};
    #[test]
    fn assembly_preserves_moves_and_guard_scope() -> Result<()> {
        let root = "a".repeat(64);
        let part = "b".repeat(64);
        let ty = "c".repeat(64);
        let mut sig = json!({"parameters":[{"name":"a","type":{"struct_impl_hash":part}},{"name":"b","type":{"struct_impl_hash":part}}],"result":{"struct_impl_hash":root}});
        let source = format!("{{ Record_{root} {{ left: b, right: a }} }}");
        let (named, init) = super::super::project(&sig, &source, &ty)?;
        let ast = init.ast(&ty)?;
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let swap = source.replace("left: b, right: a", "left: a, right: b");
        assert_ne!(super::super::project(&sig, &swap, &ty)?.1.ast(&ty)?, ast);
        for bad in ["right: b", "right: &a", "right: a.base"] {
            assert!(super::super::project(&sig, &source.replace("right: a", bad), &ty).is_err());
        }
        let mut changed = ast.clone();
        changed["body"]["initializer"]["assembly"]["value"]["record"]["members"][1][1]["input"] =
            json!(1);
        assert!(encode_body(&changed).is_err());
        sig["parameters"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"fail","type":"Bool"}));
        sig["result"] = json!({"result":[{"struct_impl_hash":root},"I32"]});
        let src=format!("{{ let first = b; let next = a; if fail {{ return Err(2i32); }} Ok(Record_{root} {{ left: first, right: next }}) }}");
        let (named, node) = super::super::project(&sig, &src, &ty)?;
        let ast = node.ast(&ty)?;
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let early = src
            .replace("let next = a;", "")
            .replace("right: next", "right: a");
        let (named, node) = super::super::project(&sig, &early, &ty)?;
        let partial = node.ast(&ty)?;
        assert_ne!(partial, ast);
        assert_eq!(named.project(&"d".repeat(64))?, partial);
        assert_eq!(decode_body(&encode_body(&partial)?)?, partial);
        for bad in [
            early.replace("right: a", "right: b"),
            src.replace("next = a", "next = b"),
            src.replace("next", "a"),
        ] {
            assert!(super::super::project(&sig, &bad, &ty).is_err());
        }
        Ok(())
    }
}
