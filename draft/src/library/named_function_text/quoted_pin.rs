//! Canonical shape of the bootstrap's exact quoted 64-byte pin reader.
use crate::canonical_ast::{
    ArgumentRole, BodyType, BorrowRole, CheckedArithmetic, Comparison, DirectCall,
    DirectCallSignature, Expression as E, ScalarBody, ScalarType, Statement as S,
};

pub(super) const SOURCE: &str = r#"{
    let __length = slice::len(__input);
    let __at = call("__scanner", "__scan_contract", __input, __start, b"\"");
    if __at > __length || __length - __at < 65 || __input[__at + 64] != b'"' || &__input[__at..__at + 64] != __expected {
        return __length + 1;
    }
    __at + 65
}"#;

pub(super) fn body(scanner: DirectCall) -> ScalarBody {
    let size = BodyType::Scalar(ScalarType::Usize);
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    };
    let binding = |id| E::Binding { id };
    let size_literal = |value: u8| E::Integer {
        ty: ScalarType::Usize,
        value: value.to_string(),
    };
    let arithmetic = |operator, left, right| E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let at_plus = |count| arithmetic(CheckedArithmetic::Add, binding(4), size_literal(count));
    let compare = |operator, left, right| E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let or = |left, right| E::LogicalOr {
        left: Box::new(left),
        right: Box::new(right),
    };
    let window = E::RangeSlice {
        base: Box::new(binding(0)),
        start: Box::new(binding(4)),
        end: Some(Box::new(at_plus(64))),
    };
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![shared.clone(), size.clone(), shared.clone()],
        result: size.clone(),
        statements: vec![
            S::Let {
                id: 3,
                ty: size.clone(),
                initializer: E::SliceLen {
                    operand: Box::new(binding(0)),
                },
            },
            S::Let {
                id: 4,
                ty: size.clone(),
                initializer: E::DirectCall {
                    reference: scanner,
                    signature: DirectCallSignature::Borrowed {
                        parameters: vec![shared.clone(), size.clone(), shared],
                        argument_roles: vec![
                            ArgumentRole::Shared,
                            ArgumentRole::Value,
                            ArgumentRole::Shared,
                        ],
                        result: size,
                    },
                    arguments: vec![
                        binding(0),
                        binding(1),
                        E::ByteString {
                            bytes: vec![b'"'],
                            length: 1,
                        },
                    ],
                },
            },
            S::If {
                condition: or(
                    or(
                        or(
                            compare(Comparison::Greater, binding(4), binding(3)),
                            compare(
                                Comparison::Less,
                                arithmetic(CheckedArithmetic::Subtract, binding(3), binding(4)),
                                size_literal(65),
                            ),
                        ),
                        compare(
                            Comparison::NotEqual,
                            E::Index {
                                base: Box::new(binding(0)),
                                index: Box::new(at_plus(64)),
                            },
                            E::Integer {
                                ty: ScalarType::U8,
                                value: "34".into(),
                            },
                        ),
                    ),
                    compare(Comparison::NotEqual, window, binding(2)),
                ),
                then_branch: vec![S::Return {
                    value: arithmetic(CheckedArithmetic::Add, binding(3), size_literal(1)),
                }],
                else_branch: vec![],
            },
            S::Return { value: at_plus(65) },
        ],
    }
}
