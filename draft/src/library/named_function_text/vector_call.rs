//! Explicit calls on an exclusive vector, a separate shared slice and/or
//! a moved element. No capability follows from an unconstrained binder.
use super::{compound, iterator_chain::pin, NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::DirectCall, invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
pub const KIND: &str = "vector_applications";
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Push,
    Extend,
    Indexed,
    Both,
}
use Form::*;
#[derive(Clone, Copy)]
pub struct Mode {
    pub form: Form,
    pub item: &'static str,
}
impl Mode {
    pub fn roles(self) -> &'static [Form] {
        match self.form {
            Push | Indexed => &[Push],
            Extend => &[Extend],
            Both => &[Extend, Push],
        }
    }
    pub fn forwarding(self) -> bool {
        matches!(self.form, Push | Extend)
    }
    fn signature(self) -> String {
        let t = self.item;
        let rest = match self.form {
            Push => format!("value: {t}) -> Unit"),
            Extend => format!("source: CloneSequence<{t}>) -> Unit"),
            Both => format!("source: CloneSequence<{t}>, value: {t}) -> Unit"),
            Indexed => format!("source: Sequence<{t}>, index: USize) -> Bool"),
        };
        format!("(output: MutVector<{t}>, {rest}")
    }
    fn body(self, calls: &[DirectCall]) -> Result<Value> {
        if calls.len() != self.roles().len()
            || calls.len() == 2 && calls[0].impl_hash == calls[1].impl_hash
        {
            return Err(invalid("wrong vector providers"));
        }
        for pin in calls {
            pin.validate()?
        }
        let mut sites = vec![];
        for role in self.roles() {
            let input = match (role, self.form) {
                (Extend, _) => json!({"shared":1}),
                (Push, Indexed) => json!({"copy_index":{"sequence":1,"index":2}}),
                (Push, Both) => json!({"move":2}),
                _ => json!({"move":1}),
            };
            sites.push(json!({"exclusive":0,"input":input,"release":"on_return"}));
        }
        let guard = if self.form == Indexed {
            json!({"lt":[2,{"slice_len":1}],"hit":true,"miss":false})
        } else {
            Value::Null
        };
        Ok(
            json!({"encoding_version":1,"body":{"kind":KIND,"signature":self.signature(),
            "type_arguments":[self.item],"calls":calls,"sites":sites,"guard":guard}}),
        )
    }
}
fn mode(header: &str) -> Option<Mode> {
    if !header.starts_with("(output: MutVector<") {
        return None;
    }
    [
        "U8", "I8", "U16", "I16", "U32", "I32", "U64", "I64", "Bool", "ByteVec",
    ]
    .into_iter()
    .flat_map(|item| [Push, Extend, Indexed, Both].map(move |form| Mode { item, form }))
    .filter(|m| m.item != "ByteVec" || m.form == Push)
    .find(|m| m.signature() == header)
}
pub fn recognize(sig: &Value) -> Option<Mode> {
    if !sig["parameters"][0]["type"]
        .as_str()?
        .starts_with("MutVector<")
        || sig.get("type_parameters").is_some()
    {
        return None;
    }
    mode(&crate::function_signature_text(sig).ok()?)
}
pub fn decode(tree: &Value) -> Result<(Mode, Vec<DirectCall>)> {
    let bad = || invalid("changed vector transfer or index guard");
    let m = mode(tree["body"]["signature"].as_str().ok_or_else(bad)?).ok_or_else(bad)?;
    let calls: Vec<DirectCall> = serde_json::from_value(tree["body"]["calls"].clone())?;
    if m.body(&calls)? != *tree {
        return Err(bad());
    }
    Ok((m, calls))
}
pub fn project(m: Mode, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("expected explicit vector calls, exact input order and guarded access");
    if source.len() > 4096 {
        return Err(bad());
    }
    let syntax = compound::parse(source)?;
    let mut calls = Vec::new();
    let stmts = if m.form == Indexed {
        let [syn::Stmt::Expr(syn::Expr::If(guard), _), _] = syntax.stmts.as_slice() else {
            return Err(bad());
        };
        let [first, _] = guard.then_branch.stmts.as_slice() else {
            return Err(bad());
        };
        std::slice::from_ref(first)
    } else {
        syntax.stmts.as_slice()
    };
    if stmts.len() != m.roles().len() {
        return Err(bad());
    }
    let mut expressions = vec![];
    for (stmt, role) in stmts.iter().zip(m.roles()) {
        let syn::Stmt::Expr(expr, _) = stmt else {
            return Err(bad());
        };
        let edge = pin(expr)?;
        let value = match (m.form, role) {
            (Indexed, _) => "source[index]",
            (_, Extend) => "source",
            _ => "value",
        };
        expressions.push(format!(
            "call::<{}>({:?}, {:?}, output, {value})",
            m.item, edge.impl_hash, edge.required_contract_hash
        ));
        calls.push(edge);
    }
    let text = if m.form == Indexed {
        format!("{{\n    if index < slice::len(source) {{\n        {};\n        return true;\n    }}\n    false\n}}",expressions[0])
    } else {
        format!("{{\n    {}\n}}", expressions.join(";\n    "))
    };
    if compound::parse(&text)?.to_token_stream().to_string() != syntax.to_token_stream().to_string()
    {
        return Err(bad());
    }
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            scalar_signature: Some(m.signature()),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        m.body(&calls)?,
    ))
}
pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(m) = named.scalar_signature.as_deref().and_then(mode) else {
        return Ok(None);
    };
    let (text, tree) = project(m, &named.text)?;
    if text != *named {
        return Err(invalid("changed vector caller source"));
    }
    Ok(Some(tree))
}
#[test]
fn transfer_and_bound_are_canonical() {
    use crate::canonical_ast::{decode_body, encode_body};
    let mut seen = std::collections::BTreeSet::new();
    for item in [
        "Bool", "I8", "U8", "I16", "U16", "I32", "U32", "I64", "U64", "ByteVec",
    ] {
        for form in [Push, Extend, Both, Indexed] {
            let m = Mode { item, form };
            let sig = crate::signature::decode_signature(&m.signature()).unwrap();
            if item == "ByteVec" && form != Push {
                assert!(recognize(&sig).is_none());
                continue;
            }
            let m = recognize(&sig).unwrap();
            let call = |id: &str, arg: &str| {
                format!(
                    "call::<{item}>({:?},{:?},output,{arg})",
                    id.repeat(64),
                    "f".repeat(64)
                )
            };
            let push = call("1", "value");
            let extend = call("2", "source");
            let src = match form {
                Push => push,
                Extend => extend,
                Both => format!("{extend};{push}"),
                Indexed => format!(
                    "if index<slice::len(source){{{};return true;}}false",
                    call("1", "source[index]")
                ),
            };
            let (named, tree) = project(m, &format!("{{{src}}}")).unwrap();
            assert_eq!(replay(&named).unwrap().unwrap(), tree);
            let wire = encode_body(&tree).unwrap();
            assert_eq!(decode_body(&wire).unwrap(), tree);
            assert!(seen.insert(wire));
            for (key, v) in [
                ("sites", json!([])),
                ("guard", json!(true)),
                ("type_arguments", json!(["I32", "I32"])),
            ] {
                let mut bad = tree.clone();
                bad["body"][key] = v;
                assert!(encode_body(&bad).is_err());
            }
        }
    }
    assert_eq!(seen.len(), 37);
}
