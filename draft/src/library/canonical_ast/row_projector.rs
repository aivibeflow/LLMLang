//! Typed projection of the bootstrap's eight-field row and exact dispatch.
use super::{
    source_rewrite::{
        add, assign, bind, branch, byte, comparison, index, integer, length, literal, local, window,
    },
    ArgumentRole, BodyType, BorrowRole, ByteRange, CheckedArithmetic, Comparison, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, MatchArm, OwnerBorrow,
    OwnerKind, PackageCall, PackageCallSignature, Pattern, Place, ScalarBody, ScalarType,
    Statement as S, TEMPORARY_ID_BASE,
};
use crate::{invalid, Result};

pub const SIGNATURE: &str =
    "(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, source_mode: U8, links: ByteSlice) -> ByteVec";

fn union(expressions: impl IntoIterator<Item = E>) -> E {
    expressions
        .into_iter()
        .reduce(|left, right| E::LogicalOr {
            left: Box::new(left),
            right: Box::new(right),
        })
        .expect("nonempty projector condition")
}

fn both(left: E, right: E) -> E {
    E::LogicalAnd {
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn array(value: E, length: u64) -> E {
    E::ArrayLiteral {
        length,
        elements: vec![value; length as usize],
    }
}

pub(crate) fn project(
    calls: &[DirectCall; 8],
    clone: &PackageCall,
    append: &PackageCall,
    guards: &crate::named_function_text::RowGuards,
) -> Result<ScalarBody> {
    use Comparison::{Equal, NotEqual};
    let renderer_links = &guards.renderer_links;
    if renderer_links.len() != 128 || !renderer_links.chunks_exact(64).all(|pin| {
        std::str::from_utf8(pin).is_ok_and(|pin| crate::check_hash(pin).is_ok())
    }) {
        return Err(invalid("row projector requires two exact renderer link identities"));
    }
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    };
    let exclusive = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Exclusive,
    };
    let bool_type = BodyType::Scalar(ScalarType::Bool);
    let vector = BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let clone_type = PackageCallSignature::byte_vector(clone)?;
    let append_type = PackageCallSignature::byte_vector(append)?;
    if !crate::canonical_ast::ByteVectorOperation::pair(clone, append)
    {
        return Err(invalid(
            "row projector requires its exact ordered vector requirements",
        ));
    }
    let copy = |bytes| E::PackageCall {
        reference: clone.clone(),
        signature: clone_type.clone(),
        arguments: vec![literal(bytes)],
    };
    let append = |value| S::Discard {
        value: E::PackageCall {
            reference: append.clone(),
            signature: append_type.clone(),
            arguments: vec![bind(17), value],
        },
    };
    let reject = || S::Return { value: copy(b"") };
    let direct = |slot: usize, parameters, argument_roles, result, arguments| E::DirectCall {
        reference: calls[slot].clone(),
        signature: DirectCallSignature::Borrowed {
            parameters,
            argument_roles,
            result,
        },
        arguments,
    };
    let owner_call = |slot, linked| {
        let mut parameters = vec![shared.clone()];
        let mut roles = vec![ArgumentRole::Shared];
        let mut arguments = vec![bind(15)];
        if linked {
            parameters.push(shared.clone());
            roles.push(ArgumentRole::Shared);
            arguments.push(bind(5));
        }
        S::Return {
            value: direct(slot, parameters, roles, vector.clone(), arguments),
        }
    };
    let element = |array, slot| E::Index {
        base: Box::new(bind(array)),
        index: Box::new(integer(slot)),
    };
    let unless = |id, value| comparison(NotEqual, bind(id), literal(value));
    let contract = crate::named_function_text::empty_function_contract().as_bytes();
    let dispatch = |mode, refuse, slot| {
        branch(
            comparison(Equal, bind(4), byte(mode)),
            vec![
                branch(refuse, vec![reject()]),
                owner_call(slot, matches!(mode, 1 | 2)),
            ],
        )
    };
    let mut statements = checked_fields(&calls[0], 4, reject());
    statements.extend([
        dispatch(4, union([
            unless(14, b"() -> U8"),
            unless(1, &guards.launcher_key),
            unless(2, contract),
            unless(5, &guards.launcher_link),
        ]), 1),
        dispatch(3, union([
            unless(14, b"(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec"),
            unless(1, &guards.renderer_key),
            unless(2, contract),
            unless(3, &guards.renderer_signature),
            unless(5, renderer_links),
        ]), 2),
        dispatch(2, unless(14, b"(input: ByteSlice, callee_arity: U8) -> Bool"), 3),
        dispatch(1, union([
            unless(14, b"(input: ByteSlice, count: I32) -> I32"),
            comparison(NotEqual, length(5), integer(256)),
            comparison(Equal, bind(1), window(bind(5), integer(0), Some(integer(64)))),
            comparison(Equal, bind(1), window(bind(5), integer(128), Some(integer(192)))),
        ]), 4),
        branch(comparison(Equal, bind(14), literal(b"(index: I32) -> I32")), vec![owner_call(5, false)]),
        branch(comparison(Equal, bind(14), literal(b"(input: ByteSlice, offset: I32) -> I32")), vec![owner_call(6, false)]),
        branch(unless(14, b"(length: I32, capacity: I32) -> I32"), vec![reject()]),
        local(16, BodyType::Array { element: Box::new(BodyType::Scalar(ScalarType::U8)), length: 4 }, array(byte(0), 4)),
        branch(E::LogicalNot { operand: Box::new(direct(7, vec![shared.clone(), exclusive],
            vec![ArgumentRole::Shared, ArgumentRole::Exclusive], bool_type,
            vec![bind(15), bind(16)])) }, vec![reject()]),
        local(17, vector.clone(), copy(b"LSX\x02p\x00\x00\x00\x00p\x01\x00\x00\x00")),
        append(E::ArrayLiteral { length: 5, elements: vec![byte(b'<'), element(16, 0), element(16, 1), byte(0), byte(0)] }),
        append(literal(b"b\x02\x06\x00\x00")),
        append(E::ArrayLiteral { length: 5, elements: vec![byte(b'c'), byte(0), byte(0), byte(0), element(16, 2)] }),
        append(literal(b"r\x04\x00\x00\x00")),
        append(E::ArrayLiteral { length: 5, elements: vec![byte(b'c'), byte(0), byte(0), byte(0), element(16, 3)] }),
        S::Return { value: bind(17) },
    ]);
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![
            shared.clone(),
            shared.clone(),
            shared.clone(),
            shared.clone(),
            BodyType::Scalar(ScalarType::U8),
            shared,
        ],
        result: vector,
        statements,
    })
}

/// Check the eight length-prefixed windows before passing the two shared views.
pub(super) fn checked_fields(reader: &DirectCall, mode: u32, reject: S) -> Vec<S> {
    checked_fields_at(reader, mode, reject, 6, TEMPORARY_ID_BASE)
}

pub(super) fn checked_fields_at(reader: &DirectCall, mode: u32, reject: S, base: u32, temporary: u32) -> Vec<S> {
    platform_fields(reader, mode, reject, base, temporary, 4)
}

fn platform_fields(reader: &DirectCall, mode: u32, reject: S, base: u32, temporary: u32, native_mode: u8) -> Vec<S> {
    use Comparison::{Equal, Greater, Less, NotEqual};
    let size = BodyType::Scalar(ScalarType::Usize);
    let bool_type = BodyType::Scalar(ScalarType::Bool);
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)), role: BorrowRole::Shared,
    };
    let element = |array, slot| E::Index {
        base: Box::new(bind(array)), index: Box::new(integer(slot)),
    };
    let starts = base + 1;
    let ends = base + 2;
    let platform_ok = base + 7;
    let field = |slot| window(bind(0), element(starts, slot), Some(element(ends, slot)));
    let indices = BodyType::Array {
        element: Box::new(size.clone()),
        length: 8,
    };
    let slot = base + 4;
    let cursor = base + 3;
    let end = base + 5;
    let digit = base + 6;
    let set_field = |table, value| S::Assign {
        place: Place::Element {
            base: Box::new(bind(table)),
            index: Box::new(bind(slot)),
        },
        value,
    };
    let step = |id, count| assign(id, add(bind(id), integer(count)));
    let temp = |initializer| S::TempLet {
        id: temporary,
        ty: bool_type.clone(),
        initializer,
    };
    let platform = S::If {
        condition: comparison(Equal, bind(mode), byte(native_mode)),
        then_branch: vec![temp(both(
            comparison(Equal, field(4), literal(b"x86_64")),
            comparison(Equal, field(5), literal(b"linux")),
        ))],
        else_branch: vec![temp(both(
            comparison(Equal, element(starts, 4), element(ends, 4)),
            comparison(Equal, element(starts, 5), element(ends, 5)),
        ))],
    };
    let unsupported = union([
        comparison(NotEqual, bind(cursor), bind(base)),
        E::LogicalNot {
            operand: Box::new(bind(platform_ok)),
        },
        comparison(NotEqual, field(0), bind(1)),
        comparison(NotEqual, field(2), bind(2)),
        comparison(NotEqual, field(3), bind(3)),
        comparison(NotEqual, field(6), bind(3)),
    ]);
    vec![
        local(base, size.clone(), length(0)),
        local(starts, indices.clone(), array(integer(0), 8)),
        local(ends, indices, array(integer(0), 8)),
        local(cursor, size.clone(), integer(0)),
        local(slot, size.clone(), integer(0)),
        S::While {
            condition: comparison(Less, bind(slot), integer(8)),
            measure: LoopMeasure { counter: slot, bound: integer(8), direction: LoopDirection::IncrementToBound },
            body: vec![
                local(end, size.clone(), E::DirectCall {
                    reference: reader.clone(),
                    signature: DirectCallSignature::Borrowed {
                        parameters: vec![shared.clone(), size.clone()],
                        argument_roles: vec![ArgumentRole::Shared, ArgumentRole::Value], result: size.clone(),
                    },
                    arguments: vec![bind(0), bind(cursor)],
                }),
                branch(comparison(Greater, bind(end), bind(base)), vec![reject.clone()]),
                step(cursor, 4),
                branch(union([0, 2, 3, 6].map(|i| comparison(Equal, bind(slot), integer(i)))), vec![
                    branch(comparison(NotEqual, E::CheckedArithmetic {
                        operator: CheckedArithmetic::Subtract, left: Box::new(bind(end)), right: Box::new(bind(cursor)),
                    }, integer(64)), vec![reject.clone()]),
                    local(digit, size.clone(), bind(cursor)),
                    S::While {
                        condition: comparison(Less, bind(digit), bind(end)),
                        measure: LoopMeasure { counter: digit, bound: bind(end), direction: LoopDirection::IncrementToBound },
                        body: vec![
                            S::Match { scrutinee: index(0, digit), temporary: None, arms: vec![
                                MatchArm { pattern: Pattern::ByteRanges { ranges: vec![
                                    ByteRange { start: b'0', end: b'9' }, ByteRange { start: b'a', end: b'f' },
                                ]}, statements: vec![] },
                                MatchArm { pattern: Pattern::Wildcard, statements: vec![reject.clone()] },
                            ]},
                            step(digit, 1),
                        ],
                    },
                ]),
                set_field(starts, bind(cursor)), set_field(ends, bind(end)),
                assign(cursor, bind(end)), step(slot, 1),
            ],
        },
        platform,
        local(platform_ok, bool_type.clone(), bind(temporary)),
        branch(unsupported, vec![reject.clone()]),
        local(base + 8, shared.clone(), field(7)),
        local(base + 9, shared.clone(), field(1)),
    ]
}

/// Project one authenticated Linux input variant. The platform belongs
/// to the serialized input; the two direct providers have source scope.
/// The tail transfers only the emitted text, never the input operation's
/// runtime allocation. No local owner survives a rejected guard.
pub(crate) fn source_arm(
    reader: DirectCall, rewrite: DirectCall, copy: &PackageCall,
    entry: &crate::semantic_identity::SemanticFunction, mode: u8, links: &[u8],
) -> Result<super::AstEnvelope> {
    let signature = match mode {
        4 => super::ordinary_run_frame::SIGNATURE,
        3 => super::byte_renderer_source::reserved::SIGNATURE,
        2 => super::frame_validator::SIGNATURE,
        _ => return Err(invalid("unknown input mode")),
    };
    let text = entry.named_text.as_ref().ok_or_else(|| invalid("missing frame source"))?;
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)), role: BorrowRole::Shared,
    };
    let vector = BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned,
    };
    let reject = S::Return { value: E::PackageCall {
        reference: copy.clone(), signature: PackageCallSignature::byte_vector(copy)?,
        arguments: vec![literal(b"")],
    }};
    let mut statements = platform_fields(&reader, 4, reject.clone(), 6, TEMPORARY_ID_BASE, mode);
    let unless = |id, bytes| comparison(Comparison::NotEqual, bind(id), literal(bytes));
    statements.push(branch(union([
        comparison(Comparison::NotEqual, bind(4), byte(mode)),
        unless(1, entry.impl_hash.as_bytes()),
        unless(2, entry.provided_contract_hash.as_bytes()),
        unless(3, entry.function_signature_hash.as_bytes()),
        unless(5, links),
        unless(14, signature.as_bytes()),
        unless(15, text.text.as_bytes()),
    ]), vec![reject]));
    let mut arguments = vec![bind(15)];
    if mode == 2 {
        // The validator scanner reads both views. It owns its output and
        // handles partial-output cleanup before returning to this tail.
        arguments.push(bind(5));
    }
    statements.push(S::Return { value: E::DirectCall {
        reference: rewrite,
        signature: DirectCallSignature::borrowed(vec![shared.clone(); arguments.len()], vector.clone())?,
        arguments,
    }});
    Ok(super::AstEnvelope {
        encoding_version: super::AST_ENCODING_VERSION,
        body: ScalarBody {
            callable_form: Default::default(), callable_kind: Default::default(),
            parameters: vec![shared.clone(), shared.clone(), shared.clone(), shared.clone(),
                BodyType::Scalar(ScalarType::U8), shared],
            result: vector, statements,
        },
    })
}

/// Compose independently selected guards into the one eight-field traversal.
/// Only modes two through four describe serialized Linux records. The other
/// modes keep the original portable-field condition and exact continuation.
pub(crate) fn compose_current(
    calls: &[DirectCall; 8],
    copy: &PackageCall,
    append: &PackageCall,
    guards: &crate::named_function_text::RowGuards,
    arms: [&super::AstEnvelope; 3],
) -> Result<super::AstEnvelope> {
    let mut body = project(calls, copy, append, guards)?;
    let reject = S::Return { value: E::PackageCall {
        reference: copy.clone(), signature: PackageCallSignature::byte_vector(copy)?,
        arguments: vec![literal(b"")],
    }};
    let mode_is = |m| comparison(Comparison::Equal, bind(4), byte(m));
    let modes = [4, 3, 2];
    let prefix = checked_fields(&calls[0], 4, reject.clone());
    let width = prefix.len();
    if !body.statements.starts_with(&prefix) {
        return Err(invalid("row prefix changed"));
    }
    let S::If { condition, .. } = &mut body.statements[6] else {
        return Err(invalid("missing row platform branch"));
    };
    *condition = union(modes.map(mode_is));
    for (i, (mode, arm)) in modes.into_iter().zip(arms).enumerate() {
        let scan = platform_fields(&calls[0], 4, reject.clone(), 6, TEMPORARY_ID_BASE, mode);
        if arm.body.parameters != body.parameters || arm.body.result != body.result
            || !arm.body.statements.starts_with(&scan) {
            return Err(invalid("disagreeing current row scan"));
        }
        let [guard @ S::If { then_branch, else_branch, .. },
            tail @ S::Return { value: E::DirectCall { reference, arguments, .. } }] =
            &arm.body.statements[width..] else {
                return Err(invalid("nonterminal row arm"));
            };
        let mut args = vec![bind(15)];
        if mode == 2 { args.push(bind(5)); }
        if reference != &calls[i+1] || *arguments != args || !else_branch.is_empty()
            || then_branch.as_slice() != std::slice::from_ref(&reject) {
            return Err(invalid("row provider or rejection changed"));
        }
        // Keep the complete checked predicate, including its mode test.
        body.statements[width+i] = branch(mode_is(mode), vec![guard.clone(), tail.clone()]);
    }
    Ok(super::AstEnvelope { encoding_version: super::AST_ENCODING_VERSION, body })
}
