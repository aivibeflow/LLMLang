//! Canonical projection and witness for the compiler's two pinned source rewrites.
use super::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression as E, LoopDirection,
    LoopMeasure, OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, Place, ScalarBody,
    ScalarType, Statement as S, TEMPORARY_ID_BASE,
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

/// The source compiler's three-signature header selection. The input
/// is an arbitrary borrowed byte sequence and the table is fixed.
#[derive(Debug, Clone)]
pub struct AuthenticatedRewrite {
    pub headers: [(Vec<u8>, Vec<u8>); 3],
    pub operands: Vec<Vec<u8>>,
    pub replacements: Vec<Vec<u8>>,
}

impl AuthenticatedRewrite {
    pub(crate) fn project(&self, clone: &PackageCall, append: &PackageCall) -> Result<ScalarBody> {
        let rewrite = SourceRewrite {
            input: Vec::new(), prefix: Vec::new(),
            operands: self.operands.clone(), replacements: self.replacements.clone(),
            preserve_quotes: true,
        };
        rewrite.project_rewrite(clone, append, Some(&self.headers))
    }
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
    /// Independently replay the pinned input as maximal literal and ordinary
    /// spans. Only exact projected bodies may use this witness. A truncated
    /// literal requests a fresh empty result, discarding the partial owner.
    /// The callback sees requests only. A false result discards all prior
    /// requests. Validation need not allocate an expanded output.
    pub fn quoted_requests(&self, copy: &PackageCall, append: &PackageCall,
                           mut request: impl FnMut(&[u8])) -> Result<bool> {
        self.project(copy, append)?;
        if !self.preserve_quotes || self.operands.iter().any(|key|
            key.iter().any(|b| matches!(b, 34 | 39))) {
            return Err(invalid("expected delimiter-free quoted replacement keys"));
        }
        request(&self.prefix);
        let mut input = self.input.as_slice();
        while let Some(&first) = input.first() {
            if matches!(first, 34 | 39) {
                // Escape exactly one byte, including a delimiter or a backslash.
                let mut iter = input[1..].iter();
                loop {
                    match iter.next() {
                        Some(&byte) if byte == first => break,
                        Some(92) => if iter.next().is_none() { return Ok(false); },
                        Some(_) => (),
                        None => return Ok(false),
                    }
                }
                let end = input.len() - iter.as_slice().len();
                request(&input[..end]);
                input = &input[end..];
            } else if let Some((i, rest)) = self.operands.iter().enumerate()
                .find_map(|(i, key)| input.strip_prefix(key.as_slice()).map(|rest| (i, rest)))
            {
                request(&self.replacements[i]);
                input = rest;
            } else {
                request(&input[..1]);
                input = &input[1..];
            }
        }
        Ok(true)
    }


    /// Each continuing path advances within the original shared input.
    /// The slot loop can select only a nonempty operand. A match proves
    /// its extent before slicing and appending. The quote walk checks
    /// remaining input before the second byte of an escaped pair.
    pub fn project(&self, clone: &PackageCall, append: &PackageCall) -> Result<ScalarBody> {
        self.project_rewrite(clone, append, None)
    }

    fn project_rewrite(
        &self, clone: &PackageCall, append: &PackageCall, headers: Option<&[(Vec<u8>, Vec<u8>); 3]>,
    ) -> Result<ScalarBody> {
        use Comparison::{Equal, Less, LessOrEqual, NotEqual};
        let count = match headers {
            Some(_) => 7,
            None if self.preserve_quotes => 4,
            None => 13,
        };
        if self.operands.len() != count
            || self.replacements.len() != count
            || self.operands.iter().any(Vec::is_empty)
            || (headers.is_none() && self.input.is_empty())
            || !self.fits_record_budget(headers)
        {
            return Err(invalid("source rewrite requires a bounded input and complete paired nonempty operand table"));
        }
        let clone_type = PackageCallSignature::byte_vector(clone)?;
        let append_type = PackageCallSignature::byte_vector(append)?;
        if !crate::canonical_ast::ByteVectorOperation::pair(clone, append)
        {
            return Err(invalid(
                "source rewrite requires its exact ordered vector requirements",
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
            arguments: vec![bytes],
        };
        let append_bytes = |bytes| S::Discard {
            value: E::PackageCall {
                reference: append.clone(),
                signature: append_type.clone(),
                arguments: vec![bind(3), bytes],
            },
        };
        let reject = || S::Return {
            value: clone_bytes(literal(b"")),
        };
        let (operands, replacements, len) = if headers.is_some() { (4, 5, 6) } else { (1, 2, 4) };
        let cursor = len + 1;
        let unchanged = len + 2;
        let slot = len + if self.preserve_quotes { 4 } else { 3 };
        let operand = slot + if headers.is_some() { 2 } else { 1 };
        let width = operand + 1;
        let count_value = || if headers.is_some() { bind(slot + 1) } else { integer(count as u64) };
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
            let delimiter = len + 3;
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
        walk.push(local(slot, size.clone(), integer(0)));
        if headers.is_some() {
            walk.push(local(slot + 1, size.clone(), length(operands)));
        }
        walk.extend([
            S::While {
                condition: comparison(Less, bind(slot), count_value()),
                measure: LoopMeasure {
                    counter: slot,
                    bound: count_value(),
                    direction: LoopDirection::IncrementToBound,
                },
                body: vec![
                    local(operand, shared.clone(), index(operands, slot)),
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
                            append_bytes(index(replacements, slot)),
                            assign(cursor, advance()),
                            assign(unchanged, bind(cursor)),
                            S::Break,
                        ],
                    ),
                    inc(slot),
                ],
            },
            branch(
                comparison(Equal, bind(slot), count_value()),
                vec![inc(cursor)],
            ),
        ]);
        let mut parameters = vec![shared.clone()];
        let tables = [
            local(operands, table.clone(), table_values(&self.operands)),
            local(replacements, table, table_values(&self.replacements)),
        ];
        let mut statements = if let Some(headers) = headers {
            parameters.push(shared.clone());
            let choose = |index: usize, other: Vec<S>| {
                let id = TEMPORARY_ID_BASE + index as u32;
                S::If {
                    condition: comparison(Equal, bind(1), literal(&headers[index].0)),
                    then_branch: vec![S::TempLet {
                        id, ty: shared.clone(),
                        initializer: window(literal(&headers[index].1), integer(0), None),
                    }],
                    else_branch: other,
                }
            };
            let alternative = |index: usize, other: Vec<S>| vec![
                choose(index, other),
                S::TempLet { id: TEMPORARY_ID_BASE + index as u32 - 1,
                    ty: shared.clone(), initializer: bind(TEMPORARY_ID_BASE + index as u32) },
            ];
            let mut statements = vec![
                choose(0, alternative(1, alternative(2, vec![reject()]))),
                local(2, shared, bind(TEMPORARY_ID_BASE)),
                local(3, vector.clone(), clone_bytes(bind(2))),
            ];
            statements.extend(tables);
            statements
        } else {
            let mut statements = vec![branch(
                comparison(NotEqual, bind(0), literal(&self.input)), vec![reject()],
            )];
            statements.extend(tables);
            statements.push(local(3, vector.clone(), clone_bytes(literal(&self.prefix))));
            statements
        };
        let suffix_end = headers.map(|_| bind(len));
        statements.extend([
            local(len, size.clone(), length(0)),
            local(cursor, size.clone(), integer(0)),
            local(unchanged, size, integer(0)),
            S::While { condition: before_end(), measure: measure(), body: walk },
            append_bytes(window(bind(0), bind(unchanged), suffix_end)),
            S::Return { value: bind(3) },
        ]);
        Ok(ScalarBody { callable_form: Default::default(), callable_kind: Default::default(),
            parameters, result: vector, statements })
    }

    fn fits_record_budget(&self, headers: Option<&[(Vec<u8>, Vec<u8>); 3]>) -> bool {
        self.operands
            .iter()
            .chain(&self.replacements)
            .chain(headers.into_iter().flatten().flat_map(|(signature, header)| [signature, header]))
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


pub(super) fn checked_authenticated_body(body: &ScalarBody) -> bool {
    let Some((rewrite, clone, append)) = authenticated_from_body(body) else { return false };
    rewrite.project(clone, append).is_ok_and(|expected| expected == *body)
}

fn authenticated_from_body(body: &ScalarBody) -> Option<(AuthenticatedRewrite, &PackageCall, &PackageCall)> {
    let [head, _, S::Let { initializer: E::PackageCall { reference: clone, .. }, .. },
        S::Let { initializer: E::ArrayLiteral { elements: operands, .. }, .. },
        S::Let { initializer: E::ArrayLiteral { elements: replacements, .. }, .. },
        _, _, _, _, S::Discard { value: E::PackageCall { reference: append, .. } }, _] = body.statements.as_slice()
    else { return None };
    fn header(statement: &S) -> Option<((Vec<u8>, Vec<u8>), &[S])> {
        let S::If { condition: E::Compare { right, .. }, then_branch, else_branch } = statement else { return None };
        let E::ByteString { bytes: signature, .. } = right.as_ref() else { return None };
        let [S::TempLet { initializer: E::RangeSlice { base, .. }, .. }] = then_branch.as_slice() else { return None };
        let E::ByteString { bytes: prefix, .. } = base.as_ref() else { return None };
        Some(((signature.clone(), prefix.clone()), else_branch))
    }
    let (first, rest) = header(head)?;
    let (second, rest) = header(rest.first()?)?;
    let (third, _) = header(rest.first()?)?;
    Some((AuthenticatedRewrite { headers: [first, second, third],
        operands: table(operands)?, replacements: table(replacements)? }, clone, append))
}
