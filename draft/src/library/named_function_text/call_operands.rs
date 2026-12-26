//! Canonical projection of the compiler's three-byte call-operand writer.
use crate::canonical_ast::{
    ArgumentRole::{self, Shared, Value}, BodyType, BorrowRole, CheckedArithmetic::Add,
    Comparison::{self, Equal, Less, LessOrEqual, NotEqual}, DirectCall, DirectCallSignature,
    Expression as E, LoopDirection, LoopMeasure, Place, ScalarBody,
    ScalarType::{self, Bool, Usize, U8}, Statement as S, TEMPORARY_ID_BASE,
};

pub(super) const SOURCE: &str = r#"{
    let __length = slice::len(__input);
    if slice::len(__result) != 3 {
        return false;
    }
    let mut __at = call("__scanner", "__scan_contract", __input, 0, b"{");
    __at = call("__scanner", "__scan_contract", __input, __at, b"let");
    __at = call("__scanner", "__scan_contract", __input, __at, b"delta");
    __at = call("__scanner", "__scan_contract", __input, __at, b"=");
    __at = call("__scanner", "__scan_contract", __input, __at, b"call");
    __at = call("__scanner", "__scan_contract", __input, __at, b"(");
    __at = call("__quoted", "__scan_contract", __input, __at, __implementation);
    __at = call("__scanner", "__scan_contract", __input, __at, b",");
    __at = call("__quoted", "__scan_contract", __input, __at, __contract);
    __at = call("__scanner", "__scan_contract", __input, __at, b",");
    let mut __argument: USize = 0;
    while __argument < 2 {
        let __left = call("__scanner", "__scan_contract", __input, __at, b"left");
        if __left <= __length {
            __result[__argument] = 0;
            __at = __left;
        } else {
            __result[__argument] = 1;
            __at = call("__scanner", "__scan_contract", __input, __at, b"right");
        }
        let __delimiter = if __argument == 0 { &b","[..] } else { &b")"[..] };
        __at = call("__scanner", "__scan_contract", __input, __at, __delimiter);
        __argument += 1;
    }
    __at = call("__scanner", "__scan_contract", __input, __at, b";");
    __at = call("__scanner", "__scan_contract", __input, __at, b"return");
    __at = call("__scanner", "__scan_contract", __input, __at, b"delta");
    let __op = call("__binary_operator", "__scan_contract", __input, __at);
    __result[2] = __op;
    __at = call("__scanner", "__scan_contract", __input, __at, &[__op][..]);
    __at = call("__scanner", "__scan_contract", __input, __at, b"1_i32");
    __at = call("__scanner", "__scan_contract", __input, __at, b";");
    __at = call("__scanner", "__scan_contract", __input, __at, b"}");
    __at = call("__scanner", "__scan_contract", __input, __at, b"");
    __op != 0 && __at == __length
}"#;

fn var(id: u32) -> E { E::Binding { id } }

fn byte(value: u8) -> E {
    E::Integer { ty: U8, value: value.to_string() }
}

fn slice() -> BodyType {
    BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }
}

fn literal(bytes: &[u8]) -> E {
    E::ByteString { bytes: bytes.to_vec(), length: bytes.len() as u64 }
}

fn compare(operator: Comparison, left: E, right: E) -> E {
    E::Compare { operator, left: Box::new(left), right: Box::new(right) }
}

fn length(id: u32) -> S {
    local(id, E::SliceLen { operand: Box::new(var(0)) })
}

fn direct(reference: DirectCall, parameters: Vec<BodyType>, argument_roles: Vec<ArgumentRole>,
          result: ScalarType, arguments: Vec<E>) -> E {
    E::DirectCall {
        reference, signature: DirectCallSignature::Borrowed { parameters, argument_roles,
            result: BodyType::Scalar(result) },
        arguments,
    }
}

fn word(value: u8) -> E {
    E::Integer {
        ty: Usize,
        value: value.to_string(),
    }
}

fn local(id: u32, initializer: E) -> S {
    S::Let {
        id,
        ty: BodyType::Scalar(Usize),
        initializer,
    }
}

fn assign(id: u32, value: E) -> S {
    S::Assign {
        place: Place::Local { id },
        value,
    }
}

fn write(result: u32, index: E, value: E) -> S {
    S::Assign {
        place: Place::Element {
            base: Box::new(var(result)),
            index: Box::new(index),
        },
        value,
    }
}

fn begin(result: u32, len: u32, at: u32, scan: &impl Fn(E, E) -> E) -> Vec<S> {
    let size = E::SliceLen {
        operand: Box::new(var(result)),
    };
    vec![
        length(len),
        S::If {
            condition: compare(NotEqual, size, word(3)),
            then_branch: vec![S::Return {
                value: E::Bool { value: false },
            }],
            else_branch: vec![],
        },
        local(at, scan(word(0), literal(b"{"))),
    ]
}

fn counted(counter: u32, bound: u8, mut body: Vec<S>) -> S {
    body.push(assign(
        counter,
        E::CheckedArithmetic {
            operator: Add,
            left: Box::new(var(counter)),
            right: Box::new(word(1)),
        },
    ));
    S::While {
        condition: compare(Less, var(counter), word(bound)),
        body,
        measure: LoopMeasure {
            counter,
            bound: word(bound),
            direction: LoopDirection::IncrementToBound,
        },
    }
}

fn scan_alternatives(result: u32, len: u32, at: u32, slot: u32, first: u32, tokens: [&[u8]; 2], scan: &impl Fn(E, E) -> E) -> [S; 2] {
    [
        local(first, scan(var(at), literal(tokens[0]))),
        S::If {
            condition: compare(LessOrEqual, var(first), var(len)),
            then_branch: vec![write(result, var(slot), byte(0)), assign(at, var(first))],
            else_branch: vec![write(result, var(slot), byte(1)), assign(at, scan(var(at), literal(tokens[1])))],
        },
    ]
}

fn delimiters(slot: u32, at: u32, delimiter: u32, first: &[u8], second: &[u8], scan: &impl Fn(E, E) -> E) -> [S; 3] {
    let joined = TEMPORARY_ID_BASE;
    let arm = |token| {
        vec![S::TempLet {
            id: joined,
            ty: slice(),
            initializer: literal(token),
        }]
    };
    [
        S::If {
            condition: compare(Equal, var(slot), word(0)),
            then_branch: arm(first),
            else_branch: arm(second),
        },
        S::Let {
            id: delimiter,
            ty: slice(),
            initializer: var(joined),
        },
        assign(at, scan(var(at), var(delimiter))),
    ]
}

fn mutable_result() -> BodyType {
    BodyType::Sequence {
        element: Box::new(BodyType::Scalar(U8)),
        role: BorrowRole::Exclusive,
    }
}

/// Project the checked source shape while retaining all three exact callees.
pub(super) fn body(scanner: DirectCall, quoted_pin: DirectCall, operator_pin: DirectCall) -> ScalarBody {
    let scan = |start, token| direct(scanner.clone(), vec![slice(), BodyType::Scalar(Usize), slice()],
        vec![Shared, Value, Shared], Usize, vec![var(0), start, token]);
    let advance = |at, bytes: &[u8]| assign(at, scan(var(at), literal(bytes)));
    let [implementation, contract, result, len, at, argument, left, delimiter, op] =
        [1, 2, 3, 4, 5, 6, 7, 8, 9];
    let quoted = |expected| E::DirectCall {
        reference: quoted_pin.clone(),
        signature: DirectCallSignature::Borrowed {
            parameters: vec![slice(), BodyType::Scalar(Usize), slice()],
            argument_roles: vec![Shared, Value, Shared],
            result: BodyType::Scalar(Usize),
        },
        arguments: vec![var(0), var(at), var(expected)],
    };
    let operator = E::DirectCall {
        reference: operator_pin,
        signature: DirectCallSignature::Borrowed {
            parameters: vec![slice(), BodyType::Scalar(Usize)],
            argument_roles: vec![Shared, Value],
            result: BodyType::Scalar(U8),
        },
        arguments: vec![var(0), var(at)],
    };

    let mut statements = begin(result, len, at, &scan);
    for token in [b"let".as_slice(), b"delta", b"=", b"call", b"("] {
        statements.push(advance(at, token));
    }
    statements.extend([
        assign(at, quoted(implementation)),
        advance(at, b","),
        assign(at, quoted(contract)),
        advance(at, b","),
        local(argument, word(0)),
    ]);

    let mut arguments = scan_alternatives(result, len, at, argument, left, [b"left", b"right"], &scan).to_vec();
    arguments.extend(delimiters(argument, at, delimiter, b",", b")", &scan));
    statements.push(counted(argument, 2, arguments));
    statements.extend([
        advance(at, b";"),
        advance(at, b"return"),
        advance(at, b"delta"),
        S::Let {
            id: op,
            ty: BodyType::Scalar(U8),
            initializer: operator,
        },
        write(result, word(2), var(op)),
        assign(
            at,
            scan(
                var(at),
                E::ArrayLiteral {
                    length: 1,
                    elements: vec![var(op)],
                },
            ),
        ),
    ]);
    for token in [b"1_i32".as_slice(), b";", b"}", b""] {
        statements.push(advance(at, token));
    }
    statements.push(S::Return {
        value: E::LogicalAnd {
            left: Box::new(compare(NotEqual, var(op), byte(0))),
            right: Box::new(compare(Equal, var(at), var(len))),
        },
    });
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(), slice(), slice(), mutable_result()],
        result: BodyType::Scalar(Bool),
        statements,
    }
}
