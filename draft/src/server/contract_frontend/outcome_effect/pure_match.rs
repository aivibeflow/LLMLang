//! ADR-087. Isolated elaboration of pure matches for completed value exits.
//! Keep the ordered arms separate for conditional demand. No implementation
//! exit, sample result or body trace is an input to the constructor domain.
use super::*;
use llmlang_spg::canonical_ast::{parse_unified_body_type_annotation_in, BodyType, Pattern};
use llmlang_spg::{FunctionSignature, Manifest};
mod selected;
pub use selected::{MatchSite, SelectedMatch};
mod typed;
mod vir;
pub use typed::{Constructor, Demand, Expression, TypedArm, TypedMatch};
pub use super::super::Sort;

struct Arm {
    pattern: Pattern,
    payload: Option<Value>,
    binding: Option<String>,
    term: Term,
}

struct Shape {
    arms: [Arm; 2],
    opaque: bool,
}

impl Shape {
    // A wildcard does not establish an opaque value's domain or validity.
    fn scalar(self, expected: Sort) -> Check<Self> {
        if self.opaque {
            return Err(Unsupported);
        }
        if self.arms[0].term.sort() != expected {
            return Err(Invalid);
        }
        Ok(self)
    }
}

fn scalar(ty: &Value) -> Check<Sort> {
    Sort::from_type(ty.as_str().ok_or(Unsupported)?).map_err(|_| Unsupported)
}

// Opaque payloads never enter the scalar symbol table.
fn constructors(ty: &Value) -> Check<[(&'static str, Option<Value>); 2]> {
    if let Some(text) = ty.as_str() {
        let annotation = |t: &BodyType| t.unified_annotation().map(Value::String).map_err(|_| Unsupported);
        return match parse_unified_body_type_annotation_in(text, &[]).map_err(|_| Unsupported)? {
            BodyType::Option(t) => Ok([("Some", Some(annotation(&t)?)), ("None", None)]),
            BodyType::Result(t, e) => Ok([("Ok", Some(annotation(&t)?)), ("Err", Some(annotation(&e)?))]),
            _ => Err(Unsupported),
        };
    }
    let [ok, err] = ty["result"].as_array().ok_or(Unsupported)?.as_slice() else {
        return Err(Invalid);
    };
    Ok([("Ok", Some(ok.clone())), ("Err", Some(err.clone()))])
}

fn elaborate(manifest: &Manifest, sig: &FunctionSignature, outcome: Outcome<'_>, text: &str) -> Check<Shape> {
    if !matches!(outcome, Outcome::Value) {
        return Err(Invalid);
    }
    let prototype = llmlang_spg::function_signature_text(&sig.typed).map_err(|_| Invalid)?;
    let checked = llmlang_spg::parse_function_signature(manifest, &prototype).map_err(|_| Invalid)?;
    if checked != *sig {
        return Err(Invalid);
    }
    if sig.typed.get("type_parameters").is_some() || sig.typed.get("callable_kind").is_some() {
        return Err(Unsupported);
    }
    let mut domain = BTreeMap::from(constructors(&sig.typed["result"])?);
    let entries = parameters(&sig.typed, ParameterContext::PureMatch)?;
    let opaque = entries.has_opaque() || domain.values().flatten().any(|t| scalar(t).is_err());

    let layout = expression_layout(text).map_err(|_| Invalid)?;
    let mut p = Parser::new(&layout, &entries);
    if !p.eat("match") || !p.eat("result") || !p.eat("{") {
        return Err(Invalid);
    }
    let mut arms = Vec::new();
    let mut next_id = entries.next_slot().ok_or(Unsupported)?;
    for end in [",", "}"] {
        let tag = p.take().ok_or(Invalid)?;
        let payload = domain.remove(tag).ok_or(Invalid)?;
        let mut symbols = entries.clone();
        let mut binding = None;
        let pattern = if let Some(ty) = &payload {
            p.expect("(").map_err(|_| Invalid)?;
            let name = p.take().ok_or(Invalid)?;
            p.expect(")").map_err(|_| Invalid)?;
            let payload = Box::new(if name == "_" {
                Pattern::Wildcard
            } else {
                if !ParameterContext::PureMatch.allows(name) || entries.contains(name) {
                    return Err(Invalid);
                }
                symbols.payload(name, next_id, scalar(ty)?).map_err(|_| Invalid)?;
                binding = Some(name.into());
                let id = next_id;
                next_id = next_id.checked_add(1).ok_or(Unsupported)?;
                Pattern::Binding { id }
            });
            match tag {
                "Some" => Pattern::Some { payload },
                "Ok" => Pattern::Ok { payload },
                "Err" => Pattern::Err { payload },
                _ => return Err(Invalid),
            }
        } else {
            Pattern::None
        };
        // The ordinary scalar lexer has no arrow token. Require contiguous
        // '=>' and give each arm an independent lexical scope.
        if p.next != Some("=") {
            return Err(Invalid);
        }
        let mut expr = Parser::new(p.remaining.strip_prefix('>').ok_or(Invalid)?, &symbols);
        expr.entry_lengths = true;
        let term = expr.expression(0, 0).map_err(|_| Invalid)?;
        expr.expect(end).map_err(|_| Invalid)?;
        p.next = expr.next;
        p.remaining = expr.remaining;
        arms.push(Arm { pattern, payload, binding, term });
    }
    let arms: [Arm; 2] = arms.try_into().map_err(|_| Invalid)?;
    if p.next.is_some() || !domain.is_empty() || arms[0].term.sort() != arms[1].term.sort() {
        return Err(Invalid);
    }
    Ok(Shape { arms, opaque })
}

#[cfg(test)]
fn shape(sig: &FunctionSignature, outcome: Outcome<'_>, text: &str) -> Check<Shape> {
    elaborate(&manifest(), sig, outcome, text)
}

#[cfg(test)]
fn first_byte() -> FunctionSignature {
    llmlang_spg::parse_function_signature(
        &manifest(), "(bytes: ByteSlice, needle: U8) -> Option<USize>",
    ).unwrap()
}

#[test]
fn first_byte_preserves_order_local_identity_and_conditional_terms() {
    let sig = first_byte();
    let condition = "match result { Some(i) => i < len(bytes), None => True }";
    let parsed = shape(&sig, Success, condition).unwrap().scalar(Sort::Bool).unwrap();
    let [hit, miss] = parsed.arms;
    assert_eq!(hit.pattern, Pattern::Some { payload: Box::new(Pattern::Binding { id: 2 }) });
    assert_eq!(hit.payload, Some(json!("USize")));
    assert_eq!(hit.binding.as_deref(), Some("i"));
    assert_eq!(hit.term.ir()["args"][1]["op"], "entry_len");
    assert_eq!(miss.pattern, Pattern::None);
    assert!(matches!(miss.term, Term::Bool(true)));
    let reverse = "match result { None => 0, Some(index) => index }";
    assert_eq!(shape(&sig, Success, reverse).unwrap().scalar(Sort::Int).unwrap().arms[0].pattern, Pattern::None);
    assert!(shape(&sig, Success, reverse).unwrap().scalar(Sort::Bool).is_err());
    assert!(shape(&sig, Error("InvalidInput"), condition).is_err());
}

#[test]
fn stored_match_reelaborates_in_each_arm_without_reordering() {
    use llmlang_spg::StagedFunctionRule;
    let parent = "b".repeat(64);
    let sig = first_byte();
    let read = |text: &str| {
        let content = json!({"kind":"ensures","predicate":text});
        let bytes = StagedFunctionRule::new(&parent, &content).unwrap().encode();
        let rule = StagedFunctionRule::decode(&parent, &bytes).unwrap().rule().unwrap();
        assert_eq!(rule, content);
        shape(&sig, Success, rule["predicate"].as_str().unwrap())?.scalar(Sort::Bool)
    };
    let arms = read("match result { None => True, Some(slot) => slot < len(bytes) }").unwrap().arms;
    assert_eq!(arms[0].pattern, Pattern::None);
    assert_eq!(arms[1].binding.as_deref(), Some("slot"));
    assert_eq!(arms[1].term.ir()["args"][0]["name"], "slot");
    assert_eq!(arms[1].term.ir()["args"][1]["name"], "bytes");
    assert!(read("match result { Some(slot) => True, None => slot < 1 }").is_err());
}

#[test]
fn coverage_is_over_the_signature_even_without_an_implementation() {
    let sig = first_byte();
    for arms in [
        "Some(i) => True", "None => True, None => False", "Some(i) => True, Some(_) => True",
        "Some(_) => True, _ => False", "Ok(_) => True, Err(_) => False",
        "Some(i) => True, None => i < 1", "Some(bytes) => True, None => False",
        "Some(result) => True, None => False", "Some(_) => i > 0, None => True",
        "Some(i) => i, None => False", "Some(i) => i and True, None => True",
        "Some(i) => is_some(result), None => False", "Some(i) => move(i), None => True",
        "Some(i) => i < len(i), None => False", "Some(i) => i, None(x) => x",
        "Some(i) => match result { Some(j) => j, None => 0 }, None => 0",
        "Some(_) = > True, None => False", "Some(x, y) => True, None => False",
    ] {
        assert!(shape(&sig, Success, &format!("match result {{ {arms} }}")).is_err(), "{arms}");
    }
    let mut malformed = sig;
    malformed.typed["result"] = json!("Option<Unknown>");
    assert!(shape(&malformed, Success, "match result { Some(_) => True, None => False }").is_err());
}

#[test]
fn opaque_result_patterns_do_not_grant_payload_or_authority() {
    let fixture = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unified_utf8_transfer_e2e.py"));
    let prototype = fixture.split_once("SIGNATURE = '").unwrap().1.split_once("'").unwrap().0;
    let utf8 = llmlang_spg::parse_function_signature(&manifest(), prototype).unwrap();
    for sig in [utf8] {
        let parsed = shape(&sig, Success, "match result { Err(_) => False, Ok(_) => True }").unwrap();
        assert!(matches!(parsed.arms[0].pattern, Pattern::Err { .. }));
        assert_eq!(parsed.arms[0].payload.as_ref(), Some(&sig.typed["result"]["result"][1]));
        assert!(matches!(parsed.scalar(Sort::Bool), Err(Unsupported)));
        for arms in ["Err(e) => True, Ok(_) => False", "Err(_) => True, Ok(x) => True",
                     "Err(_) => True, Err(_) => False", "Some(_) => True, None => True"] {
            assert!(shape(&sig, Success, &format!("match result {{ {arms} }}")).is_err());
        }
    }
}

#[test]
fn result_arm_bindings_use_their_own_exact_payload_types() {
    let fixture = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unified_propagation_e2e.py"));
    let prototype = fixture.split_once(r#""plain_result": ('"#).unwrap().1.split_once("'").unwrap().0;
    let sig = llmlang_spg::parse_function_signature(&manifest(), prototype).unwrap();
    let parsed = shape(&sig, Success, "match result { Ok(v) => v, Err(v) => v < 0 }").unwrap();
    assert_eq!(parsed.arms[0].payload, Some(json!("Bool")));
    assert_eq!(parsed.arms[1].payload, Some(json!("I32")));
    assert!(matches!(&parsed.arms[0].pattern, Pattern::Ok { payload }
        if **payload == Pattern::Binding { id: 2 }));
    assert!(matches!(&parsed.arms[1].pattern, Pattern::Err { payload }
        if **payload == Pattern::Binding { id: 3 }));
    // This fixture also has compound entry parameters without scalar domains.
    assert!(matches!(parsed.scalar(Sort::Bool), Err(Unsupported)));
    for arms in ["Ok(v) => v < 0, Err(e) => False", "Ok(v) => True, Err(e) => not e",
                 "Ok(v) => v, Err(e) => v", "Ok(v) => v, Err(e) => e"] {
        assert!(shape(&sig, Success, &format!("match result {{ {arms} }}")).is_err());
    }
}

#[cfg(test)]
mod entry_relation;
#[cfg(test)]
mod loop_edges;

#[cfg(test)]
mod readback;
#[cfg(test)]
mod vir_tests;
