//! Explicit, result-preserving applications of the first_observation and pairs_in_order providers.
use super::{
    compound,
    iterator_chain::{application, same_roles},
    sum_call::sequence_element,
    NamedFunctionText, TEXT_VERSION,
};
use crate::{
    canonical_ast::{borrowed_iterators::Operation, DirectCall},
    invalid, Result,
};
use serde_json::{json, Value};

pub const KIND: &str = "forward_first_observation";

pub const ZIP_KIND: &str = "forward_pairs_in_order";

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
    pub fn operation(self) -> Operation {
        match self {
            Self::Zip { .. } => Operation::Zip,
            Self::Position { iterator: true, .. } => Operation::IteratorPosition,
            Self::Position {
                iterator: false, ..
            } => Operation::SlicePosition,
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
// Infer only the choice of traversal from the container. The complete
// header must still agree, including callback borrows and ordered pair types.
fn specialization(sig: &Value) -> Option<Mode> {
    let [first, second] = sig["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let (container, item) = first["type"].as_str()?.strip_suffix('>')?.split_once('<')?;
    let element = sequence_element(item)?;
    let mode = match container {
        "MutIterator" | "Sequence" => Mode::Position {
            iterator: container == "MutIterator",
            element,
        },
        "Iterator" => {
            let right = second["type"]
                .as_str()?
                .strip_prefix("IntoIterator<")?
                .strip_suffix('>')?;
            Mode::Zip {
                left: element,
                right: sequence_element(right)?,
            }
        }
        _ => return None,
    };
    same_roles(sig, &mode.signature()).then_some(mode)
}
fn mode(header: &str) -> Option<Mode> {
    specialization(&crate::signature::decode_signature(header).ok()?)
}
fn candidate(result: &str) -> bool {
    result == "Option<USize>" || result.starts_with("Iterator<Pair<")
}
pub fn recognize(sig: &Value) -> Option<Mode> {
    if !candidate(sig["result"].as_str()?) || sig.get("type_parameters").is_some() {
        return None;
    }
    specialization(sig)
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
pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("expected one direct sequence call with unchanged arguments and result");
    let m = recognize(sig).ok_or_else(bad)?;
    let arguments = m.arguments();
    if source.len() > 4096
        || arguments
            .iter()
            .any(|item| sequence_element(item).is_none())
    {
        return Err(bad());
    }
    let mut block = compound::parse_ungrouped(source)?;
    super::iterator_chain::normalize_tail(&mut block)?;
    let [syn::Stmt::Expr(expr, None)] = block.stmts.as_slice() else {
        return Err(bad());
    };
    let inputs = super::iterator_chain::formals(sig)?;
    let operands = inputs.iter().collect::<Vec<_>>();
    let edge = application(expr, &arguments, &operands)?;
    let text = compound::render(&block)?;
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
        m.body(&edge)?,
    ))
}
pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(sig) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.ends_with("Option<USize>") || s.contains("-> Iterator<Pair<"))
        .and_then(|s| crate::signature::decode_signature(s).ok())
        .filter(|sig| recognize(sig).is_some())
    else {
        return Ok(None);
    };
    let (expected, ast) = project(&sig, &named.text)?;
    if expected != *named {
        return Err(invalid("changed traversal source"));
    }
    Ok(Some(ast))
}

#[test]
fn order_ownership_and_receiver_are_identity() {
    use crate::canonical_ast::{decode_body, encode_body};
    for iterator in [true, false] {
        for element in super::sum_call::SEQUENCE_ELEMENTS {
            let m = Mode::Position { iterator, element };
            let sig = crate::signature::decode_signature(&m.signature()).unwrap();
            assert_eq!(recognize(&sig).unwrap().signature(), m.signature());
            let text = format!(
                "{{(call::<{element}>(({:?}),{:?},(value),predicate))}}",
                "a".repeat(64),
                "b".repeat(64)
            );
            let (named, ast) = project(&sig, &text).unwrap();
            let returned = format!("{{ return {}; }}", &text[1..text.len() - 1]);
            assert_eq!(
                project(&sig, &returned).unwrap(),
                (named.clone(), ast.clone())
            );
            for changed in [
                returned.replace("call::", "other::"),
                returned.replace("call::", "module::call::"),
                returned.replace("return ", "return true; "),
            ] {
                assert!(project(&sig, &changed).is_err());
            }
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
    for left in super::sum_call::SEQUENCE_ELEMENTS {
        for right in super::sum_call::SEQUENCE_ELEMENTS {
            let m = Mode::Zip { left, right };
            let sig = crate::signature::decode_signature(&m.signature()).unwrap();
            assert_eq!(recognize(&sig).unwrap().signature(), m.signature());
            let text = format!(
                "{{call::<{left},{right}>({:?},{:?},left,right)}}",
                "a".repeat(64),
                "b".repeat(64)
            );
            let (named, ast) = project(&sig, &text).unwrap();
            let returned = format!("{{ return {}; }}", &text[1..text.len() - 1]);
            assert_eq!(
                project(&sig, &returned).unwrap(),
                (named.clone(), ast.clone())
            );
            for changed in [
                returned.replace("call::", "other::"),
                returned.replace("call::", "module::call::"),
                returned.replace("return ", "return true; "),
            ] {
                assert!(project(&sig, &changed).is_err());
            }
            assert_eq!(replay(&named).unwrap().unwrap(), ast);
            let wire = encode_body(&ast).unwrap();
            assert_eq!(decode_body(&wire).unwrap(), ast);
            assert!(bodies.insert(wire));
            if left == "U8" && right == "I32" {
                let mut swapped = sig.clone();
                swapped["parameters"][0]["name"] = json!("right");
                swapped["parameters"][1]["name"] = json!("left");
                assert!(project(&swapped, &text).is_err());
                let (bound, same) =
                    project(&swapped, &text.replace("left,right", "right,left")).unwrap();
                assert_ne!(named, bound);
                assert_eq!(same, ast);
                assert_eq!(replay(&bound).unwrap().unwrap(), ast);
            }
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
