//! Canonical projection and witness for the compiler's two pinned source rewrites.
use super::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression as E, LoopDirection,
    LoopMeasure, OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, Place, ScalarBody,
    ScalarType, Statement as S,
};
use crate::{invalid, Result};

#[derive(Debug, Clone)]
pub struct SourceRewrite {
    pub input: Vec<u8>,
    pub operands: Vec<Vec<u8>>,
    pub replacements: Vec<Vec<u8>>,
    pub prefix: Vec<u8>,
    pub preserve_quotes: bool,
}

pub(super) fn local(id: u32, ty: BodyType, initializer: E) -> S {
    S::Let {
        id,
        ty,
        initializer,
    }
}
pub(super) fn bind(id: u32) -> E {
    E::Binding { id }
}
pub(super) fn literal(value: &[u8]) -> E {
    E::ByteString {
        length: value.len() as u64,
        bytes: value.to_vec(),
    }
}
pub(super) fn integer(value: u64) -> E {
    E::Integer {
        ty: ScalarType::Usize,
        value: value.to_string(),
    }
}
pub(super) fn byte(value: u8) -> E {
    E::Integer {
        ty: ScalarType::U8,
        value: value.to_string(),
    }
}
pub(super) fn assign(id: u32, value: E) -> S {
    S::Assign {
        place: Place::Local { id },
        value,
    }
}
pub(super) fn comparison(operator: Comparison, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}
fn arithmetic(operator: CheckedArithmetic, left: E, right: E) -> E {
    E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}
pub(super) fn add(left: E, right: E) -> E {
    arithmetic(CheckedArithmetic::Add, left, right)
}
pub(super) fn window(base: E, start: E, end: Option<E>) -> E {
    E::RangeSlice {
        base: Box::new(base),
        start: Box::new(start),
        end: end.map(Box::new),
    }
}
pub(super) fn index(id: u32, slot: u32) -> E {
    E::Index {
        base: Box::new(bind(id)),
        index: Box::new(bind(slot)),
    }
}
pub(super) fn length(id: u32) -> E {
    E::SliceLen {
        operand: Box::new(bind(id)),
    }
}
pub(super) fn branch(condition: E, then_branch: Vec<S>) -> S {
    S::If {
        condition,
        then_branch,
        else_branch: Vec::new(),
    }
}

impl SourceRewrite {
    /// Each continuing path advances within the original shared input.
    /// The slot loop can select only a nonempty operand. A match proves
    /// its extent before slicing and appending. The quote walk checks
    /// remaining input before the second byte of an escaped pair.
    pub(crate) fn project(&self, clone: &PackageCall, append: &PackageCall) -> Result<ScalarBody> {
        use Comparison::{Equal, Less, LessOrEqual, NotEqual};
        let count = if self.preserve_quotes { 4 } else { 13 };
        if self.operands.len() != count
            || self.replacements.len() != count
            || self.operands.iter().any(Vec::is_empty)
            || self.input.is_empty()
            || !self.fits_record_budget()
        {
            return Err(invalid("source rewrite requires a bounded input and complete paired nonempty operand table"));
        }
        let clone_type = PackageCallSignature::byte_vector(clone)?;
        let append_type = PackageCallSignature::byte_vector(append)?;
        if clone.qualified_interface != "stdlib.to_vec"
            || append.qualified_interface != "stdlib.extend_from_slice"
        {
            return Err(invalid(
                "source rewrite requires its exact ordered stdlib requirements",
            ));
        }
        let size = BodyType::Scalar(ScalarType::Usize);
        let shared = BodyType::Sequence {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            role: BorrowRole::Shared,
        };
        let table = BodyType::Array {
            element: Box::new(shared.clone()),
            length: count as u64,
        };
        let vector = BodyType::Owner {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            kind: OwnerKind::Vector,
            borrow: OwnerBorrow::Owned,
        };
        let table_values = |items: &[Vec<u8>]| E::ArrayLiteral {
            length: items.len() as u64,
            elements: items
                .iter()
                .map(|bytes| window(literal(bytes), integer(0), None))
                .collect(),
        };
        let clone_bytes = |bytes| E::PackageCall {
            reference: clone.clone(),
            signature: clone_type.clone(),
            arguments: vec![literal(bytes)],
        };
        let append_bytes = |bytes| S::Discard {
            value: E::PackageCall {
                reference: append.clone(),
                signature: append_type.clone(),
                arguments: vec![bind(3), bytes],
            },
        };
        let reject = || S::Return {
            value: clone_bytes(b""),
        };
        let len = 4;
        let cursor = 5;
        let unchanged = 6;
        let slot = if self.preserve_quotes { 8 } else { 7 };
        let operand = slot + 1;
        let width = slot + 2;
        let inc = |id| assign(id, add(bind(id), integer(1)));
        let before_end = || comparison(Less, bind(cursor), bind(len));
        let at_end = || comparison(Equal, bind(cursor), bind(len));
        let advance = || add(bind(cursor), bind(width));
        let measure = || LoopMeasure {
            counter: cursor,
            bound: bind(len),
            direction: LoopDirection::ConsumeByteWindow,
        };
        let mut walk = Vec::new();
        if self.preserve_quotes {
            let current = || index(0, cursor);
            let delimiter = 7;
            walk.extend([
                local(delimiter, BodyType::Scalar(ScalarType::U8), current()),
                branch(
                    E::LogicalOr {
                        left: Box::new(comparison(Equal, bind(delimiter), byte(b'"'))),
                        right: Box::new(comparison(Equal, bind(delimiter), byte(39))),
                    },
                    vec![
                        inc(cursor),
                        S::While {
                            condition: E::LogicalAnd {
                                left: Box::new(before_end()),
                                right: Box::new(comparison(NotEqual, current(), bind(delimiter))),
                            },
                            body: vec![
                                branch(
                                    comparison(Equal, current(), byte(b'\\')),
                                    vec![inc(cursor), branch(at_end(), vec![reject()])],
                                ),
                                inc(cursor),
                            ],
                            measure: measure(),
                        },
                        branch(at_end(), vec![reject()]),
                        inc(cursor),
                        S::Continue,
                    ],
                ),
            ]);
        }
        walk.extend([
            local(slot, size.clone(), integer(0)),
            S::While {
                condition: comparison(Less, bind(slot), integer(count as u64)),
                measure: LoopMeasure {
                    counter: slot,
                    bound: integer(count as u64),
                    direction: LoopDirection::IncrementToBound,
                },
                body: vec![
                    local(operand, shared.clone(), index(1, slot)),
                    local(width, size.clone(), length(operand)),
                    branch(
                        E::LogicalAnd {
                            left: Box::new(comparison(
                                LessOrEqual,
                                bind(width),
                                arithmetic(CheckedArithmetic::Subtract, bind(len), bind(cursor)),
                            )),
                            right: Box::new(comparison(
                                Equal,
                                window(bind(0), bind(cursor), Some(advance())),
                                bind(operand),
                            )),
                        },
                        vec![
                            append_bytes(window(bind(0), bind(unchanged), Some(bind(cursor)))),
                            append_bytes(index(2, slot)),
                            assign(cursor, advance()),
                            assign(unchanged, bind(cursor)),
                            S::Break,
                        ],
                    ),
                    inc(slot),
                ],
            },
            branch(
                comparison(Equal, bind(slot), integer(count as u64)),
                vec![inc(cursor)],
            ),
        ]);
        Ok(ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![shared],
            result: vector.clone(),
            statements: vec![
                branch(
                    comparison(NotEqual, bind(0), literal(&self.input)),
                    vec![reject()],
                ),
                local(1, table.clone(), table_values(&self.operands)),
                local(2, table, table_values(&self.replacements)),
                local(3, vector, clone_bytes(&self.prefix)),
                local(len, size.clone(), length(0)),
                local(cursor, size.clone(), integer(0)),
                local(unchanged, size, integer(0)),
                S::While {
                    condition: before_end(),
                    measure: measure(),
                    body: walk,
                },
                append_bytes(window(bind(0), bind(unchanged), None)),
                S::Return { value: bind(3) },
            ],
        })
    }

    fn fits_record_budget(&self) -> bool {
        self.operands
            .iter()
            .chain(&self.replacements)
            .try_fold(
                self.input
                    .len()
                    .checked_add(self.prefix.len())
                    .unwrap_or(usize::MAX),
                |total, literal| total.checked_add(literal.len()),
            )
            .is_some_and(|total| total <= crate::MAX_RECORD)
    }
}

/// Re-derive the closed progress witness before the ordinary statement
/// checker allows this loop direction or the extra shared append operands.
pub(super) fn checked_body(body: &ScalarBody) -> bool {
    let [S::If {
        condition: E::Compare { right, .. },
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
    }, S::Let {
        initializer:
            E::PackageCall {
                reference: clone,
                arguments,
                ..
            },
        ..
    }, _, _, _, _, S::Discard {
        value: E::PackageCall {
            reference: append, ..
        },
    }, _] = body.statements.as_slice()
    else {
        return false;
    };
    let (E::ByteString { bytes: input, .. }, [E::ByteString { bytes: prefix, .. }]) =
        (right.as_ref(), arguments.as_slice())
    else {
        return false;
    };
    fn table(items: &[E]) -> Option<Vec<Vec<u8>>> {
        items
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
    let (Some(operands), Some(replacements)) = (table(operands), table(replacements)) else {
        return false;
    };
    let rewrite = SourceRewrite {
        input: input.clone(),
        preserve_quotes: operands.len() == 4,
        operands,
        replacements,
        prefix: prefix.clone(),
    };
    rewrite
        .project(clone, append)
        .is_ok_and(|expected| expected == *body)
}
