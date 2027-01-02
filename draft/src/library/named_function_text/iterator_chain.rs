//! A single event from the existing shared cursor, consumed in its Some arm.
use super::{compound, sum_call::sequence_element, NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::DirectCall, invalid, Result};
use serde_json::{json, Value};
use syn::{Expr, Pat, Stmt};

pub const KIND: &str = "scoped_iterator_event";

pub fn element(sig: &Value) -> Option<&str> {
    let [source, item] = sig["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let t = source["type"]
        .as_str()?
        .strip_prefix("Sequence<")?
        .strip_suffix('>')?;
    let t = sequence_element(t)?;
    (item["type"] == format!("Option<{t}>")
        && sig["result"] == item["type"]
        && ["safety", "type_parameters", "callable_kind"]
            .iter()
            .all(|k| sig.get(k).is_none()))
    .then_some(t)
}

pub fn body(t: &str, calls: &[DirectCall; 3]) -> Result<Value> {
    if sequence_element(t).is_none() {
        return Err(invalid("unsupported shared cursor element"));
    }
    for edge in calls {
        edge.validate()?;
    }
    Ok(json!({"encoding_version":1,"body":{
        "kind":KIND,"element":t,"parameters":[format!("Sequence<{t}>"),format!("Option<{t}>")],
        "result":format!("Option<{t}>"),"calls":calls,
        "type_arguments":[t,format!("Shared<{t}>"),t],
        "cursor":{"shared_source":0,"binding":2},
        "event":{"exclusive_cursor":2,"pulls":1},
        "some":{"shared_binding":3,"source":0,"arguments":[3,1]},
        "none":{"move":1}
    }}))
}

pub fn decode(ast: &Value) -> Result<[DirectCall; 3]> {
    let calls = serde_json::from_value(ast["body"]["calls"].clone())?;
    if body(ast["body"]["element"].as_str().unwrap_or_default(), &calls)? != *ast {
        return Err(invalid(
            "changed cursor scope, source or explicit application",
        ));
    }
    Ok(calls)
}

fn pin(expr: &Expr) -> Result<DirectCall> {
    let bad = || invalid("expected a direct iterator application");
    let Expr::Call(call) = expr else {
        return Err(bad());
    };
    let literal = |i| match call.args.iter().nth(i) {
        Some(Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(s),
            ..
        })) => Ok(s.value()),
        _ => Err(bad()),
    };
    Ok(DirectCall {
        impl_hash: literal(0)?,
        required_contract_hash: literal(1)?,
    })
}

/// Closed call bodies retain the role signature in their wire format.
/// Only formal spellings may change in the corresponding named signature.
pub(crate) fn same_roles(sig: &Value, header: &str) -> bool {
    let Ok(mut expected) = crate::signature::decode_signature(header) else {
        return false;
    };
    let (Some(roles), Some(params)) = (
        expected["parameters"].as_array_mut(),
        sig["parameters"].as_array(),
    ) else {
        return false;
    };
    for (param, actual) in roles.iter_mut().zip(params) {
        param["name"] = actual["name"].clone();
    }
    expected == *sig && crate::function_signature_text(sig).is_ok()
}

/// A terminal return transfers the same value as an implicit tail.
/// Keep the tail spelling for stored rows, without changing earlier exits.
pub(crate) fn normalize_tail(block: &mut syn::Block) -> Result<()> {
    if let Some(Stmt::Expr(expr, semi)) = block.stmts.last_mut() {
        let Expr::Return(ret) = expr else {
            return Ok(());
        };
        if !ret.attrs.is_empty() {
            return Err(invalid("attributes on a terminal return"));
        }
        let result = ret
            .expr
            .take()
            .ok_or_else(|| invalid("missing call result"))?;
        *expr = *result;
        *semi = None;
    }
    Ok(())
}

/// Dispatch only a scoped pull expression. Other sum callers may have
/// the same types and must keep their own resolution and wire identity.
pub fn candidate(sig: &Value, source: &str) -> bool {
    element(sig).is_some() && source.len() <= 4096
        && compound::parse_ungrouped(source).is_ok_and(|block| {
            matches!(block.stmts.as_slice(),
                [Stmt::Local(_), Stmt::Expr(Expr::Match(m), None)] if matches!(&*m.expr, Expr::Call(_)))
        })
}

fn bad() -> crate::Error {
    invalid("expected a scoped iterator, one exclusive event and a nonescaping shared consumer")
}

/// Resolve caller slots in declaration order before checking their use sites.
pub(super) fn formals(sig: &Value) -> Result<Vec<syn::Ident>> {
    let bad = || invalid("invalid or shadowed direct call parameter");
    let mut inputs = Vec::new();
    for param in sig["parameters"].as_array().ok_or_else(bad)? {
        let name = param["name"].as_str().ok_or_else(bad)?;
        let id = crate::canonical_ast::lexical::binding_ident(name).ok_or_else(bad)?;
        if name == "call" || name.starts_with("llmlang_source_") || inputs.contains(&id) {
            return Err(bad());
        }
        inputs.push(id);
    }
    Ok(inputs)
}

pub(super) fn binding(pat: &Pat, mutable: bool) -> Result<&syn::Ident> {
    let Pat::Ident(id) = pat else {
        return Err(bad());
    };
    if !id.attrs.is_empty()
        || id.by_ref.is_some()
        || id.subpat.is_some()
        || id.mutability.is_some() != mutable
    {
        return Err(bad());
    }
    Ok(&id.ident)
}

pub(crate) fn reads(expr: &Expr, name: &syn::Ident) -> bool {
    matches!(expr, Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none()
        && path.path.get_ident() == Some(name))
}

/// Read the type argument and each lexical operand separately from the
/// two evidence pins. Provider signatures are checked by the graph resolver.
pub(super) fn application(expr: &Expr, types: &[&str], args: &[&syn::Ident]) -> Result<DirectCall> {
    let (edge, operands) = operands(expr, types)?;
    if operands.len() != args.len()
        || !operands
            .iter()
            .zip(args)
            .all(|(arg, name)| reads(arg, name))
    {
        return Err(bad());
    }
    Ok(edge)
}

pub(super) fn operands<'a>(
    expr: &'a Expr,
    expected: &[&str],
) -> Result<(DirectCall, Vec<&'a Expr>)> {
    let bad = || invalid("expected an explicit typed direct iterator call");
    let Expr::Call(call) = expr else {
        return Err(bad());
    };
    let Expr::Path(path) = &*call.func else {
        return Err(bad());
    };
    if !call.attrs.is_empty()
        || !path.attrs.is_empty()
        || path.qself.is_some()
        || path.path.leading_colon.is_some()
        || path.path.segments.len() != 1
        || path.path.segments[0].ident != "call"
    {
        return Err(bad());
    }
    let syn::PathArguments::AngleBracketed(types) = &path.path.segments[0].arguments else {
        return Err(bad());
    };
    if types.colon2_token.is_none() || types.args.len() != expected.len() {
        return Err(bad());
    }
    for (arg, ty) in types.args.iter().zip(expected) {
        let syn::GenericArgument::Type(syn::Type::Path(actual)) = arg else {
            return Err(bad());
        };
        if actual.qself.is_some() || compound::name(&actual.path)? != *ty {
            return Err(bad());
        }
    }
    Ok((pin(expr)?, call.args.iter().skip(2).collect()))
}

/// Identify the two disjoint constructors and the single moved payload.
/// Guards and subpatterns would change exhaustiveness or evaluation.
pub(crate) fn option_arms(m: &mut syn::ExprMatch) -> Result<(&syn::Ident, &Expr, &Expr)> {
    if !m.attrs.is_empty() {
        return Err(bad());
    }
    if m.arms.len() != 2
        || m.arms
            .iter()
            .any(|a| a.guard.is_some() || !a.attrs.is_empty())
    {
        return Err(bad());
    }
    // Disjoint unguarded constructors have no observable ordering.
    if matches!(&m.arms[0].pat, Pat::Ident(_)) {
        m.arms.swap(0, 1);
    }
    let [some, none] = m.arms.as_slice() else {
        return Err(bad());
    };
    let Pat::TupleStruct(pat) = &some.pat else {
        return Err(bad());
    };
    if !pat.attrs.is_empty()
        || pat.qself.is_some()
        || !pat.path.is_ident("Some")
        || pat.elems.len() != 1
        || binding(&none.pat, false)? != "None"
    {
        return Err(bad());
    }
    let view = binding(&pat.elems[0], false)?;
    if !crate::canonical_ast::lexical::local_binding(view) {
        return Err(bad());
    }
    Ok((view, &some.body, &none.body))
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let t = element(sig).ok_or_else(bad)?;
    if source.len() > 4096 {
        return Err(bad());
    }
    let mut block = compound::parse_ungrouped(source)?;
    let [Stmt::Local(local), Stmt::Expr(Expr::Match(m), None)] = block.stmts.as_mut_slice() else {
        return Err(bad());
    };
    let init = local
        .init
        .as_ref()
        .filter(|i| i.diverge.is_none())
        .ok_or_else(bad)?;
    let cursor = binding(&local.pat, true)?;
    let pull = application(&m.expr, &[&format!("Shared<{t}>")], &[cursor])?;
    let (view, present, absent) = option_arms(m)?;
    let formal = |i: usize| {
        sig["parameters"][i]["name"]
            .as_str()
            .and_then(crate::canonical_ast::lexical::binding_ident)
            .ok_or_else(bad)
    };
    let input = formal(0)?;
    let item = formal(1)?;
    for name in [cursor, view] {
        super::parametric_sum::name(&name.to_string())?;
    }
    for name in [&input, &item, cursor, view] {
        if matches!(
            name.to_string().as_str(),
            "Shared" | "call" | "self" | "Self"
        ) || name.to_string().starts_with("llmlang_source_")
        {
            return Err(bad());
        }
    }
    // The source is used before either local exists. The owner must be
    // live under its original name in both arms, including after the pull.
    if input == item || cursor == &item || view == &item || !reads(absent, &item) {
        return Err(bad());
    }
    let calls = [
        application(&init.expr, &[t], &[&input])?,
        pull,
        application(present, &[t], &[view, &item])?,
    ];
    let ast = body(t, &calls)?;
    let text = compound::expanded_tail(&block)?;
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            scalar_signature: Some(crate::function_signature_text(sig)?),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        ast,
    ))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(header) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.contains("Sequence<") && s.contains("Option<"))
    else {
        return Ok(None);
    };
    let Ok(signature) = crate::signature::decode_signature(header) else {
        return Ok(None);
    };
    if !candidate(&signature, &named.text) {
        return Ok(None);
    }
    let (expected, ast) = project(&signature, &named.text)?;
    if expected != *named {
        return Err(invalid("changed iterator caller source"));
    }
    Ok(Some(ast))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};
    #[test]
    fn names_do_not_change_the_source_but_the_exact_pins_and_lifetime_do() {
        let prototype = "(source: Sequence<U8>, item: Option<U8>) -> Option<U8>";
        let sig = crate::signature::decode_signature(prototype).unwrap();
        let pair = |digit: &str| format!("{:?}, {:?}", digit.repeat(64), "f".repeat(64));
        let source=format!("{{ let mut cursor=(call::<U8>({},source)); match (call::<Shared<U8>>({},cursor)) {{ Some((view))=>call::<U8>({},view,item),None=>item, }} }}",pair("a"),pair("b"),pair("c"));
        let (named, tree) = project(&sig, &source).unwrap();
        let reversed = source
            .replace("Some((view))", "None=>item, Some((view))")
            .replace(",None=>item,", ",");
        assert_eq!(
            project(&sig, &reversed).unwrap(),
            (named.clone(), tree.clone())
        );
        for wrong in [
            reversed.replace("None=>item", "None=>cursor"),
            reversed.replace("None=>item", "Some(item)=>item"),
            reversed.replace("Some((view))", "Some((view)) if false"),
            reversed.replace("call::<U8>", "other::<U8>"),
            reversed.replace("let mut", "let"),
            reversed.replace("cursor)", "item)"),
        ] {
            assert_ne!(wrong, reversed);
            assert!(project(&sig, &wrong).is_err());
        }
        assert_eq!(replay(&named).unwrap().unwrap(), tree);
        assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
        for leaf in ["Bool", "I64", "ByteVec"] {
            let sig = crate::signature::decode_signature(&prototype.replace("U8", leaf)).unwrap();
            let text = source.replace("U8", leaf);
            let (named, event) = project(&sig, &text).unwrap();
            assert_eq!(replay(&named).unwrap().unwrap(), event);
            assert_eq!(
                event["body"]["type_arguments"],
                json!([leaf, format!("Shared<{leaf}>"), leaf])
            );
            assert!(project(&sig, &text.replace("view,item", "view,Some(*view)")).is_err());
        }
        assert!(body("USize", &decode(&tree).unwrap()).is_err());
        let (renamed, same) = project(
            &sig,
            &source.replace("cursor", "source").replace("view", "source"),
        )
        .unwrap();
        assert_ne!(renamed, named);
        assert_eq!(same, tree);
        assert!(project(&sig, &source.replace("view", "item")).is_err());
        assert_ne!(
            project(&sig, &source.replace(&pair("c"), &pair("d")))
                .unwrap()
                .1,
            tree
        );
        for (part, key, wrong) in [
            ("cursor", "shared_source", json!(1)),
            ("some", "source", json!(2)),
            ("event", "pulls", json!(2)),
            ("none", "move", json!(3)),
            ("some", "arguments", json!([1, 3])),
        ] {
            let mut changed = tree.clone();
            changed["body"][part][key] = wrong;
            assert!(encode_body(&changed).is_err());
        }
    }
}
