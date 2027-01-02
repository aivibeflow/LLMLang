//! Typed projection of the shipped scalar call projector.

use super::{
    source_rewrite::{
        add, assign, bind, branch, byte, comparison, integer, length, literal, local, window,
    },
    ArgumentRole::{Exclusive, Shared, Value},
    BodyType, BorrowRole, ByteRange, CheckedArithmetic,
    Comparison::{Equal, Greater, Less, NotEqual},
    DirectCall, DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, MatchArm,
    OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, Pattern, Place, ScalarBody,
    ScalarType::{Bool, Usize, U8},
    Statement as S,
};
use crate::Result;

pub const SIGNATURE: &str = "(input: ByteSlice) -> ByteVec";

/// Gate the fixed table and the exclusive local call together with the entire body.
pub(super) fn checked_body(body: &ScalarBody) -> bool {
    let statements = &body.statements;
    let Some(S::While { body: scan, .. }) = statements.get(5) else {
        return false;
    };
    let Some(S::Let {
        initializer: E::DirectCall {
            reference: reader, ..
        },
        ..
    }) = scan.first()
    else {
        return false;
    };
    let Some(S::Let {
        initializer: E::DirectCall {
            reference: recognizer,
            ..
        },
        ..
    }) = statements.get(10)
    else {
        return false;
    };
    let Some(S::If {
        condition: E::LogicalNot { operand },
        ..
    }) = statements.get(17)
    else {
        return false;
    };
    let E::DirectCall {
        reference: writer, ..
    } = operand.as_ref()
    else {
        return false;
    };
    let Some(S::Let {
        initializer: E::PackageCall {
            reference: clone, ..
        },
        ..
    }) = statements.get(18)
    else {
        return false;
    };
    let Some(S::Discard {
        value: E::PackageCall {
            reference: append, ..
        },
    }) = statements.get(20)
    else {
        return false;
    };
    project(
        &[reader.clone(), recognizer.clone(), writer.clone()],
        clone,
        append,
    )
    .is_ok_and(|expected| expected == *body)
}

fn either(left: E, right: E) -> E {
    E::LogicalOr {
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn element(base: u32, index: E) -> E {
    E::Index {
        base: Box::new(bind(base)),
        index: Box::new(index),
    }
}

fn array(elements: Vec<E>) -> E {
    E::ArrayLiteral {
        length: elements.len() as u64,
        elements,
    }
}

fn ascending(counter: u32, bound: E, body: Vec<S>) -> S {
    S::While {
        condition: comparison(Less, bind(counter), bound.clone()),
        measure: LoopMeasure {
            counter,
            bound,
            direction: LoopDirection::IncrementToBound,
        },
        body,
    }
}

pub(crate) fn project(
    [reader, recognizer, writer]: &[DirectCall; 3],
    clone: &PackageCall,
    append: &PackageCall,
) -> Result<ScalarBody> {
    let size = BodyType::Scalar(Usize);
    let octet = BodyType::Scalar(U8);
    let sequence = |role| BodyType::Sequence {
        element: Box::new(octet.clone()),
        role,
    };
    let shared = sequence(BorrowRole::Shared);
    let exclusive = sequence(BorrowRole::Exclusive);
    let vector = BodyType::Owner {
        element: Box::new(octet.clone()),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let clone_signature = PackageCallSignature::byte_vector(clone)?;
    let append_signature = PackageCallSignature::byte_vector(append)?;
    let copy = |data| E::PackageCall {
        reference: clone.clone(),
        signature: clone_signature.clone(),
        arguments: vec![literal(data)],
    };
    let reject = || S::Return { value: copy(b"") };
    let direct =
        |reference: &DirectCall, parameters, argument_roles, result, arguments| E::DirectCall {
            reference: reference.clone(),
            signature: DirectCallSignature::Borrowed {
                parameters,
                argument_roles,
                result,
            },
            arguments,
        };
    let read_field = |slot: E| window(bind(0), element(2, slot.clone()), Some(element(3, slot)));
    let field = |slot| read_field(integer(slot));
    let store_bound = |base, value| S::Assign {
        place: Place::Element {
            base: Box::new(bind(base)),
            index: Box::new(bind(5)),
        },
        value,
    };
    let step = |binding, delta| assign(binding, add(bind(binding), delta));
    let hex_field = [0, 2, 3, 6, 8, 9, 12]
        .into_iter()
        .map(|slot| comparison(Equal, bind(5), integer(slot)))
        .reduce(either)
        .expect("hex fields");
    let bound_table = BodyType::Array {
        element: Box::new(size.clone()),
        length: 14,
    };
    let scan = ascending(
        5,
        integer(14),
        vec![
            local(
                6,
                size.clone(),
                direct(
                    reader,
                    vec![shared.clone(), size.clone()],
                    vec![Shared, Value],
                    size.clone(),
                    vec![bind(0), bind(4)],
                ),
            ),
            branch(comparison(Greater, bind(6), bind(1)), vec![reject()]),
            step(4, integer(4)),
            local(
                7,
                size.clone(),
                E::CheckedArithmetic {
                    operator: CheckedArithmetic::Subtract,
                    left: Box::new(bind(6)),
                    right: Box::new(bind(4)),
                },
            ),
            branch(
                hex_field,
                vec![
                    branch(comparison(NotEqual, bind(7), integer(64)), vec![reject()]),
                    local(8, size.clone(), integer(0)),
                    ascending(
                        8,
                        bind(7),
                        vec![
                            S::Match {
                                scrutinee: element(0, add(bind(4), bind(8))),
                                temporary: None,
                                arms: vec![
                                    MatchArm {
                                        pattern: Pattern::ByteRanges {
                                            ranges: vec![
                                                ByteRange {
                                                    start: b'0',
                                                    end: b'9',
                                                },
                                                ByteRange {
                                                    start: b'a',
                                                    end: b'f',
                                                },
                                            ],
                                        },
                                        statements: Vec::new(),
                                    },
                                    MatchArm {
                                        pattern: Pattern::Wildcard,
                                        statements: vec![reject()],
                                    },
                                ],
                            },
                            step(8, integer(1)),
                        ],
                    ),
                ],
            ),
            store_bound(2, bind(4)),
            step(4, bind(7)),
            store_bound(3, bind(4)),
            step(5, integer(1)),
        ],
    );
    let nonempty_scope = [4, 5, 10, 11]
        .into_iter()
        .map(|slot| {
            comparison(
                NotEqual,
                element(2, integer(slot)),
                element(3, integer(slot)),
            )
        })
        .fold(comparison(NotEqual, bind(4), bind(1)), either);
    let bad_signatures = [
        comparison(
            NotEqual,
            field(13),
            literal(b"(left: I32, right: I32) -> I32"),
        ),
        comparison(NotEqual, field(3), bind(9)),
        comparison(NotEqual, field(9), bind(9)),
        comparison(Equal, field(6), bind(10)),
    ]
    .into_iter()
    .reduce(either)
    .expect("required signature fields");
    let classify = |slot| {
        direct(
            recognizer,
            vec![shared.clone()],
            vec![Shared],
            octet.clone(),
            vec![field(slot)],
        )
    };
    let operands = |slot| element(16, integer(slot));
    let emit = |value| S::Discard {
        value: E::PackageCall {
            reference: append.clone(),
            signature: append_signature.clone(),
            arguments: vec![bind(17), value],
        },
    };
    // The ordered tuple patterns inspect only the two copied operator bytes.
    // Initialize the helper-first values and replace them on the helper-second arm.
    let role_split = S::If {
        condition: comparison(Equal, bind(11), byte(0)),
        then_branch: vec![
            branch(comparison(Equal, bind(12), byte(0)), vec![reject()]),
            assign(13, integer(6)),
            assign(14, integer(0)),
            assign(15, bind(12)),
        ],
        else_branch: vec![branch(
            comparison(NotEqual, bind(12), byte(0)),
            vec![reject()],
        )],
    };
    let call = direct(
        writer,
        vec![shared.clone(), shared.clone(), shared.clone(), exclusive],
        vec![Shared, Shared, Shared, Exclusive],
        BodyType::Scalar(Bool),
        vec![
            read_field(add(bind(14), integer(1))),
            read_field(bind(13)),
            read_field(add(bind(13), integer(2))),
            bind(16),
        ],
    );
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![shared.clone()],
        result: vector.clone(),
        statements: vec![
            local(1, size.clone(), length(0)),
            local(2, bound_table.clone(), array(vec![integer(0); 14])),
            local(3, bound_table, array(vec![integer(0); 14])),
            local(4, size.clone(), integer(0)),
            local(5, size.clone(), integer(0)),
            scan,
            branch(nonempty_scope, vec![reject()]),
            local(9, shared.clone(), field(12)),
            local(10, shared.clone(), field(0)),
            branch(bad_signatures, vec![reject()]),
            local(11, octet.clone(), classify(1)),
            local(12, octet.clone(), classify(7)),
            local(13, size.clone(), integer(0)),
            local(14, size, integer(6)),
            local(15, octet.clone(), bind(11)),
            role_split,
            local(
                16,
                BodyType::Array {
                    element: Box::new(octet),
                    length: 3,
                },
                array(vec![byte(0); 3]),
            ),
            branch(
                E::LogicalNot {
                    operand: Box::new(call),
                },
                vec![reject()],
            ),
            local(17, vector, copy(b"LSC\x00\x13LSW\x02")),
            local(
                18,
                shared,
                window(
                    literal(b"p\x00\x00\x00\x00p\x01\x00\x00\x00"),
                    integer(0),
                    None,
                ),
            ),
            emit(bind(18)),
            emit(array(vec![bind(15), byte(0), byte(1), byte(0), byte(0)])),
            emit(literal(b"LSW\x02")),
            emit(bind(18)),
            emit(array(vec![
                byte(b'C'),
                byte(0),
                operands(0),
                operands(1),
                byte(0),
            ])),
            emit(literal(b"c\x00\x00\x00\x01")),
            emit(array(vec![operands(2), byte(2), byte(3), byte(0), byte(0)])),
            S::Return { value: bind(17) },
        ],
    })
}
