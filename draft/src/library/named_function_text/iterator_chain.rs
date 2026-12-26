//! A single event from the existing shared cursor, consumed in its Some arm.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::DirectCall, invalid, Result};
use quote::ToTokens;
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
    (matches!(t, "U8" | "I32")
        && item["type"] == format!("Option<{t}>")
        && sig["result"] == item["type"]
        && ["safety", "type_parameters", "callable_kind"]
            .iter()
            .all(|k| sig.get(k).is_none()))
    .then_some(t)
}

pub fn body(t: &str, calls: &[DirectCall; 3]) -> Result<Value> {
    if !matches!(t, "U8" | "I32") {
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

pub(super) fn pin(expr: &Expr) -> Result<DirectCall> {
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

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || {
        invalid("expected a scoped iterator, one exclusive event and a nonescaping shared consumer")
    };
    let t = element(sig).ok_or_else(bad)?;
    if source.len() > 4096 {
        return Err(bad());
    }
    let block = compound::parse(source)?;
    let [Stmt::Local(local), Stmt::Expr(Expr::Match(m), None)] = block.stmts.as_slice() else {
        return Err(bad());
    };
    let Pat::Ident(cursor) = &local.pat else {
        return Err(bad());
    };
    let [some, _] = m.arms.as_slice() else {
        return Err(bad());
    };
    let Pat::TupleStruct(pat) = &some.pat else {
        return Err(bad());
    };
    let Some(Pat::Ident(view)) = pat.elems.first() else {
        return Err(bad());
    };
    let cursor = cursor.ident.to_string();
    let view = view.ident.to_string();
    let input = sig["parameters"][0]["name"].as_str().ok_or_else(bad)?;
    let item = sig["parameters"][1]["name"].as_str().ok_or_else(bad)?;
    let mut names = std::collections::BTreeSet::new();
    for name in [input, item, &cursor, &view] {
        super::parametric_sum::name(name)?;
        if !names.insert(name)
            || name.starts_with("llmlang_source_")
            || matches!(name, "call" | "self" | "Shared")
        {
            return Err(bad());
        }
    }
    let calls = [
        pin(&local.init.as_ref().ok_or_else(bad)?.expr)?,
        pin(&m.expr)?,
        pin(&some.body)?,
    ];
    let ast = body(t, &calls)?;
    let pair = |p: &DirectCall| format!("{:?}, {:?}", p.impl_hash, p.required_contract_hash);
    let [iter, next, consume] = calls.each_ref().map(pair);
    // Compare the entire syntax, including argument order, explicit types,
    // mutable place, arm guards, exit values and the absence of other uses.
    let text=format!("{{\n    let mut {cursor} = call::<{t}>({iter}, {input});\n    match call::<Shared<{t}>>({next}, {cursor}) {{\n        Some({view}) => call::<{t}>({consume}, {view}, {item}),\n        None => {item},\n    }}\n}}");
    if compound::parse(&text)?.to_token_stream().to_string() != block.to_token_stream().to_string()
    {
        return Err(bad());
    }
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
    if !named.text.contains("call::<Shared<") {
        return Ok(None);
    }
    let (expected, ast) = project(&crate::signature::decode_signature(header)?, &named.text)?;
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
        let sig = crate::signature::decode_signature(
            "(source: Sequence<U8>, item: Option<U8>) -> Option<U8>",
        )
        .unwrap();
        let pair = |digit: &str| format!("{:?}, {:?}", digit.repeat(64), "f".repeat(64));
        let source=format!("{{ let mut cursor=call::<U8>({},source); match call::<Shared<U8>>({},cursor) {{ Some(view)=>call::<U8>({},view,item),None=>item, }} }}",pair("a"),pair("b"),pair("c"));
        let (named, tree) = project(&sig, &source).unwrap();
        assert_eq!(replay(&named).unwrap().unwrap(), tree);
        assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
        let (renamed, same) = project(
            &sig,
            &source
                .replace("cursor", "stream")
                .replace("view", "borrowed"),
        )
        .unwrap();
        assert_ne!(renamed, named);
        assert_eq!(same, tree);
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
