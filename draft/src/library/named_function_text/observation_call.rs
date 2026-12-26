//! Explicit, result-preserving applications of the two first_observation providers.
use super::{compound, iterator_chain::pin, NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::DirectCall, invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};

pub const KIND: &str = "forward_first_observation";

#[derive(Clone, Copy)]
pub struct Mode {
    pub iterator: bool,
    pub element: &'static str,
}
impl Mode {
    pub fn signature(self) -> String {
        let t = self.element;
        let (source, item) = if self.iterator {
            (format!("MutIterator<{t}>"), t.to_owned())
        } else {
            (format!("Sequence<{t}>"), format!("Shared<{t}>"))
        };
        format!("(value: {source}, predicate: CallableMut<{item},Bool>) -> Option<USize>")
    }
    pub fn profile(self) -> &'static str {
        if self.iterator {
            "stdlib.position_iter"
        } else {
            "stdlib.position"
        }
    }
    fn body(self, edge: &DirectCall) -> Result<Value> {
        edge.validate()?;
        Ok(
            json!({"encoding_version":1,"body":{"kind":KIND,"signature":self.signature(),
          "type_arguments":[self.element],"call":edge,"arguments":[0,1],
          "receiver":if self.iterator {"exclusive"}else{"shared"},
          "callback_input":if self.iterator {"move"}else{"shared_for_call"},
          "predicate":"move_once_reusable","result":"forward"}}),
        )
    }
}
fn mode(header: &str) -> Option<Mode> {
    [true, false]
        .into_iter()
        .flat_map(|iterator| ["ByteVec", "I32"].map(|element| Mode { iterator, element }))
        .find(|m| m.signature() == header)
}
pub fn recognize(sig: &Value) -> Option<Mode> {
    if sig["result"] != "Option<USize>"
        || !sig["parameters"][1]["type"]
            .as_str()?
            .starts_with("CallableMut<")
    {
        return None;
    }
    mode(&crate::function_signature_text(sig).ok()?)
}
pub fn decode(ast: &Value) -> Result<(Mode, DirectCall)> {
    let bad = || invalid("changed first observation application");
    let m = mode(ast["body"]["signature"].as_str().ok_or_else(bad)?).ok_or_else(bad)?;
    let edge = serde_json::from_value(ast["body"]["call"].clone())?;
    if m.body(&edge)? != *ast {
        return Err(bad());
    }
    Ok((m, edge))
}
pub fn project(m: Mode, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad =
        || invalid("expected one direct traversal with unchanged source, callback and result");
    if source.len() > 4096 {
        return Err(bad());
    }
    let block = compound::parse(source)?;
    let [syn::Stmt::Expr(expr, None)] = block.stmts.as_slice() else {
        return Err(bad());
    };
    let edge = pin(expr)?;
    let text = format!(
        "{{\n    call::<{}>({:?}, {:?}, value, predicate)\n}}",
        m.element, edge.impl_hash, edge.required_contract_hash
    );
    if compound::parse(&text)?.to_token_stream().to_string() != block.to_token_stream().to_string()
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
        m.body(&edge)?,
    ))
}
pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(m) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.ends_with("Option<USize>"))
        .and_then(mode)
    else {
        return Ok(None);
    };
    let (expected, ast) = project(m, &named.text)?;
    if expected != *named {
        return Err(invalid("changed traversal source"));
    }
    Ok(Some(ast))
}

#[test]
fn order_ownership_and_receiver_are_identity() {
    use crate::canonical_ast::{decode_body, encode_body};
    for iterator in [true, false] {
        for element in ["ByteVec", "I32"] {
            let m = Mode { iterator, element };
            let sig = crate::signature::decode_signature(&m.signature()).unwrap();
            assert_eq!(recognize(&sig).unwrap().signature(), m.signature());
            let text = format!(
                "{{call::<{element}>({:?},{:?},value,predicate)}}",
                "a".repeat(64),
                "b".repeat(64)
            );
            let (named, ast) = project(m, &text).unwrap();
            assert_eq!(replay(&named).unwrap().unwrap(), ast);
            assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
            for (field, value) in [
                ("arguments", json!([1, 0])),
                ("receiver", json!("move")),
                ("predicate", json!("copy")),
                ("callback_input", json!("retain")),
                ("type_arguments", json!([])),
            ] {
                let mut bad = ast.clone();
                bad["body"][field] = value;
                assert!(encode_body(&bad).is_err());
            }
        }
    }
}
