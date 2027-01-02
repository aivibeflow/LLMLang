//! Exact read-only comparator and signature-table search from SPG framing.
use crate::canonical_ast::{
    ArgumentRole::Shared, BodyType, BorrowRole, CheckedArithmetic as Arithmetic, Comparison,
    DirectCall, DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, Place,
    ScalarBody, ScalarType::{I32, Usize, U8}, Statement as S,
};

pub(super) const ORDER: &str = r#"{
    let __a_length = slice::len(__left);
    let __b_length = slice::len(__right);
    let __length = if __a_length < __b_length { __a_length } else { __b_length };
    let mut __at: USize = 0;
    while __at < __length {
        if __left[__at] < __right[__at] { return -1; }
        if __left[__at] > __right[__at] { return 1; }
        __at += 1;
    }
    if __a_length < __b_length { -1 } else if __a_length > __b_length { 1 } else { 0 }
}"#;

pub(super) const SEARCH: &str = r#"{
    let mut __low: USize = 0;
    let mut __high = slice::len(__signatures) / 64;
    while __low < __high {
        let __middle = __low + (__high - __low) / 2;
        let __start = __middle * 64;
        let __order = call("__byte_order", "__scan_contract", &__signatures[__start..__start + 64], __key);
        if __order < 0 {
            __low = __middle + 1;
        } else if __order > 0 {
            __high = __middle;
        } else {
            return true;
        }
    }
    false
}"#;

fn shared_bytes() -> BodyType {
    BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }
}

fn binding(id: u32) -> E { E::Binding { id } }

fn word(value: u8) -> E {
    E::Integer { ty: Usize, value: value.to_string() }
}

fn signed(value: i8) -> E {
    E::Integer { ty: I32, value: value.to_string() }
}

fn length(id: u32) -> E {
    E::SliceLen { operand: Box::new(binding(id)) }
}

fn math(operator: Arithmetic, left: E, right: E) -> E {
    E::CheckedArithmetic { operator, left: Box::new(left), right: Box::new(right) }
}

fn compare(operator: Comparison, left: E, right: E) -> E {
    E::Compare { operator, left: Box::new(left), right: Box::new(right) }
}

fn bind(id: u32, ty: BodyType, initializer: E) -> S {
    S::Let { id, ty, initializer }
}

fn returned(value: E) -> S { S::Return { value } }

fn assign(id: u32, value: E) -> S { S::Assign { place: Place::Local { id }, value } }

fn branch(condition: E, yes: S, no: Option<S>) -> S {
    S::If { condition, then_branch: vec![yes], else_branch: no.into_iter().collect() }
}

fn body(result: BodyType, statements: Vec<S>) -> ScalarBody {
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![shared_bytes(), shared_bytes()],
        result,
        statements,
    }
}

pub(super) fn order_body() -> ScalarBody {
    let size = BodyType::Scalar(Usize);
    let join = |id| S::TempLet { id: 1 << 31, ty: size.clone(), initializer: binding(id) };
    let shorter = compare(Comparison::Less, binding(2), binding(3));
    let longer = compare(Comparison::Greater, binding(2), binding(3));
    let byte = |id| E::Index { base: Box::new(binding(id)), index: Box::new(binding(5)) };
    let left_is = |op| compare(op, byte(0), byte(1));
    let by_length = branch(longer, returned(signed(1)), Some(returned(signed(0))));
    body(BodyType::Scalar(I32), vec![
        bind(2, size.clone(), length(0)),
        bind(3, size.clone(), length(1)),
        branch(shorter.clone(), join(2), Some(join(3))),
        bind(4, size.clone(), binding(1 << 31)),
        bind(5, size, word(0)),
        S::While {
            condition: compare(Comparison::Less, binding(5), binding(4)),
            measure: LoopMeasure { counter: 5, bound: binding(4), direction: LoopDirection::IncrementToBound },
            body: vec![
                branch(left_is(Comparison::Less), returned(signed(-1)), None),
                branch(left_is(Comparison::Greater), returned(signed(1)), None),
                assign(5, math(Arithmetic::Add, binding(5), word(1))),
            ],
        },
        branch(shorter, returned(signed(-1)), Some(by_length)),
    ])
}

pub(super) fn search_body(reference: DirectCall) -> ScalarBody {
    let size = BodyType::Scalar(Usize);
    let interval = math(Arithmetic::Subtract, binding(3), binding(2));
    let window = E::RangeSlice {
        base: Box::new(binding(0)),
        start: Box::new(binding(5)),
        end: Some(Box::new(math(Arithmetic::Add, binding(5), word(64)))),
    };
    let compare_window = E::DirectCall {
        reference,
        signature: DirectCallSignature::Borrowed {
            parameters: vec![shared_bytes(), shared_bytes()],
            argument_roles: vec![Shared, Shared],
            result: BodyType::Scalar(I32),
        },
        arguments: vec![window, binding(1)],
    };
    body(BodyType::Scalar(crate::canonical_ast::ScalarType::Bool), vec![
        bind(2, size.clone(), word(0)),
        bind(3, size.clone(), math(Arithmetic::Divide, length(0), word(64))),
        S::While {
            condition: compare(Comparison::Less, binding(2), binding(3)),
            measure: LoopMeasure { counter: 2, bound: binding(3), direction: LoopDirection::ShrinkMidpointInterval },
            body: vec![
                bind(4, size.clone(), math(Arithmetic::Add, binding(2), math(Arithmetic::Divide, interval, word(2)))),
                bind(5, size, math(Arithmetic::Multiply, binding(4), word(64))),
                bind(6, BodyType::Scalar(I32), compare_window),
                branch(compare(Comparison::Less, binding(6), signed(0)),
                       assign(2, math(Arithmetic::Add, binding(4), word(1))),
                       Some(branch(compare(Comparison::Greater, binding(6), signed(0)),
                                   assign(3, binding(4)), Some(returned(E::Bool { value: true }))))),
            ],
        },
        returned(E::Bool { value: false }),
    ])
}
