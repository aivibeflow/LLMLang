//! Canonical projection of the bootstrap's bounded decimal operand reader.
use crate::canonical_ast::{
    ArgumentRole, BodyType, BorrowRole, CheckedArithmetic, Comparison, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, Place, ScalarBody,
    ScalarType, Statement as S, WordType,
};

pub(super) const SOURCE: &str = r#"{
    let __length = slice::len(__input);
    if slice::len(__result) != 4 {
        return __length + 1;
    }
    let __first = call("__scanner", "__scan_contract", __input, __start, b"");
    let mut __at = __first;
    let mut __value = 0_u64;
    while __at < __length {
        let __byte = __input[__at];
        if __byte < b'0' || __byte > b'9' {
            break;
        }
        __value = __value * 10 + ((__byte - b'0') as U64);
        if __value > 2_147_483_647 {
            return __length + 1;
        }
        __at += 1;
    }
    if __at == __first || (__at - __first > 1 && __input[__first] == b'0') {
        return __length + 1;
    }
    let __end = call("__scanner", "__scan_contract", __input, __at, b"_i32");
    if __end > __length || __end != __at + 4 {
        return __length + 1;
    }
    __result[0] = (__value >> 24) as U8;
    __result[1] = (__value >> 16) as U8;
    __result[2] = (__value >> 8) as U8;
    __result[3] = __value as U8;
    __end
}"#;

pub(super) fn body(reference: DirectCall) -> ScalarBody {
    use CheckedArithmetic::{Add, Multiply, Subtract};
    use Comparison::{Equal, Greater, Less, NotEqual};
    use ScalarType::{Usize, U64, U8};

    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(U8)),
        role: BorrowRole::Shared,
    };
    let exclusive = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(U8)),
        role: BorrowRole::Exclusive,
    };
    let size = BodyType::Scalar(Usize);
    let binding = |id| E::Binding { id };
    let integer = |ty, value: u64| E::Integer {
        ty,
        value: value.to_string(),
    };
    let word = |value| integer(Usize, value);
    let byte = |value: u8| integer(U8, u64::from(value));
    let len = |id| E::SliceLen {
        operand: Box::new(binding(id)),
    };
    let index = |id| E::Index {
        base: Box::new(binding(0)),
        index: Box::new(binding(id)),
    };
    let arithmetic = |operator, left, right| E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let compare = |operator, left, right| E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let either = |left, right| E::LogicalOr {
        left: Box::new(left),
        right: Box::new(right),
    };
    let assign = |id, value| S::Assign {
        place: Place::Local { id },
        value,
    };
    let local = |id, ty, initializer| S::Let {
        id,
        ty: BodyType::Scalar(ty),
        initializer,
    };
    let guard = |condition, statement| S::If {
        condition,
        then_branch: vec![statement],
        else_branch: Vec::new(),
    };
    let reject = || S::Return {
        value: arithmetic(Add, binding(3), word(1)),
    };
    let scan = |start, token: &[u8]| E::DirectCall {
        reference: reference.clone(),
        signature: DirectCallSignature::Borrowed {
            parameters: vec![shared.clone(), size.clone(), shared.clone()],
            argument_roles: vec![
                ArgumentRole::Shared,
                ArgumentRole::Value,
                ArgumentRole::Shared,
            ],
            result: size.clone(),
        },
        arguments: vec![
            binding(0),
            start,
            E::ByteString {
                bytes: token.to_vec(),
                length: token.len() as u64,
            },
        ],
    };
    let accumulate = arithmetic(
        Add,
        arithmetic(Multiply, binding(6), integer(U64, 10)),
        E::WordCast {
            source: WordType::U8,
            target: WordType::U64,
            operand: Box::new(arithmetic(Subtract, binding(7), byte(b'0'))),
        },
    );
    let leading_zero = E::LogicalAnd {
        left: Box::new(compare(
            Greater,
            arithmetic(Subtract, binding(5), binding(4)),
            word(1),
        )),
        right: Box::new(compare(Equal, index(4), byte(b'0'))),
    };
    let mut statements = vec![
        local(3, Usize, len(0)),
        guard(compare(NotEqual, len(2), word(4)), reject()),
        local(4, Usize, scan(binding(1), b"")),
        local(5, Usize, binding(4)),
        local(6, U64, integer(U64, 0)),
        S::While {
            condition: compare(Less, binding(5), binding(3)),
            measure: LoopMeasure {
                counter: 5,
                bound: binding(3),
                direction: LoopDirection::IncrementToBound,
            },
            body: vec![
                local(7, U8, index(5)),
                guard(
                    either(
                        compare(Less, binding(7), byte(b'0')),
                        compare(Greater, binding(7), byte(b'9')),
                    ),
                    S::Break,
                ),
                assign(6, accumulate),
                guard(
                    compare(Greater, binding(6), integer(U64, i32::MAX as u64)),
                    reject(),
                ),
                assign(5, arithmetic(Add, binding(5), word(1))),
            ],
        },
        guard(
            either(compare(Equal, binding(5), binding(4)), leading_zero),
            reject(),
        ),
        local(8, Usize, scan(binding(5), b"_i32")),
        guard(
            either(
                compare(Greater, binding(8), binding(3)),
                compare(NotEqual, binding(8), arithmetic(Add, binding(5), word(4))),
            ),
            reject(),
        ),
    ];
    for (offset, count) in [24, 16, 8, 0].into_iter().enumerate() {
        let value = if count == 0 {
            binding(6)
        } else {
            E::WordShift {
                left_shift: false,
                operand: Box::new(binding(6)),
                count,
            }
        };
        statements.push(S::Assign {
            place: Place::Element {
                base: Box::new(binding(2)),
                index: Box::new(word(offset as u64)),
            },
            value: E::WordCast {
                source: WordType::U64,
                target: WordType::U8,
                operand: Box::new(value),
            },
        });
    }
    statements.push(S::Return { value: binding(8) });
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![shared, size.clone(), exclusive],
        result: size,
        statements,
    }
}
