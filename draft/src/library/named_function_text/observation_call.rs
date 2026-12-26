//! Explicit, result-preserving applications of the first_observation and pairs_in_order providers.
use super::{compound, iterator_chain::pin, NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::DirectCall, invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};

pub const KIND: &str = "forward_first_observation";

pub const ZIP_KIND: &str = "forward_pairs_in_order";
const TYPES: [&str; 2] = ["ByteVec", "I32"];

#[derive(Clone, Copy)]
pub enum Mode {
    Position {
        iterator: bool,
        element: &'static str,
    },
    Zip {
        left: &'static str,
        right: &'static str,
    },
}
impl Mode {
    pub fn signature(self) -> String {
        match self {
            Self::Zip { left, right } => format!(
                "(left: Iterator<{left}>, right: IntoIterator<{right}>) -> Iterator<Pair<{left},{right}>>"
            ),
            Self::Position { iterator, element: t } => {
                let (source, item) = if iterator {
                    (format!("MutIterator<{t}>"), t.to_owned())
                } else {
                    (format!("Sequence<{t}>"), format!("Shared<{t}>"))
                };
                format!("(value: {source}, predicate: CallableMut<{item},Bool>) -> Option<USize>")
            }
        }
    }
    pub fn profile(self) -> &'static str {
        match self {
            Self::Zip { .. } => "stdlib.zip",
            Self::Position { iterator: true, .. } => "stdlib.position_iter",
            Self::Position {
                iterator: false, ..
            } => "stdlib.position",
        }
    }
    pub fn arguments(self) -> Vec<&'static str> {
        match self {
            Self::Zip { left, right } => vec![left, right],
            Self::Position { element, .. } => vec![element],
        }
    }
    fn body(self, edge: &DirectCall) -> Result<Value> {
        edge.validate()?;
        let node = match self {
            Self::Zip { .. } => json!({"kind":ZIP_KIND,"signature":self.signature(),
                "type_arguments":self.arguments(),"call":edge,"arguments":[0,1],
                "move":[0,1],"retained_input_borrows":[0,1],"result":"forward"}),
            Self::Position { iterator, .. } => json!({"kind":KIND,"signature":self.signature(),
                "type_arguments":self.arguments(),"call":edge,"arguments":[0,1],
                "receiver":if iterator {"exclusive"}else{"shared"},
                "callback_input":if iterator {"move"}else{"shared_for_call"},
                "predicate":"move_once_reusable","result":"forward"}),
        };
        Ok(json!({"encoding_version":1,"body":node}))
    }
}
fn mode(header: &str) -> Option<Mode> {
    [true, false]
        .into_iter()
        .flat_map(|iterator| TYPES.map(|element| Mode::Position { iterator, element }))
        .chain(
            TYPES
                .into_iter()
                .flat_map(|left| TYPES.map(|right| Mode::Zip { left, right })),
        )
        .find(|m| m.signature() == header)
}
fn candidate(result: &str) -> bool {
    result == "Option<USize>" || result.starts_with("Iterator<Pair<")
}
pub fn recognize(sig: &Value) -> Option<Mode> {
    if !candidate(sig["result"].as_str()?) || sig.get("type_parameters").is_some() {
        return None;
    }
    mode(&crate::function_signature_text(sig).ok()?)
}
pub fn decode(ast: &Value) -> Result<(Mode, DirectCall)> {
    let bad = || invalid("changed sequence application");
    let m = mode(ast["body"]["signature"].as_str().ok_or_else(bad)?).ok_or_else(bad)?;
    let edge = serde_json::from_value(ast["body"]["call"].clone())?;
    if m.body(&edge)? != *ast {
        return Err(bad());
    }
    Ok((m, edge))
}
pub fn project(m: Mode, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("expected one direct sequence call with unchanged arguments and result");
    if source.len() > 4096 {
        return Err(bad());
    }
    let block = compound::parse(source)?;
    let [syn::Stmt::Expr(expr, None)] = block.stmts.as_slice() else {
        return Err(bad());
    };
    let edge = pin(expr)?;
    let inputs = match m {
        Mode::Position { .. } => "value, predicate",
        Mode::Zip { .. } => "left, right",
    };
    let text = format!(
        "{{\n    call::<{}>({:?}, {:?}, {inputs})\n}}",
        m.arguments().join(", "),
        edge.impl_hash,
        edge.required_contract_hash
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
        .filter(|s| s.ends_with("Option<USize>") || s.contains("-> Iterator<Pair<"))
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
            let m = Mode::Position { iterator, element };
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

#[test]
fn ordered_zip_substitutions_and_captures() {
    use crate::canonical_ast::{decode_body, encode_body};
    let mut bodies = std::collections::BTreeSet::new();
    for left in TYPES {
        for right in TYPES {
            let m = Mode::Zip { left, right };
            let sig = crate::signature::decode_signature(&m.signature()).unwrap();
            assert_eq!(recognize(&sig).unwrap().signature(), m.signature());
            let text = format!(
                "{{call::<{left},{right}>({:?},{:?},left,right)}}",
                "a".repeat(64),
                "b".repeat(64)
            );
            let (named, ast) = project(m, &text).unwrap();
            assert_eq!(replay(&named).unwrap().unwrap(), ast);
            let wire = encode_body(&ast).unwrap();
            assert_eq!(decode_body(&wire).unwrap(), ast);
            assert!(bodies.insert(wire));
            for (field, value) in [
                ("arguments", json!([1, 0])),
                ("move", json!([0, 0])),
                ("retained_input_borrows", json!([0])),
                ("type_arguments", json!([left])),
                ("result", json!("pull")),
            ] {
                let mut bad = ast.clone();
                bad["body"][field] = value;
                assert!(encode_body(&bad).is_err());
            }
        }
    }
}
