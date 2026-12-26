//! Canonical projection of the compiler's validator source renderer.
use super::{
    source_rewrite::{
        add, assign, bind, branch, byte, comparison, index, integer, length, literal, local, window,
    },
    ArgumentRole, BodyType, BorrowRole, ByteRange, Comparison, DirectCall, DirectCallSignature,
    Expression as E, LoopDirection, LoopMeasure, MatchArm, OwnerBorrow, OwnerKind, PackageCall,
    PackageCallSignature, Pattern, Place, ScalarBody, ScalarType, Statement as S,
    TEMPORARY_ID_BASE,
};
use crate::{invalid, Result};

#[derive(Debug, Clone)]
pub struct LinkValidator {
    pub heads: Vec<Vec<u8>>,
    pub tails: Vec<Vec<u8>>,
    pub shape: Vec<u8>,
}

impl LinkValidator {
    pub(crate) fn project(
        &self,
        scanner: &DirectCall,
        quoted: &DirectCall,
        clone: &PackageCall,
        append: &PackageCall,
        size_token: &[u8],
    ) -> Result<ScalarBody> {
        use Comparison::{Equal, Greater, Less, NotEqual};
        if self.heads.len() != 4
            || self.tails.len() != 4
            || self.shape.is_empty()
            || self
                .heads
                .iter()
                .chain(&self.tails)
                .try_fold(self.shape.len(), |size, bytes| {
                    size.checked_add(bytes.len())
                })
                .is_none_or(|size| size > crate::MAX_RECORD)
        {
            return Err(invalid("link validator requires four guarded link pairs and a bounded nonempty token shape"));
        }
        let clone_type = PackageCallSignature::byte_vector(clone)?;
        let append_type = PackageCallSignature::byte_vector(append)?;
        if clone.qualified_interface != "stdlib.to_vec"
            || append.qualified_interface != "stdlib.extend_from_slice"
        {
            return Err(invalid(
                "link validator requires its exact ordered vector operations",
            ));
        }
        let size = BodyType::Scalar(ScalarType::Usize);
        let shared = BodyType::Sequence {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            role: BorrowRole::Shared,
        };
        let vector = BodyType::Owner {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            kind: OwnerKind::Vector,
            borrow: OwnerBorrow::Owned,
        };
        let table = BodyType::Array {
            element: Box::new(shared.clone()),
            length: 4,
        };
        let table_literal = |values: &[Vec<u8>]| E::ArrayLiteral {
            length: values.len() as u64,
            elements: values
                .iter()
                .map(|bytes| window(literal(bytes), integer(0), None))
                .collect(),
        };
        let copy = |bytes| E::PackageCall {
            reference: clone.clone(),
            signature: clone_type.clone(),
            arguments: vec![literal(bytes)],
        };
        let append = |source| S::Discard {
            value: E::PackageCall {
                reference: append.clone(),
                signature: append_type.clone(),
                arguments: vec![bind(3), source],
            },
        };
        let reject = || S::Return { value: copy(b"") };
        let link = |offset, begin, end| {
            let start = if begin == 0 {
                bind(offset)
            } else {
                add(bind(offset), integer(begin))
            };
            window(bind(1), start, Some(add(bind(offset), integer(end))))
        };
        let direct = |reference: &DirectCall, value| E::DirectCall {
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
            arguments: vec![bind(0), bind(10), value],
        };
        let scan = |bytes| direct(scanner, literal(bytes));
        let put = |value| assign(10, value);
        let step = |counter| assign(counter, add(bind(counter), integer(1)));
        let times128 = |id| E::CheckedArithmetic {
            operator: super::CheckedArithmetic::Multiply,
            left: Box::new(bind(id)),
            right: Box::new(integer(128)),
        };
        let at = 11;
        let has_next = || comparison(Less, bind(at), length(8));
        let slot_match = literal_match(
            13,
            TEMPORARY_ID_BASE,
            &size,
            &[
                (b"@capacity", integer(0)),
                (b"@span", integer(1)),
                (b"@offset", integer(2)),
                (b"@read", integer(3)),
            ],
            integer(4),
        );
        let lowered_match = literal_match(
            13,
            TEMPORARY_ID_BASE + 1,
            &shared,
            &[
                (size_token, literal(b"usize")),
                (b"U8", literal(b"u8")),
                (b"I32", literal(b"i32")),
            ],
            bind(13),
        );
        let spacing = [b';', b'{', b'}', b',']
            .into_iter()
            .map(|token| {
                let bytes = [token];
                comparison(Equal, bind(13), literal(&bytes))
            })
            .reduce(|left, right| E::LogicalOr {
                left: Box::new(left),
                right: Box::new(right),
            })
            .expect("four separators");
        let space = |value: &[u8]| S::TempLet {
            id: TEMPORARY_ID_BASE + 2,
            ty: shared.clone(),
            initializer: window(literal(value), integer(0), None),
        };
        let statements = vec![
            branch(
                comparison(NotEqual, length(1), integer(512)),
                vec![reject()],
            ),
            S::For {
                iterator: bind(1),
                pattern: Pattern::Binding { id: 2 },
                body: vec![S::Match {
                    scrutinee: bind(2),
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
                            statements: vec![],
                        },
                        MatchArm {
                            pattern: Pattern::Wildcard,
                            statements: vec![reject()],
                        },
                    ],
                }],
            },
            local(
                3,
                vector.clone(),
                copy(b"mod slice { pub fn len(input: &[u8]) -> usize { input.len() } }\n"),
            ),
            local(4, table.clone(), table_literal(&self.heads)),
            local(5, table, table_literal(&self.tails)),
            local(6, size.clone(), integer(0)),
            S::While {
                condition: comparison(Less, bind(6), integer(4)),
                measure: LoopMeasure {
                    counter: 6,
                    bound: integer(4),
                    direction: LoopDirection::IncrementToBound,
                },
                body: vec![
                    local(7, size.clone(), times128(6)),
                    append(index(4, 6)),
                    append(literal(b"pinned_")),
                    append(link(7, 0, 64)),
                    append(literal(b"_")),
                    append(link(7, 64, 128)),
                    append(index(5, 6)),
                    step(6),
                ],
            },
            append(literal(
                b"pub fn validate(input: &[u8], callee_arity: u8) -> bool ",
            )),
            local(8, shared.clone(), literal(&self.shape)),
            local(9, size.clone(), length(0)),
            local(10, size.clone(), integer(0)),
            local(11, size.clone(), integer(0)),
            S::While {
                condition: has_next(),
                measure: LoopMeasure {
                    counter: at,
                    bound: add(length(8), integer(1)),
                    direction: LoopDirection::ConsumeByteWindow,
                },
                body: vec![
                    local(12, size.clone(), bind(at)),
                    S::While {
                        condition: E::LogicalAnd {
                            left: Box::new(has_next()),
                            right: Box::new(comparison(NotEqual, index(8, at), byte(b' '))),
                        },
                        measure: LoopMeasure {
                            counter: at,
                            bound: length(8),
                            direction: LoopDirection::IncrementToBound,
                        },
                        body: vec![step(at)],
                    },
                    local(
                        13,
                        shared.clone(),
                        window(bind(8), bind(12), Some(bind(at))),
                    ),
                    step(at),
                    slot_match,
                    local(14, size.clone(), bind(TEMPORARY_ID_BASE)),
                    S::If {
                        condition: comparison(Less, bind(14), integer(4)),
                        then_branch: vec![
                            local(15, size.clone(), times128(14)),
                            put(scan(b"call")),
                            put(scan(b"(")),
                            put(direct(quoted, link(15, 0, 64))),
                            put(scan(b",")),
                            put(direct(quoted, link(15, 64, 128))),
                            put(scan(b",")),
                            append(window(bind(13), integer(1), None)),
                            append(literal(b"(")),
                        ],
                        else_branch: vec![
                            put(direct(scanner, bind(13))),
                            lowered_match,
                            local(16, shared.clone(), bind(TEMPORARY_ID_BASE + 1)),
                            append(bind(16)),
                        ],
                    },
                    branch(comparison(Greater, bind(10), bind(9)), vec![reject()]),
                    S::If {
                        condition: spacing,
                        then_branch: vec![space(b"\n")],
                        else_branch: vec![space(b" ")],
                    },
                    local(17, shared.clone(), bind(TEMPORARY_ID_BASE + 2)),
                    append(bind(17)),
                ],
            },
            branch(comparison(NotEqual, scan(b""), bind(9)), vec![reject()]),
            S::Return { value: bind(3) },
        ];
        Ok(ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![shared.clone(), shared],
            result: vector,
            statements,
        })
    }
}

fn literal_match(id: u32, join: u32, ty: &BodyType, cases: &[(&[u8], E)], fallback: E) -> S {
    let result = |initializer| {
        vec![S::TempLet {
            id: join,
            ty: ty.clone(),
            initializer,
        }]
    };
    let mut arms: Vec<_> = cases
        .iter()
        .map(|(bytes, value)| MatchArm {
            pattern: Pattern::ByteString {
                bytes: bytes.to_vec(),
                length: bytes.len() as u64,
            },
            statements: result(value.clone()),
        })
        .collect();
    arms.push(MatchArm {
        pattern: Pattern::Wildcard,
        statements: result(fallback),
    });
    S::Match {
        scrutinee: bind(id),
        arms,
        temporary: None,
    }
}

pub(super) fn checked_body(body: &ScalarBody) -> bool {
    let xs = &body.statements;
    if xs.len() != 15 {
        return false;
    }
    let S::Let {
        initializer: E::PackageCall {
            reference: clone, ..
        },
        ..
    } = &xs[2]
    else {
        return false;
    };
    fn table(statement: &S) -> Option<Vec<Vec<u8>>> {
        let S::Let {
            initializer: E::ArrayLiteral { elements, .. },
            ..
        } = statement
        else {
            return None;
        };
        elements
            .iter()
            .map(|item| {
                let E::RangeSlice { base, .. } = item else {
                    return None;
                };
                let E::ByteString { bytes, .. } = base.as_ref() else {
                    return None;
                };
                Some(bytes.clone())
            })
            .collect()
    }
    let (Some(heads), Some(tails)) = (table(&xs[3]), table(&xs[4])) else {
        return false;
    };
    let S::Discard {
        value: E::PackageCall {
            reference: append, ..
        },
    } = &xs[7]
    else {
        return false;
    };
    let S::Let {
        initializer: E::ByteString { bytes: shape, .. },
        ..
    } = &xs[8]
    else {
        return false;
    };
    let S::While { body: steps, .. } = &xs[12] else {
        return false;
    };
    let Some(S::If { then_branch, .. }) = steps.get(6) else {
        return false;
    };
    let Some(S::Assign {
        place: Place::Local { .. },
        value: E::DirectCall {
            reference: quoted, ..
        },
    }) = then_branch.get(3)
    else {
        return false;
    };
    let S::If {
        condition: E::Compare { left, .. },
        ..
    } = &xs[13]
    else {
        return false;
    };
    let E::DirectCall {
        reference: scanner, ..
    } = left.as_ref()
    else {
        return false;
    };
    let validator = LinkValidator {
        heads,
        tails,
        shape: shape.clone(),
    };
    // Both grammars must match the complete checked body, including bounds,
    // exact call keys and byte spelling in the selected token arm.
    [b"USize", b"Usize"].into_iter().any(|size_token| {
        validator.project(scanner, quoted, clone, append, size_token)
            .is_ok_and(|expected| expected == *body)
    })
}
