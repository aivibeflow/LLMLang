use super::*;
use llmlang_spg::{
    canonical_ast::{
        verification_ir::terms::{Obligation, Sort as Vir, Term},
        Expression as E, ScalarType, Statement,
    },
    StagedFunctionRule,
};

fn from_record(sig: &FunctionSignature, text: &str) -> TypedMatch {
    let parent = "a".repeat(64);
    let record = |source| {
        let rule = json!({"kind":"ensures", "predicate":source});
        let bytes = StagedFunctionRule::new(&parent, &rule).unwrap().encode();
        StagedFunctionRule::decode(&parent, &bytes).unwrap()
    };
    let records = [record("True"), record(text)];
    let m = manifest();
    let typed = TypedMatch::from_occurrence(&m, sig, &records, 1).unwrap();
    assert_eq!(
        typed.origin().unwrap(),
        (&m, sig, 1, records[1].encode().as_slice())
    );
    assert!(TypedMatch::from_occurrence(&m, sig, &records, 2).is_err());
    typed
}

fn symbol(q: &Term, name: &str) -> bool {
    (q.op == "symbol" && q.atom == name) || q.args.iter().any(|t| symbol(t, name))
}

#[test]
fn memory_ast_keeps_three_operand_demands_inside_the_first_guard() {
    let (ast, other) = loop_edges::fixture();
    let sig = first_byte();
    let text = "match result { Some(i) => False and needle == 1 and i < len(bytes), None => True or needle != 2 or len(bytes) == 0 }";
    let typed = from_record(&sig, text);
    let jobs = typed.definedness(&ast).unwrap();
    assert!(typed.definedness(&other).is_err());
    assert!(TypedMatch::parse(&manifest(), &sig, text, Sort::Bool)
        .unwrap()
        .definedness(&ast)
        .is_err());
    let [(Constructor::Some, hit, some), (Constructor::None, miss, none)] = &jobs else {
        panic!()
    };
    assert_eq!(
        some.declarations(),
        &[
            ("len0".into(), Vir::Int),
            ("arg1".into(), Vir::Int),
            ("payload".into(), Vir::Int)
        ]
    );
    assert_eq!(none.declarations(), &some.declarations()[..2]);
    assert_eq!(some.premises()[0].args[1].args[1].atom, u64::MAX);
    assert_eq!(some.premises()[1].args[1].args[1].atom, 255);
    assert!(symbol(hit, "payload") && !symbol(miss, "payload"));
    for (value, query, first, second) in [(hit, some, false, "eq"), (miss, none, true, "not")] {
        assert_eq!(
            Obligation::decode(&query.encode().unwrap()).unwrap(),
            *query
        );
        assert_eq!(query.violation().op, "not");
        let outer = &query.violation().args[0].args[1];
        assert_eq!(outer.op, "implies");
        let guard = |t: &Term| {
            if first {
                assert_eq!(t.op, "not");
                t.args[0].clone()
            } else {
                t.clone()
            }
        };
        assert_eq!(guard(&outer.args[0]).atom, first);
        let inner = &outer.args[1].args[1];
        assert_eq!(inner.op, "implies");
        assert_eq!(guard(&inner.args[0]), value.args[1]);
        assert_eq!(value.args[1].op, second);
        assert!(symbol(&inner.args[1], "len0"));
    }
    // No inference from implementation exits, even with no Some return.
    let mut no_hit = ast.clone();
    no_hit.body.statements = vec![Statement::Return {
        value: E::OptionNone {
            payload: ScalarType::Usize,
        },
    }];
    assert_eq!(typed.definedness(&no_hit).unwrap(), jobs);
}

#[test]
fn same_spelling_resolves_to_distinct_result_payloads() {
    let sig = llmlang_spg::parse_function_signature(
        &manifest(),
        r#"(enabled: Bool) -> "Result<Bool, I32>""#,
    )
    .unwrap();
    let mut ast = loop_edges::fixture().0;
    ast.body.parameters = vec![BodyType::Scalar(ScalarType::Bool)];
    ast.body.result = parse_unified_body_type_annotation_in("Result<Bool, I32>", &[]).unwrap();
    ast.body.statements = vec![Statement::Return {
        value: E::Ok {
            operand: Box::new(E::Binding { id: 0 }),
        },
    }];
    ast.validate().unwrap();
    let typed = from_record(
        &sig,
        "match result { Ok(x) => x and enabled, Err(x) => x < 0 }",
    );
    let [(Constructor::Ok, ok, q1), (Constructor::Err, err, q2)] = typed.definedness(&ast).unwrap()
    else {
        panic!()
    };
    assert_eq!(ok.args[0], Term::symbol("payload", Vir::Bool));
    assert_eq!(err.args[0], Term::symbol("payload", Vir::Int));
    assert_eq!(q2.premises()[0].args[0].args[0].atom, i32::MIN);
    assert!(q1.premises().is_empty());
    assert!(err.validate_in(&q1).is_err());
}

#[test]
fn unsupported_even_in_a_skipped_operand() {
    let ast = loop_edges::fixture().0;
    for expr in [
        "quotient(i, 0) == 0",
        "i * needle == 0",
        "i == 18446744073709551616",
    ] {
        let text = format!("match result {{ Some(i) => True or {expr}, None => True }}");
        assert_eq!(
            from_record(&first_byte(), &text)
                .definedness(&ast)
                .unwrap_err()
                .code,
            "UnsupportedProfile"
        );
    }
}

#[test]
fn bare_len_stays_a_scalar_in_the_shared_frontend() {
    let m = manifest();
    let sig =
        llmlang_spg::parse_function_signature(&m, "(bytes: ByteSlice, len: U8) -> Option<USize>")
            .unwrap();
    let typed = from_record(
        &sig,
        "match result { Some(i) => i < len(bytes), None => len == 0 }",
    );
    let [(_, hit, _), (_, miss, _)] = typed.definedness(&loop_edges::fixture().0).unwrap();
    assert!(symbol(&hit, "len0") && symbol(&miss, "arg1"));
    let effect_sig =
        llmlang_spg::parse_function_signature(&m, r#"(dst: "&mut [U8]", len: USize) -> USize"#)
            .unwrap();
    let blocks = [
        Block(Success, "len < len(dst)", &[]),
        Block(Success, "len >= len(dst)", &[]),
    ];
    assert_eq!(
        stage(&"b".repeat(64), &effect_sig, &[], &blocks)
            .unwrap()
            .len(),
        2
    );
}
