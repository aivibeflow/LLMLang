//! A borrowed iterator supplies owned ByteVec values. No cursor construction,
//! fusion, payload operations or general iterator annotations are involved.
use super::{
    compound,
    iterator_chain::{application, binding, operands, reads},
    NamedFunctionText, TEXT_VERSION,
};
use crate::{canonical_ast::DirectCall, invalid, Result};
use serde_json::{json, Value};
use syn::Stmt;

pub const KIND: &str = "owned_iterator_events";

pub fn cursor(sig: &Value) -> Option<&str> {
    let [p] = sig["parameters"].as_array()?.as_slice() else {
        return None;
    };
    (p["type"] == "MutIterator<ByteVec>"
        && sig["result"] == "Option<ByteVec>"
        && ["type_parameters", "safety", "callable_kind"]
            .iter()
            .all(|k| sig.get(k).is_none()))
    .then(|| p["name"].as_str())
    .flatten()
}

fn body(calls: &[DirectCall]) -> Result<Value> {
    for call in calls {
        call.validate()?
    }
    let pulls = match calls {
        [_] => 1,
        [a, b, c] if a == b && a != c => 2,
        _ => {
            return Err(invalid(
                "expected one pull or two ordered pulls and a consumer",
            ))
        }
    };
    let mut events = vec![];
    for i in 0..pulls {
        events.push(
            json!({"call":i,"exclusive_receiver":0,"before":i,"after":i+1,
            "owned_slot":i+1,"release_receiver":"on_return"}),
        );
    }
    let exit = if pulls == 1 {
        json!({"move":1})
    } else {
        json!({"call":2,"move":[1,2]})
    };
    Ok(json!({"encoding_version":1,"body":{"kind":KIND,
        "parameters":["MutIterator<ByteVec>"],"result":"Option<ByteVec>",
        "type_arguments":vec!["ByteVec";calls.len()],"calls":calls,"events":events,"exit":exit}}))
}

pub fn decode(tree: &Value) -> Result<Vec<DirectCall>> {
    let calls: Vec<DirectCall> = serde_json::from_value(tree["body"]["calls"].clone())?;
    if body(&calls)? != *tree {
        return Err(invalid("changed iterator event or payload use"));
    }
    Ok(calls)
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("expected explicit exclusive pulls and distinct owned transfers");
    let receiver = cursor(sig)
        .and_then(crate::canonical_ast::lexical::binding_ident)
        .ok_or_else(bad)?;
    let reserved = |id: &syn::Ident| id == "call" || id.to_string().starts_with("llmlang_source_");
    if source.len() > 4096 || reserved(&receiver) {
        return Err(bad());
    }
    let syntax = compound::parse_ungrouped(source)?;
    let Some((Stmt::Expr(tail, None), locals)) = syntax.stmts.split_last() else {
        return Err(bad());
    };
    let mut slots = Vec::new();
    let mut calls = Vec::new();
    let pull = |expr: &syn::Expr| application(expr, &["ByteVec"], &[&receiver]);
    // Each initializer must finish its exclusive reborrow before introducing
    // a new name. Shadowing the cursor is legal only after its final use.
    for stmt in locals {
        let Stmt::Local(local) = stmt else {
            return Err(bad());
        };
        let id = binding(&local.pat, false)?;
        super::parametric_sum::name(&id.to_string())?;
        if slots.len() == 2 || slots.contains(&id) || slots.contains(&&receiver) || reserved(id) {
            return Err(bad());
        }
        let init = local
            .init
            .as_ref()
            .filter(|init| init.diverge.is_none())
            .ok_or_else(bad)?;
        calls.push(pull(&init.expr)?);
        slots.push(id);
    }
    let (edge, args) = operands(tail, &["ByteVec"])?;
    match args.as_slice() {
        [arg] if slots.is_empty() && reads(arg, &receiver) => (),
        [_, _] => {
            // Move every saved owner exactly once in pull order. Remaining
            // arguments must each produce a fresh owner on the same cursor.
            for (i, arg) in args.into_iter().enumerate() {
                if let Some(slot) = slots.get(i) {
                    if !reads(arg, slot) {
                        return Err(bad());
                    }
                } else {
                    if slots.contains(&&receiver) {
                        return Err(bad());
                    }
                    calls.push(pull(arg)?);
                }
            }
        }
        _ => return Err(bad()),
    }
    calls.push(edge);
    let ast = body(&calls)?;
    let text = compound::render(&syntax)?;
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
        .filter(|s| s.contains("MutIterator<ByteVec>"))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(header)?;
    if cursor(&sig).is_none() {
        return Ok(None);
    }
    let (expected, ast) = project(&sig, &named.text)?;
    if expected != *named {
        return Err(invalid("changed owned iterator source"));
    }
    Ok(Some(ast))
}

#[test]
fn receiver_state_and_transfer_order_are_identity() {
    use crate::canonical_ast::{decode_body, encode_body};
    let signature =
        crate::signature::decode_signature("(stream: MutIterator<ByteVec>) -> Option<ByteVec>")
            .unwrap();
    let call = |id: &str, args: &str| {
        format!(
            "call::<ByteVec>({:?}, {:?}, {args})",
            id.repeat(64),
            "a".repeat(64)
        )
    };
    let next = call("b", "stream");
    let select = call("c", "first, second");
    let source = format!("{{ let first=({next}); let second={next}; ({select}) }}");
    let (named, tree) = project(&signature, &source).unwrap();
    assert_eq!(replay(&named).unwrap().unwrap(), tree);
    let nested = call("c", &format!("{next}, {next}"));
    for text in [
        format!("{{ {nested} }}"),
        format!(
            "{{ let item = {next}; {} }}",
            call("c", &format!("item, {next}"))
        ),
    ] {
        let (record, actual) = project(&signature, &text).unwrap();
        assert_ne!(record, named);
        assert_eq!(actual, tree);
        assert_eq!(replay(&record).unwrap().unwrap(), tree);
    }
    for text in [
        format!(
            "{{ let item = {next}; {} }}",
            call("c", &format!("{next}, item"))
        ),
        format!(
            "{{ let stream = {next}; {} }}",
            call("c", &format!("stream, {next}"))
        ),
        format!("{{ let item = {next}; {nested} }}"),
        format!("{{ {} }}", nested.replacen("stream", "&mut stream", 1)),
        format!("{{ {} }}", nested.replacen("call", "other", 1)),
    ] {
        assert!(project(&signature, &text).is_err(), "{text}");
    }
    assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
    assert_eq!(
        project(&signature, &source.replace("second", "stream"))
            .unwrap()
            .1,
        tree
    );
    assert!(project(&signature, &source.replace("first", "stream")).is_err());
    for (path, wrong) in [
        ("/body/events/1/before", json!(0)),
        ("/body/events/0/after", json!(2)),
        ("/body/events/1/owned_slot", json!(1)),
        ("/body/events/0/release_receiver", json!("retained")),
        ("/body/exit/move", json!([1, 1])),
        ("/body/type_arguments/0", json!("U8")),
        ("/body/calls/1/impl_hash", json!("e".repeat(64))),
    ] {
        let mut changed = tree.clone();
        *changed.pointer_mut(path).unwrap() = wrong;
        assert!(encode_body(&changed).is_err(), "{path}");
    }
}
