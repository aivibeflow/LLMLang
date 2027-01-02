//! Match elaboration from the actual typed rule record. No execution,
//! verification or inspection of implementation exits.
use super::*;
use llmlang_spg::StagedFunctionRule;

fn read(sig: &FunctionSignature, content: Value) -> crate::Result<TypedMatch> {
    let parent = "d".repeat(64);
    let record = StagedFunctionRule::new(&parent, &content).unwrap();
    let restored = StagedFunctionRule::decode(&parent, &record.encode()).unwrap();
    assert_eq!(restored.rule().unwrap(), content);
    TypedMatch::from_rule(&manifest(), sig, &restored)
}

#[test]
fn exact_first_byte_slots_and_conditional_demand_survive_transport() {
    let sig = first_byte();
    let text = "match result { None => True, Some(i) => needle == 0 or 0 <= i < len(bytes) }";
    let authored = TypedMatch::parse(&manifest(), &sig, text, Sort::Bool).unwrap();
    let restored = read(&sig, json!({"kind":"ensures","predicate":text})).unwrap();
    assert_eq!(authored, restored);
    assert_eq!(restored.source(), text);
    assert_eq!(restored.signature(), &sig);
    let [miss, hit] = restored.arms();
    assert_eq!(restored.select(Constructor::Some).unwrap(), hit);
    assert_eq!(restored.select(Constructor::None).unwrap(), miss);
    assert!(restored.select(Constructor::Err).is_err());
    assert_eq!(miss.pattern, Pattern::None);
    assert_eq!(hit.payload_type.as_deref(), Some("USize"));
    assert_eq!(hit.binding.as_deref(), Some("i"));
    assert_eq!(
        hit.pattern,
        Pattern::Some {
            payload: Box::new(Pattern::Binding { id: 2 })
        }
    );
    let args = operands(&hit.expression, "or");
    assert_eq!(args[0].0, Demand::Always);
    assert_eq!(args[1].0, Demand::IfPrevious(false));
    let needle = &operands(&args[0].1, "==")[0].1;
    assert_eq!(
        *needle,
        Expression::Variable {
            slot: 1,
            sort: Sort::Int
        }
    );
    let chain = operands(&args[1].1, "and");
    assert_eq!(chain[0].0, Demand::Always);
    assert_eq!(chain[1].0, Demand::IfPrevious(true));
    let last = operands(&chain[1].1, "<");
    assert_eq!(
        last[0].1,
        Expression::Variable {
            slot: 2,
            sort: Sort::Int
        }
    );
    assert_eq!(last[1].1, Expression::EntryLength { slot: 0 });
    let reordered = llmlang_spg::parse_function_signature(
        &manifest(),
        "(needle: U8, bytes: ByteSlice) -> Option<USize>",
    )
    .unwrap();
    let rebound = read(&reordered, json!({"kind":"ensures","predicate":text})).unwrap();
    let args = operands(&rebound.arms()[1].expression, "or");
    assert_eq!(
        operands(&args[0].1, "==")[0].1,
        Expression::Variable {
            slot: 0,
            sort: Sort::Int
        }
    );
    assert_ne!(rebound.arms(), restored.arms());
}

fn operands<'a>(expression: &'a Expression, op: &str) -> &'a [(Demand, Expression)] {
    let Expression::Apply {
        operator, operands, ..
    } = expression
    else {
        panic!("expected {op}")
    };
    assert_eq!(*operator, op);
    operands
}

#[test]
fn binding_names_are_local_to_a_constructor_and_language_errors_have_no_result() {
    let sig = llmlang_spg::parse_function_signature(
        &manifest(),
        r#"(enabled: Bool) -> "Result<Bool, I32>""#,
    )
    .unwrap();
    let text = "match result { Err(x) => x < 0, Ok(x) => x and enabled }";
    let effect = |selector: Value| {
        let mut block = selector;
        block["guard"] = json!(text);
        block["clauses"] = json!([]);
        json!({"kind":"outcome_effect","predicate":{"outcome_effect":block}})
    };
    let guard = read(&sig, effect(json!({"value":true}))).unwrap();
    let [err, ok] = guard.arms();
    assert_eq!(guard.select(Constructor::Err).unwrap(), err);
    assert_eq!(guard.select(Constructor::Ok).unwrap(), ok);
    assert!(guard.select(Constructor::None).is_err());
    assert_eq!(err.payload_type.as_deref(), Some("I32"));
    assert_eq!(ok.payload_type.as_deref(), Some("Bool"));
    assert_eq!(
        operands(&err.expression, "<")[0].1,
        Expression::Variable {
            slot: 1,
            sort: Sort::Int
        }
    );
    assert_eq!(
        operands(&ok.expression, "and")[0].1,
        Expression::Variable {
            slot: 2,
            sort: Sort::Bool
        }
    );
    assert!(read(&sig, effect(json!({"error":"Declared"}))).is_err());
    assert!(read(&sig, json!({"kind":"requires","predicate":text})).is_err());
    assert!(read(
        &sig,
        json!({"kind":"error_guard","error_label":"Declared","predicate":text})
    )
    .is_err());
    let integer = "match result { Err(x) => quotient(x, 0), Ok(_) => 1 }";
    assert_eq!(
        TypedMatch::parse(&manifest(), &sig, integer, Sort::Int)
            .unwrap()
            .sort(),
        Sort::Int
    );
    assert!(read(&sig, json!({"kind":"ensures","predicate":integer})).is_err());
}

#[test]
fn structural_text_is_not_a_type_check() {
    let sig = first_byte();
    for expr in [
        "match result { None => True, Some(i) => False and missing == i }",
        "match result { Some(i) => True, None => i == 0 }",
        "match result { Some(needle) => True, None => True }",
        "match result { Some(x) => x, None => False }",
        "match result { Some(_) => True, Some(_) => False }",
        "match result { Some(_) => True, None => True } junk",
    ] {
        assert!(
            read(&sig, json!({"kind":"ensures","predicate":expr})).is_err(),
            "{expr}"
        );
    }
    let text = "match result { Some(v) => v >= 0, None => True }";
    for declaration in [
        "<T>(value: FixedInteger<T>, other: T) -> Option<T>",
        "(value: F80) -> Option<I16>",
    ] {
        let signature = llmlang_spg::parse_function_signature(&manifest(), declaration).unwrap();
        assert_eq!(
            read(&signature, json!({"kind":"ensures","predicate":text}))
                .unwrap_err()
                .code,
            "UnsupportedProfile"
        );
    }
}

#[test]
fn call_position_and_signature_context_are_checked_on_rebind() {
    let sig = first_byte();
    let source = "match result { Some(len) => len < len(bytes), None => True }";
    let typed = read(&sig, json!({"kind":"ensures","predicate":source})).unwrap();
    let args = operands(&typed.select(Constructor::Some).unwrap().expression, "<");
    assert_eq!(
        args[0].1,
        Expression::Variable {
            slot: 2,
            sort: Sort::Int
        }
    );
    assert_eq!(args[1].1, Expression::EntryLength { slot: 0 });
    let mut stale = manifest();
    stale.language_component_registry_digest = "0".repeat(64);
    assert!(TypedMatch::parse(&stale, &sig, source, Sort::Bool).is_err());
    let other = llmlang_spg::parse_function_signature(
        &manifest(),
        "(bytes: ByteSlice, needle: U8) -> Option<Bool>",
    )
    .unwrap();
    assert!(read(&other, json!({"kind":"ensures","predicate":source})).is_err());
}
