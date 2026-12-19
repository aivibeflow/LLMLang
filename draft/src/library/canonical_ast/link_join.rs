//! Canonical projection of the compiler's borrowed token join.
use super::{
    source_rewrite::{assign, bind, branch, comparison, integer, length, literal, local, window},
    ArgumentRole, BodyType, BorrowRole, ByteRange, Comparison, DirectCall, DirectCallSignature,
    Expression as E, MatchArm, OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, Pattern,
    ScalarBody, ScalarType, Statement as S, TEMPORARY_ID_BASE,
};
use crate::{invalid, Result};

pub const SIGNATURE: &str = "(input: ByteSlice, links: ByteSlice) -> ByteVec";
pub const MARKERS: [&[u8]; 4] = [
    b"<offset implementation>",
    b"<offset contract>",
    b"<read implementation>",
    b"<read contract>",
];

#[derive(Debug, Clone)]
pub struct LinkJoin {
    pub tokens: Vec<Vec<u8>>,
    pub chunks: [Vec<u8>; 4],
}

impl LinkJoin {
    pub(crate) fn project(
        &self,
        scanner: &DirectCall,
        quoted: &DirectCall,
        clone: &PackageCall,
        append: &PackageCall,
    ) -> Result<ScalarBody> {
        use Comparison::{Equal, Greater, NotEqual};
        if self.tokens.len() != 133
            || self.tokens.last().is_none_or(|token| !token.is_empty())
            || self.tokens[..132].iter().any(Vec::is_empty)
            || self
                .tokens
                .iter()
                .chain(&self.chunks)
                .try_fold(0_usize, |size, item| size.checked_add(item.len()))
                .is_none_or(|size| size > crate::MAX_RECORD)
        {
            return Err(invalid(
                "link join requires the complete bounded token table and its final empty token",
            ));
        }
        let clone_type = PackageCallSignature::byte_vector(clone)?;
        let append_type = PackageCallSignature::byte_vector(append)?;
        if clone.qualified_interface != "stdlib.to_vec"
            || append.qualified_interface != "stdlib.extend_from_slice"
        {
            return Err(invalid(
                "link join requires its exact ordered vector operations",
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
        let clone_bytes = |bytes| E::PackageCall {
            reference: clone.clone(),
            signature: clone_type.clone(),
            arguments: vec![literal(bytes)],
        };
        let append_bytes = |output, bytes| S::Discard {
            value: E::PackageCall {
                reference: append.clone(),
                signature: append_type.clone(),
                arguments: vec![bind(output), bytes],
            },
        };
        let reject = || S::Return {
            value: clone_bytes(b""),
        };
        let links = |index: u64| {
            window(
                bind(1),
                integer(64 * index),
                Some(integer(64 * (index + 1))),
            )
        };
        let whole = |id| window(bind(id), integer(0), None);
        let call = |reference: &DirectCall, expected| E::DirectCall {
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
            arguments: vec![bind(0), bind(5), expected],
        };
        // A shared descriptor is copied from the immutable table; neither
        // the table nor the link payload is consumed by the exact providers.
        let mut nested = None;
        for slot in (0..4).rev() {
            let join = TEMPORARY_ID_BASE + slot;
            let temp = |initializer| S::TempLet {
                id: join,
                ty: size.clone(),
                initializer,
            };
            let else_branch = match nested.take() {
                Some(inner) => vec![inner, temp(bind(join + 1))],
                None => vec![temp(call(scanner, bind(6)))],
            };
            nested = Some(S::If {
                condition: comparison(Equal, bind(6), literal(MARKERS[slot as usize])),
                then_branch: vec![temp(call(quoted, links(u64::from(slot))))],
                else_branch,
            });
        }
        let mut statements = vec![
            branch(
                E::LogicalOr {
                    left: Box::new(comparison(NotEqual, length(1), integer(256))),
                    right: Box::new(comparison(Equal, links(0), links(2))),
                },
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
                BodyType::Array {
                    element: Box::new(shared.clone()),
                    length: self.tokens.len() as u64,
                },
                E::ArrayLiteral {
                    length: self.tokens.len() as u64,
                    elements: self
                        .tokens
                        .iter()
                        .map(|token| window(literal(token), integer(0), None))
                        .collect(),
                },
            ),
            local(4, size.clone(), length(0)),
            local(5, size.clone(), integer(0)),
            S::For {
                iterator: whole(3),
                pattern: Pattern::Binding { id: 6 },
                body: vec![
                    nested.expect("four link branches"),
                    assign(5, bind(TEMPORARY_ID_BASE)),
                    branch(comparison(Greater, bind(5), bind(4)), vec![reject()]),
                ],
            },
            branch(comparison(NotEqual, bind(5), bind(4)), vec![reject()]),
        ];
        for (owner, slot) in [(7, 0), (8, 2)] {
            statements.extend([
                local(owner, vector.clone(), clone_bytes(b"pinned_")),
                append_bytes(owner, links(slot)),
                append_bytes(owner, literal(b"_")),
                append_bytes(owner, links(slot + 1)),
            ]);
        }
        statements.extend([
            local(9, vector.clone(), clone_bytes(&self.chunks[0])),
            append_bytes(9, whole(7)),
            append_bytes(9, literal(&self.chunks[1])),
            append_bytes(9, whole(8)),
            append_bytes(9, literal(&self.chunks[2])),
            append_bytes(9, whole(8)),
            append_bytes(9, literal(&self.chunks[3])),
            S::Return { value: bind(9) },
        ]);
        Ok(ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![shared.clone(), shared],
            result: vector,
            statements,
        })
    }
}

/// Only the fully reconstructed link join can copy borrowed table entries
/// and pass its four guarded link ranges to the exact quoted-pin reader.
pub(super) fn checked_body(body: &ScalarBody) -> bool {
    let xs = &body.statements;
    if xs.len() != 23 {
        return false;
    }
    let S::Let {
        initializer: E::ArrayLiteral { elements, .. },
        ..
    } = &xs[2]
    else {
        return false;
    };
    let tokens = elements
        .iter()
        .map(|entry| {
            let E::RangeSlice { base, .. } = entry else {
                return None;
            };
            let E::ByteString { bytes, .. } = base.as_ref() else {
                return None;
            };
            Some(bytes.clone())
        })
        .collect::<Option<Vec<_>>>();
    let Some(tokens) = tokens else {
        return false;
    };
    let S::For { body: steps, .. } = &xs[5] else {
        return false;
    };
    let Some(S::If {
        then_branch,
        else_branch,
        ..
    }) = steps.first()
    else {
        return false;
    };
    fn direct(stmts: &[S]) -> Option<&DirectCall> {
        match stmts.first()? {
            S::TempLet {
                initializer: E::DirectCall { reference, .. },
                ..
            } => Some(reference),
            S::If { else_branch, .. } => direct(else_branch),
            _ => None,
        }
    }
    let (Some(quoted), Some(scanner)) = (direct(then_branch), direct(else_branch)) else {
        return false;
    };
    let S::Let {
        initializer:
            E::PackageCall {
                reference: clone,
                arguments,
                ..
            },
        ..
    } = &xs[15]
    else {
        return false;
    };
    let [E::ByteString { bytes: first, .. }] = arguments.as_slice() else {
        return false;
    };
    let mut chunks = [first.clone(), Vec::new(), Vec::new(), Vec::new()];
    let S::Discard {
        value: E::PackageCall {
            reference: append, ..
        },
    } = &xs[16]
    else {
        return false;
    };
    for (slot, statement) in [17, 19, 21].into_iter().enumerate() {
        let S::Discard {
            value: E::PackageCall { arguments, .. },
        } = &xs[statement]
        else {
            return false;
        };
        let [_, E::ByteString { bytes, .. }] = arguments.as_slice() else {
            return false;
        };
        chunks[slot + 1] = bytes.clone();
    }
    let join = LinkJoin { tokens, chunks };
    join.project(scanner, quoted, clone, append)
        .is_ok_and(|expected| expected == *body)
}
