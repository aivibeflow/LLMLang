//! Canonical operator selection and cursor progression in the project-call route.
use crate::canonical_ast::{
    ArgumentRole::{Shared, Value},
    BodyType, BorrowRole, Comparison, DirectCall, DirectCallSignature, Expression as E,
    Place, ScalarBody, ScalarType::{Usize, U8}, Statement as S,
};

pub(super) const OPERATOR: &str = r#"{
    let __length = slice::len(__input);
    if call("__scanner", "__scan_contract", __input, __start, b"+") <= __length { b'+' }
    else if call("__scanner", "__scan_contract", __input, __start, b"-") <= __length { b'-' }
    else if call("__scanner", "__scan_contract", __input, __start, b"*") <= __length { b'*' }
    else { 0 }
}"#;

pub(super) const BINARY: &str = r#"{
    let mut __at = call("__scanner", "__scan_contract", __input, 0, b"{");
    __at = call("__scanner", "__scan_contract", __input, __at, b"return");
    __at = call("__scanner", "__scan_contract", __input, __at, b"left");
    let __op = call("__binary_operator", "__scan_contract", __input, __at);
    __at = call("__scanner", "__scan_contract", __input, __at, &[__op][..]);
    __at = call("__scanner", "__scan_contract", __input, __at, b"right");
    __at = call("__scanner", "__scan_contract", __input, __at, b";");
    __at = call("__scanner", "__scan_contract", __input, __at, b"}");
    __at = call("__scanner", "__scan_contract", __input, __at, b"");
    if __at == slice::len(__input) { __op } else { 0 }
}"#;

fn bytes() -> BodyType {
    BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }
}

fn binding(id: u32) -> E { E::Binding { id } }

fn integer(ty: crate::canonical_ast::ScalarType, value: u8) -> E {
    E::Integer { ty, value: value.to_string() }
}

fn length() -> E { E::SliceLen { operand: Box::new(binding(0)) } }

fn literal(value: &[u8]) -> E {
    E::ByteString { length: value.len() as u64, bytes: value.to_vec() }
}

fn returned(value: E) -> S { S::Return { value } }

fn scan(scanner: &DirectCall, offset: E, token: E) -> E {
    E::DirectCall {
        reference: scanner.clone(),
        signature: DirectCallSignature::Borrowed {
            parameters: vec![bytes(), BodyType::Scalar(Usize), bytes()],
            argument_roles: vec![Shared, Value, Shared],
            result: BodyType::Scalar(Usize),
        },
        arguments: vec![binding(0), offset, token],
    }
}

pub(super) fn operator(scanner: &DirectCall) -> ScalarBody {
    let mut choice = returned(integer(U8, 0));
    for symbol in [b'+', b'-', b'*'].into_iter().rev() {
        choice = S::If {
            condition: E::Compare {
                operator: Comparison::LessOrEqual,
                left: Box::new(scan(scanner, binding(1), literal(&[symbol]))),
                right: Box::new(binding(2)),
            },
            then_branch: vec![returned(integer(U8, symbol))],
            else_branch: vec![choice],
        };
    }
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![bytes(), BodyType::Scalar(Usize)],
        result: BodyType::Scalar(U8),
        statements: vec![S::Let { id: 2, ty: BodyType::Scalar(Usize), initializer: length() }, choice],
    }
}

pub(super) fn binary(scanner: &DirectCall, operator: DirectCall) -> ScalarBody {
    let advance = |token| S::Assign {
        place: Place::Local { id: 1 }, value: scan(scanner, binding(1), token),
    };
    let statements = vec![
        S::Let { id: 1, ty: BodyType::Scalar(Usize), initializer: scan(scanner, integer(Usize, 0), literal(b"{")) },
        advance(literal(b"return")),
        advance(literal(b"left")),
        S::Let { id: 2, ty: BodyType::Scalar(U8), initializer: E::DirectCall {
            reference: operator,
            signature: DirectCallSignature::Borrowed {
                parameters: vec![bytes(), BodyType::Scalar(Usize)],
                argument_roles: vec![Shared, Value],
                result: BodyType::Scalar(U8),
            },
            arguments: vec![binding(0), binding(1)],
        }},
        advance(E::ArrayLiteral { length: 1, elements: vec![binding(2)] }),
        advance(literal(b"right")),
        advance(literal(b";")),
        advance(literal(b"}")),
        advance(literal(b"")),
        S::If {
            condition: E::Compare {
                operator: Comparison::Equal, left: Box::new(binding(1)), right: Box::new(length()),
            },
            then_branch: vec![returned(binding(2))],
            else_branch: vec![returned(integer(U8, 0))],
        },
    ];
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![bytes()],
        result: BodyType::Scalar(U8),
        statements,
    }
}
