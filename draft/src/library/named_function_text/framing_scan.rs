//! The exact fixed-length and mode-selected framing scanners.
use crate::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison::*, Expression as E,
    LoopDirection, LoopMeasure, Place, ScalarBody, ScalarType::{Bool, Usize, U8},
    Statement as S,
};

pub(super) const HEX: &str = r#"{
    if slice::len(__input) != 64 { return false; }
    let mut __index: USize = 0;
    while __index < 64 {
        let __byte = __input[__index];
        if !(__byte >= b'0' && __byte <= b'9') && !(__byte >= b'a' && __byte <= b'f') { return false; }
        __index += 1;
    }
    true
}"#;

pub(super) const IDENTIFIER: &str = r#"{
    let __length = slice::len(__input);
    if __length == 0 || __length > 64 { return false; }
    let mut __index: USize = 0;
    while __index < __length {
        let __byte = __input[__index];
        if !(__byte >= b'A' && __byte <= b'Z') && !(__mixed && __byte >= b'a' && __byte <= b'z')
            && __byte != b'_' && !(__index > 0 && __byte >= b'0' && __byte <= b'9') {
            return false;
        }
        __index += 1;
    }
    true
}"#;

/// Preserve the source order and grouping of short-circuit predicates.
/// The identifier has a second parameter and a cached length before the counter.
pub fn body(identifier: bool) -> ScalarBody {
    let counter = if identifier { 3 } else { 1 };
    let var = |id| E::Binding { id };
    let word = |n: u8| E::Integer { ty: Usize, value: n.to_string() };
    let cmp = |operator, left, right| E::Compare { operator, left: Box::new(left), right: Box::new(right) };
    let byte = |operator, n: u8| cmp(operator, var(counter + 1), E::Integer { ty: U8, value: n.to_string() });
    let and = |left, right| E::LogicalAnd { left: Box::new(left), right: Box::new(right) };
    let not = |operand| E::LogicalNot { operand: Box::new(operand) };
    let range = |a, b| and(byte(GreaterOrEqual, a), byte(LessOrEqual, b));
    let reject = |condition| S::If {
        condition,
        then_branch: vec![S::Return { value: E::Bool { value: false } }],
        else_branch: vec![],
    };
    let length = E::SliceLen { operand: Box::new(var(0)) };
    let mut parameters =
        vec![BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }];
    let mut statements = vec![];
    let (bound, invalid) = if identifier {
        parameters.push(BodyType::Scalar(Bool));
        statements.push(S::Let { id: 2, ty: BodyType::Scalar(Usize), initializer: length });
        statements.push(reject(E::LogicalOr {
            left: Box::new(cmp(Equal, var(2), word(0))),
            right: Box::new(cmp(Greater, var(2), word(64))),
        }));
        let upper = range(65, 90);
        let lower = and(and(var(1), byte(GreaterOrEqual, 97)), byte(LessOrEqual, 122));
        let digit = and(and(cmp(Greater, var(counter), word(0)), byte(GreaterOrEqual, 48)), byte(LessOrEqual, 57));
        (var(2), and(and(and(not(upper), not(lower)), byte(NotEqual, 95)), not(digit)))
    } else {
        statements.push(reject(cmp(NotEqual, length, word(64))));
        (word(64), and(not(range(48, 57)), not(range(97, 102))))
    };
    statements.push(S::Let { id: counter, ty: BodyType::Scalar(Usize), initializer: word(0) });
    statements.push(S::While {
        condition: cmp(Less, var(counter), bound.clone()),
        measure: LoopMeasure { counter, bound, direction: LoopDirection::IncrementToBound },
        body: vec![
            S::Let {
                id: counter + 1,
                ty: BodyType::Scalar(U8),
                initializer: E::Index { base: Box::new(var(0)), index: Box::new(var(counter)) },
            },
            reject(invalid),
            S::Assign {
                place: Place::Local { id: counter },
                value: E::CheckedArithmetic {
                    operator: CheckedArithmetic::Add,
                    left: Box::new(var(counter)),
                    right: Box::new(word(1)),
                },
            },
        ],
    });
    statements.push(S::Return { value: E::Bool { value: true } });
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters,
        result: BodyType::Scalar(Bool),
        statements,
    }
}
