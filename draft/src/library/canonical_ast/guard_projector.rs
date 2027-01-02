//! Typed projection of the compiler's guarded source-rewrite arm.
use super::{
    source_rewrite::{
        add, assign, bind, branch, byte, comparison, index, integer, length, literal, local, window,
    },
    ArgumentRole, BodyType, BorrowRole, CheckedArithmetic, Comparison, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, OwnerBorrow, OwnerKind,
    PackageCall, PackageCallSignature, ScalarBody, ScalarType, Statement as S, TEMPORARY_ID_BASE,
};
use crate::{invalid, Result};

pub const REWRITE_SIGNATURE: &str =
    "(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec";
pub const DISPATCH_SIGNATURE: &str =
    "(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec";

pub const START: usize = 2;
pub const FIRST: usize = 1634;
pub const SECOND: usize = 2188;
pub const END: usize = 2979;
pub const SLOTS: usize = 6;

#[derive(Debug, Clone)]
pub struct GuardRewrite {
    pub links: Vec<u8>,
    pub implementation: Vec<u8>,
    pub signature: Vec<u8>,
    pub source_signature: Vec<u8>,
    pub input: Vec<u8>,
    pub header: Vec<u8>,
    pub prologue: Vec<u8>,
    pub epilogue: Vec<u8>,
    pub operands: Vec<Vec<u8>>,
    pub replacements: Vec<Vec<u8>>,
}

fn shared() -> BodyType {
    BodyType::Sequence {
        role: BorrowRole::Shared,
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
    }
}

impl GuardRewrite {
    pub(crate) fn project(&self, clone: &PackageCall, append: &PackageCall) -> Result<ScalarBody> {
        use Comparison::{Equal, Less, LessOrEqual, NotEqual};
        let pin = |bytes: &[u8]| {
            std::str::from_utf8(bytes).is_ok_and(|text| crate::check_hash(text).is_ok())
        };
        let total = [
            &self.links,
            &self.implementation,
            &self.signature,
            &self.source_signature,
            &self.input,
            &self.header,
            &self.prologue,
            &self.epilogue,
        ]
        .into_iter()
        .chain(&self.operands)
        .chain(&self.replacements)
        .try_fold(0usize, |total, bytes| total.checked_add(bytes.len()));
        if self.links.len() != 128
            || !self.links.chunks_exact(64).all(pin)
            || !pin(&self.implementation)
            || !pin(&self.signature)
            || self.input.len() < END
            || self.operands.len() != SLOTS
            || self.replacements.len() != SLOTS
            || self.operands.iter().any(Vec::is_empty)
            || total.is_none_or(|size| size > crate::MAX_RECORD)
        {
            return Err(invalid(
                "guard rewrite requires exact pins, two bounded windows and complete token tables",
            ));
        }
        if !crate::canonical_ast::ByteVectorOperation::pair(clone, append)
        {
            return Err(invalid(
                "guard rewrite requires its exact ordered vector requirements",
            ));
        }
        let clone_type = PackageCallSignature::byte_vector(clone)?;
        let append_type = PackageCallSignature::byte_vector(append)?;
        let size = BodyType::Scalar(ScalarType::Usize);
        let flag = BodyType::Scalar(ScalarType::Bool);
        let vector = BodyType::Owner {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            kind: OwnerKind::Vector,
            borrow: OwnerBorrow::Owned,
        };
        let clone_bytes = |value| E::PackageCall {
            reference: clone.clone(),
            signature: clone_type.clone(),
            arguments: vec![value],
        };
        let append_bytes = |value| S::Discard {
            value: E::PackageCall {
                reference: append.clone(),
                signature: append_type.clone(),
                arguments: vec![bind(7), value],
            },
        };
        let reject = || S::Return {
            value: clone_bytes(literal(b"")),
        };
        let either = |a, b| E::LogicalOr {
            left: Box::new(a),
            right: Box::new(b),
        };
        let both = |a, b| E::LogicalAnd {
            left: Box::new(a),
            right: Box::new(b),
        };
        let different = |id, bytes: &[u8]| comparison(NotEqual, bind(id), literal(bytes));
        let table = BodyType::Array {
            element: Box::new(shared()),
            length: SLOTS as u64,
        };
        let values = |table: &[Vec<u8>]| E::ArrayLiteral {
            length: table.len() as u64,
            elements: table
                .iter()
                .map(|bytes| window(literal(bytes), integer(0), None))
                .collect(),
        };
        let number = |value: usize| integer(value as u64);
        let cursor = 14;
        let unchanged = 15;
        let limit = 16;
        let delimiter = 17;
        let slot = 18;
        let operand = 19;
        let width = 20;
        let inc = |id| assign(id, add(bind(id), integer(1)));
        let at_limit = || comparison(Equal, bind(cursor), bind(limit));
        let advance = || add(bind(cursor), bind(width));
        let select_limit = |id| S::TempLet {
            id: TEMPORARY_ID_BASE,
            ty: size.clone(),
            initializer: bind(id),
        };
        let before = |end| comparison(Less, bind(cursor), bind(end));
        let measure = |end| LoopMeasure {
            counter: cursor,
            bound: bind(end),
            direction: LoopDirection::ConsumeByteWindow,
        };
        let prefix = |end| window(bind(0), bind(unchanged), Some(bind(end)));

        // The wildcard and the checked literal arm's early return both exit.
        // Consequently the two immutable components can be bound in order
        // after those checks, without a tuple escape or any partial binding.
        let statements = vec![
            branch(different(4, &self.links), vec![reject()]),
            branch(different(2, &self.implementation), vec![reject()]),
            branch(
                either(
                    either(
                        different(3, &self.signature),
                        different(1, &self.source_signature),
                    ),
                    different(0, &self.input),
                ),
                vec![reject()],
            ),
            local(5, shared(), window(literal(&self.header), integer(0), None)),
            local(6, flag, E::Bool { value: true }),
            local(7, vector.clone(), clone_bytes(bind(5))),
            local(8, size.clone(), length(0)),
            local(9, size.clone(), integer(0)),
            local(10, size.clone(), integer(0)),
            local(11, size.clone(), bind(8)),
            branch(
                bind(6),
                vec![
                    assign(9, number(FIRST)),
                    assign(10, number(SECOND)),
                    assign(11, number(END)),
                    append_bytes(literal(&self.prologue)),
                ],
            ),
            local(12, table.clone(), values(&self.operands)),
            local(13, table, values(&self.replacements)),
            local(cursor, size.clone(), integer(0)),
            branch(bind(6), vec![assign(cursor, number(START))]),
            local(unchanged, size.clone(), bind(cursor)),
            S::While {
                condition: before(11),
                measure: measure(11),
                body: vec![
                    branch(
                        both(bind(6), comparison(Equal, bind(cursor), bind(9))),
                        vec![
                            append_bytes(prefix(cursor)),
                            assign(cursor, bind(10)),
                            assign(unchanged, bind(cursor)),
                        ],
                    ),
                    S::If {
                        condition: both(bind(6), before(9)),
                        then_branch: vec![select_limit(9)],
                        else_branch: vec![select_limit(11)],
                    },
                    local(limit, size.clone(), bind(TEMPORARY_ID_BASE)),
                    local(
                        delimiter,
                        BodyType::Scalar(ScalarType::U8),
                        index(0, cursor),
                    ),
                    branch(
                        either(
                            comparison(Equal, bind(delimiter), byte(b'"')),
                            comparison(Equal, bind(delimiter), byte(39)),
                        ),
                        vec![
                            inc(cursor),
                            S::While {
                                condition: both(
                                    before(limit),
                                    comparison(NotEqual, index(0, cursor), bind(delimiter)),
                                ),
                                measure: measure(limit),
                                body: vec![
                                    branch(
                                        comparison(Equal, index(0, cursor), byte(b'\\')),
                                        vec![inc(cursor), branch(at_limit(), vec![reject()])],
                                    ),
                                    inc(cursor),
                                ],
                            },
                            branch(at_limit(), vec![reject()]),
                            inc(cursor),
                            S::Continue,
                        ],
                    ),
                    local(slot, size.clone(), integer(0)),
                    S::While {
                        condition: comparison(Less, bind(slot), number(SLOTS)),
                        measure: LoopMeasure {
                            counter: slot,
                            bound: number(SLOTS),
                            direction: LoopDirection::IncrementToBound,
                        },
                        body: vec![
                            local(operand, shared(), index(12, slot)),
                            local(width, size.clone(), length(operand)),
                            branch(
                                both(
                                    comparison(
                                        LessOrEqual,
                                        bind(width),
                                        E::CheckedArithmetic {
                                            operator: CheckedArithmetic::Subtract,
                                            left: Box::new(bind(limit)),
                                            right: Box::new(bind(cursor)),
                                        },
                                    ),
                                    comparison(
                                        Equal,
                                        window(bind(0), bind(cursor), Some(advance())),
                                        bind(operand),
                                    ),
                                ),
                                vec![
                                    append_bytes(prefix(cursor)),
                                    append_bytes(index(13, slot)),
                                    assign(cursor, advance()),
                                    assign(unchanged, bind(cursor)),
                                    S::Break,
                                ],
                            ),
                            inc(slot),
                        ],
                    },
                    branch(
                        comparison(Equal, bind(slot), number(SLOTS)),
                        vec![inc(cursor)],
                    ),
                ],
            },
            append_bytes(prefix(11)),
            branch(bind(6), vec![append_bytes(literal(&self.epilogue))]),
            S::Return { value: bind(7) },
        ];
        Ok(ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![shared(); 5],
            result: vector,
            statements,
        })
    }
}

fn bytes(expr: &E) -> Option<Vec<u8>> {
    let E::ByteString { bytes, .. } = expr else {
        return None;
    };
    Some(bytes.clone())
}

fn compared_literal(expr: &E) -> Option<Vec<u8>> {
    let E::Compare { right, .. } = expr else {
        return None;
    };
    bytes(right)
}

fn from_body(body: &ScalarBody) -> Option<(GuardRewrite, &PackageCall, &PackageCall)> {
    let [S::If {
        condition: links, ..
    }, S::If {
        condition: implementation,
        ..
    }, S::If {
        condition: E::LogicalOr { left, right: input },
        ..
    }, S::Let {
        initializer: E::RangeSlice { base: header, .. },
        ..
    }, _, S::Let {
        initializer: E::PackageCall {
            reference: clone, ..
        },
        ..
    }, _, _, _, _, S::If {
        then_branch: initialization,
        ..
    }, S::Let {
        initializer: E::ArrayLiteral {
            elements: operands, ..
        },
        ..
    }, S::Let {
        initializer: E::ArrayLiteral {
            elements: replacements,
            ..
        },
        ..
    }, _, _, _, _, _, S::If {
        then_branch: ending,
        ..
    }, _] = body.statements.as_slice()
    else {
        return None;
    };
    let E::LogicalOr {
        left: signature,
        right: source_signature,
    } = left.as_ref()
    else {
        return None;
    };
    let [_, _, _, S::Discard {
        value:
            E::PackageCall {
                reference: append,
                arguments,
                ..
            },
    }] = initialization.as_slice()
    else {
        return None;
    };
    let [S::Discard {
        value: E::PackageCall {
            arguments: final_arguments,
            ..
        },
    }] = ending.as_slice()
    else {
        return None;
    };
    let table = |elements: &[E]| {
        elements
            .iter()
            .map(|item| {
                let E::RangeSlice { base, .. } = item else {
                    return None;
                };
                bytes(base)
            })
            .collect::<Option<Vec<_>>>()
    };
    Some((
        GuardRewrite {
            links: compared_literal(links)?,
            implementation: compared_literal(implementation)?,
            signature: compared_literal(signature)?,
            source_signature: compared_literal(source_signature)?,
            input: compared_literal(input)?,
            header: bytes(header)?,
            prologue: bytes(arguments.get(1)?)?,
            epilogue: bytes(final_arguments.get(1)?)?,
            operands: table(operands)?,
            replacements: table(replacements)?,
        },
        clone,
        append,
    ))
}

pub(super) fn checked_body(body: &ScalarBody) -> bool {
    from_body(body).is_some_and(|(rewrite, clone, append)| {
        rewrite
            .project(clone, append)
            .is_ok_and(|projected| projected == *body)
    })
}

pub(crate) fn dispatch(calls: &[DirectCall; 2], clone: &PackageCall) -> Result<ScalarBody> {
    if crate::canonical_ast::ByteVectorOperation::resolve(clone).ok() != Some(crate::canonical_ast::ByteVectorOperation::Clone) {
        return Err(invalid(
            "guard dispatcher requires its exact byte-vector clone",
        ));
    }
    let vector = BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let reject = S::Return {
        value: E::PackageCall {
            reference: clone.clone(),
            signature: PackageCallSignature::byte_vector(clone)?,
            arguments: vec![literal(b"")],
        },
    };
    let mut statements = vec![local(5, BodyType::Scalar(ScalarType::U8), byte(3))];
    statements.extend(super::row_projector::checked_fields(&calls[0], 5, reject));
    statements.push(S::Return {
        value: E::DirectCall {
            reference: calls[1].clone(),
            signature: DirectCallSignature::Borrowed {
                parameters: vec![shared(); 5],
                argument_roles: vec![ArgumentRole::Shared; 5],
                result: vector.clone(),
            },
            arguments: [15, 14, 1, 3, 4].map(bind).into(),
        },
    });
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![shared(); 5],
        result: vector,
        statements,
    })
}
