//! The shipped read-only UTF-8 scan and its JSON string renderer.
use super::{
    source_rewrite::{
        add, assign, bind, branch, byte, comparison, index, integer, length, literal, local, window,
    },
    BodyType, BorrowRole, ByteRange, CheckedArithmetic, Comparison, ConversionMode, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, MatchArm, OwnerBorrow,
    OwnerKind, PackageCall, PackageCallSignature, Pattern, ScalarBody, ScalarType, Statement as S,
};
use crate::{invalid, Result};

pub const SCAN_SIGNATURE: &str = "(input: ByteSlice) -> Bool";
pub const RENDER_SIGNATURE: &str = "(input: ByteSlice, prefix: ByteSlice) -> ByteVec";

fn bytes() -> BodyType {
    BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    }
}

fn and(left: E, right: E) -> E {
    E::LogicalAnd {
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn or(left: E, right: E) -> E {
    E::LogicalOr {
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn not(operand: E) -> E {
    E::LogicalNot {
        operand: Box::new(operand),
    }
}

fn result(value: E) -> S {
    S::Return { value }
}

fn less(cursor: u32, bound: u32) -> E {
    comparison(Comparison::Less, bind(cursor), bind(bound))
}

fn step(counter: u32) -> S {
    assign(counter, add(bind(counter), integer(1)))
}

fn counted(cursor: u32, bound: u32, body: Vec<S>) -> S {
    S::While {
        condition: less(cursor, bound),
        measure: LoopMeasure {
            counter: cursor,
            bound: bind(bound),
            direction: LoopDirection::IncrementToBound,
        },
        body,
    }
}

/// The outer cursor advances once before the lead-byte test. A multibyte
/// path then proves its entire remaining window before inspecting it.
/// The inner unit-step loop stays strictly below the proved end.
pub fn scan() -> ScalarBody {
    use Comparison::{Equal, Greater, Less, LessOrEqual};
    let scalar = BodyType::Scalar;
    let size = scalar(ScalarType::Usize);
    let u8_type = scalar(ScalarType::U8);
    let reject = || result(E::Bool { value: false });
    let compare = |op, id, value| comparison(op, bind(id), byte(value));
    let restricted = |lead, op, value| and(compare(Equal, 3, lead), compare(op, 5, value));
    let remaining = E::CheckedArithmetic {
        operator: CheckedArithmetic::Subtract,
        left: Box::new(bind(1)),
        right: Box::new(bind(2)),
    };
    let continuing = counted(
        2,
        6,
        vec![
            local(7, u8_type.clone(), index(0, 2)),
            branch(
                or(compare(Less, 7, 128), compare(Greater, 7, 191)),
                vec![reject()],
            ),
            step(2),
        ],
    );
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![bytes()],
        result: BodyType::boolean(),
        statements: vec![
            local(1, size.clone(), length(0)),
            local(2, size.clone(), integer(0)),
            S::Loop {
                body: vec![
                    branch(not(less(2, 1)), vec![S::Break]),
                    local(3, u8_type.clone(), index(0, 2)),
                    step(2),
                    branch(compare(LessOrEqual, 3, 127), vec![S::Continue]),
                    local(4, size.clone(), integer(0)),
                    S::Match {
                        scrutinee: bind(3),
                        temporary: None,
                        arms: [(194, 223, 1), (224, 239, 2), (240, 244, 3)]
                            .map(|(start, end, count)| MatchArm {
                                pattern: Pattern::ByteRanges {
                                    ranges: vec![ByteRange { start, end }],
                                },
                                statements: vec![assign(4, integer(count))],
                            })
                            .into_iter()
                            .chain([MatchArm {
                                pattern: Pattern::Wildcard,
                                statements: vec![reject()],
                            }])
                            .collect(),
                    },
                    branch(comparison(Greater, bind(4), remaining), vec![reject()]),
                    local(5, u8_type, index(0, 2)),
                    branch(
                        or(
                            or(restricted(224, Less, 160), restricted(237, Greater, 159)),
                            or(restricted(240, Less, 144), restricted(244, Greater, 143)),
                        ),
                        vec![reject()],
                    ),
                    local(6, size, add(bind(2), bind(4))),
                    continuing,
                ],
            },
            result(E::Bool { value: true }),
        ],
    }
}

/// The two hexadecimal indices fit in 0..16 because both are nibbles.
/// The fixed six-byte escape remains live until its shared append returns.
pub(crate) fn render(scanner: &DirectCall, providers: &[PackageCall]) -> Result<ScalarBody> {
    let [clone, append, push] = providers else {
        return Err(invalid(
            "expected exact JSON clone, append, and push requirements",
        ));
    };
    if !crate::canonical_ast::ByteVectorOperation::pair(clone, append)
        || crate::canonical_ast::ByteVectorOperation::resolve(push).ok() != Some(crate::canonical_ast::ByteVectorOperation::Push)
    {
        return Err(invalid("unexpected JSON byte-vector requirement order"));
    }
    let clone_type = PackageCallSignature::byte_vector(clone)?;
    let append_type = PackageCallSignature::byte_vector(append)?;
    let push_type = PackageCallSignature::byte_vector(push)?;
    let vector = BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let call =
        |reference: &PackageCall, signature: &PackageCallSignature, arguments| E::PackageCall {
            reference: reference.clone(),
            signature: signature.clone(),
            arguments,
        };
    let copy = |value| call(clone, &clone_type, vec![value]);
    let append = |value| S::Discard {
        value: call(append, &append_type, vec![bind(2), value]),
    };
    let push = |value| S::Discard {
        value: call(push, &push_type, vec![bind(2), value]),
    };
    let pattern = |start, end| Pattern::ByteRanges {
        ranges: vec![ByteRange { start, end }],
    };
    let mut arms = [
        (8, b"\\b"),
        (9, b"\\t"),
        (10, b"\\n"),
        (12, b"\\f"),
        (13, b"\\r"),
        (b'"', b"\\\""),
        (b'\\', b"\\\\"),
    ]
    .map(|(input, output)| MatchArm {
        pattern: pattern(input, input),
        statements: vec![append(literal(output))],
    })
    .to_vec();
    let size = BodyType::Scalar(ScalarType::Usize);
    let u8_type = BodyType::Scalar(ScalarType::U8);
    let nibble = |operand| E::Index {
        base: Box::new(bind(3)),
        index: Box::new(E::IntegerConversion {
            source: ScalarType::U8,
            target: ScalarType::Usize,
            mode: ConversionMode::Proof,
            operand: Box::new(operand),
        }),
    };
    let hex_digits = b"0123456789abcdef";
    let array = |length| BodyType::Array {
        length,
        element: Box::new(u8_type.clone()),
    };
    arms.extend([
        MatchArm {
            pattern: pattern(0, 31),
            statements: vec![
                local(
                    6,
                    array(6),
                    E::ArrayLiteral {
                        length: 6,
                        elements: vec![
                            byte(b'\\'),
                            byte(b'u'),
                            byte(b'0'),
                            byte(b'0'),
                            nibble(E::WordShift {
                                left_shift: false,
                                operand: Box::new(bind(5)),
                                count: 4,
                            }),
                            nibble(E::BitwiseAnd {
                                left: Box::new(bind(5)),
                                right: Box::new(byte(15)),
                            }),
                        ],
                    },
                ),
                local(7, bytes(), window(bind(6), integer(0), None)),
                append(bind(7)),
            ],
        },
        MatchArm {
            pattern: Pattern::Wildcard,
            statements: vec![push(bind(5))],
        },
    ]);
    let exact_check = E::DirectCall {
        reference: scanner.clone(),
        signature: DirectCallSignature::borrowed(vec![bytes()], BodyType::boolean())?,
        arguments: vec![bind(0)],
    };
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![bytes(), bytes()],
        result: vector.clone(),
        statements: vec![
            local(2, vector, copy(bind(1))),
            branch(not(exact_check), vec![result(copy(literal(b"")))]),
            push(byte(b'"')),
            local(
                3,
                array(16),
                E::ArrayLiteral {
                    length: 16,
                    elements: hex_digits.iter().copied().map(byte).collect(),
                },
            ),
            local(4, size, integer(0)),
            S::While {
                condition: comparison(Comparison::Less, bind(4), length(0)),
                measure: LoopMeasure {
                    counter: 4,
                    bound: length(0),
                    direction: LoopDirection::IncrementToBound,
                },
                body: vec![
                    local(5, u8_type, index(0, 4)),
                    S::Match {
                        scrutinee: bind(5),
                        temporary: None,
                        arms,
                    },
                    step(4),
                ],
            },
            push(byte(b'"')),
            result(bind(2)),
        ],
    })
}
