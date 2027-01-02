use super::*;
use crate::canonical_ast::{
    AuthoredExpression as A, AuthoredStatement as St, ScalarBody, ScalarError, AST_ENCODING_VERSION,
};
use ScalarType::{Bool, I32, U8};

fn fixture(result: &str, rows: Vec<St>) -> (AstEnvelope, FunctionSignature) {
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let sig = crate::parse_function_signature(
        &manifest,
        &format!("(flag: Bool, byte: U8, code: I32) -> {result}"),
    )
    .unwrap();
    let body = ScalarBody::normalize(
        &[
            ("flag".into(), Ty::Scalar(Bool)),
            ("byte".into(), Ty::Scalar(U8)),
            ("code".into(), Ty::Scalar(I32)),
        ],
        parse_unified_body_type_annotation_in(result.trim_matches('"'), &[]).unwrap(),
        &rows,
    )
    .unwrap();
    (
        AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body,
        },
        sig,
    )
}
fn name(s: &str) -> A {
    A::Name(s.into())
}
fn some(e: A) -> St {
    St::Return(A::SomeInteger {
        payload: U8,
        operand: Box::new(e),
    })
}
fn branch(a: St) -> St {
    St::If {
        condition: name("flag"),
        then_branch: vec![a],
        else_branch: vec![],
    }
}

#[test]
fn early_some_zero_and_absence_are_distinct() {
    let (ast, mut sig) = fixture(
        "Option<U8>",
        vec![
            branch(some(A::Integer {
                ty: U8,
                value: "0".into(),
            })),
            St::Return(A::OptionNone { payload: U8 }),
        ],
    );
    let view = project(&ast, &sig).unwrap();
    let [hit, miss] = view.exits.as_slice() else {
        panic!()
    };
    assert_eq!(
        hit.value,
        Returned::Some(Scalar {
            ty: U8,
            term: Term::integer(0)
        })
    );
    assert_eq!(miss.value, Returned::None);
    assert_eq!(hit.conditions, [Term::symbol("arg0", Sort::Bool)]);
    assert_eq!(miss.conditions, [negated(hit.conditions[0].clone())]);
    sig.typed["parameters"][1]["type"] = "I32".into();
    assert!(project(&ast, &sig).is_err());
}

#[test]
fn false_payload_and_result_error_are_values_but_fail_is_unsupported() {
    let (ast, sig) = fixture(
        "Option<Bool>",
        vec![St::Return(A::Some {
            operand: Box::new(A::Bool(false)),
        })],
    );
    let Returned::Some(v) = &project(&ast, &sig).unwrap().exits[0].value else {
        panic!()
    };
    assert_eq!(v.term.atom, false);
    let ok = St::Return(A::Ok {
        operand: Box::new(name("flag")),
    });
    let (ast, sig) = fixture(
        "\"Result<Bool, I32>\"",
        vec![
            branch(St::Return(A::Err {
                operand: Box::new(name("code")),
            })),
            ok.clone(),
        ],
    );
    let view = project(&ast, &sig).unwrap();
    assert_eq!(
        view.exits[0].value,
        Returned::Err(Scalar {
            ty: I32,
            term: Term::symbol("arg2", Sort::Int)
        })
    );
    assert!(matches!(view.exits[1].value, Returned::Ok(_)));
    let (ast, sig) = fixture(
        "\"Result<Bool, I32>\"",
        vec![branch(St::Fail(ScalarError::InvalidInput)), ok],
    );
    assert!(project(&ast, &sig).is_err());
}

#[test]
fn reject_computed_try_input_and_wrong_result_type() {
    let (ast, mut sig) = fixture(
        "Option<U8>",
        vec![some(A::Try {
            operand: Box::new(A::SomeInteger {
                payload: U8,
                operand: Box::new(name("byte")),
            }),
        })],
    );
    ast.validate().unwrap();
    assert!(project(&ast, &sig).is_err());
    let (good, _) = fixture("Option<U8>", vec![some(name("byte"))]);
    sig.typed["result"] = "Option<I32>".into();
    assert!(project(&good, &sig).is_err());
}

#[test]
fn reversed_match_uses_constructor_and_scoped_binding_ids() {
    use crate::canonical_ast::{AuthoredMatchArm as Arm, AuthoredPattern as Pat};
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let sig = crate::parse_function_signature(
        &manifest,
        r#"(input: "Result<Bool, I32>") -> "Result<Bool, I32>""#,
    )
    .unwrap();
    let ty = Ty::Result(Box::new(Ty::Scalar(Bool)), Box::new(Ty::Scalar(I32)));
    let local = || Box::new(Pat::Binding("item".into()));
    let mut arms = vec![
        Arm {
            pattern: Pat::Err(local()),
            guard: None,
            statements: vec![St::Return(A::Err {
                operand: Box::new(name("item")),
            })],
        },
        Arm {
            pattern: Pat::Ok(local()),
            guard: None,
            statements: vec![St::Return(A::Ok {
                operand: Box::new(name("item")),
            })],
        },
    ];
    let inspect = |arms| {
        let body = ScalarBody::normalize(
            &[("input".into(), ty.clone())],
            ty.clone(),
            &[St::Match {
                scrutinee: name("input"),
                arms,
            }],
        )
        .unwrap();
        project(
            &AstEnvelope {
                encoding_version: AST_ENCODING_VERSION,
                body,
            },
            &sig,
        )
        .unwrap()
        .exits
    };
    let reversed = inspect(arms.clone());
    arms.reverse();
    assert_eq!(reversed, inspect(arms));
    assert_eq!(
        reversed[0].value,
        Returned::Ok(Scalar {
            ty: Bool,
            term: Term::symbol("arg0_success", Sort::Bool)
        })
    );
    assert_eq!(
        reversed[1].value,
        Returned::Err(Scalar {
            ty: I32,
            term: Term::symbol("arg0_error", Sort::Int)
        })
    );
}
