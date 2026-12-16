//! Closed typed projection for the compiler's ordered literal rewrite arms.
use super::{
    source_rewrite::{
        add, assign, bind, branch, byte, comparison, index, integer, length, literal, local, window,
    },
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression as E, OwnerBorrow, OwnerKind,
    PackageCall, PackageCallSignature, ScalarBody, ScalarType, Statement as S, TEMPORARY_ID_BASE,
};
use crate::{invalid, Result};

pub const MULTI_SIGNATURE: &str = "(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec";
pub const LEAF_SIGNATURE: &str = "(input: ByteSlice) -> ByteVec";

#[derive(Debug, Clone)]
pub struct Choice {
    pub input: Vec<u8>,
    pub header: Vec<u8>,
    pub main: bool,
    pub scanner: bool,
    pub projector: bool,
    pub header_kind: u8,
}

#[derive(Debug, Clone)]
pub struct MatchKey {
    pub implementation: Vec<u8>,
    pub signature: Vec<u8>,
    pub source_signature: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Rewrite {
    pub choices: Vec<Choice>,
    /// The matched implementation, public signature and original source
    /// signature are byte data. They are separate from executable call pins.
    pub metadata: Option<(Vec<u8>, Vec<MatchKey>)>,
    pub operands: Vec<Vec<u8>>,
    pub replacements: Vec<Vec<u8>>,
    pub leaf_operands: Vec<Vec<u8>>,
    pub leaf_replacements: Vec<Vec<u8>>,
    pub bytes_helper: Vec<u8>,
    pub append_helper: Vec<u8>,
    pub legacy_prologue: Vec<u8>,
    pub scanner_operand: Vec<u8>,
    pub scanner_replacement: Vec<u8>,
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

fn flag(value: bool) -> E {
    E::Bool { value }
}

fn not(operand: E) -> E {
    E::LogicalNot {
        operand: Box::new(operand),
    }
}

fn shared() -> BodyType {
    BodyType::Sequence {
        role: BorrowRole::Shared,
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
    }
}

fn view(bytes: &[u8]) -> E {
    window(literal(bytes), integer(0), None)
}

fn table(items: &[Vec<u8>]) -> (BodyType, E) {
    let length = items.len() as u64;
    (
        BodyType::Array {
            length,
            element: Box::new(shared()),
        },
        E::ArrayLiteral {
            length,
            elements: items.iter().map(|item| view(item)).collect(),
        },
    )
}

impl Rewrite {
    /// After selecting a row by exact equality, the only jumps are
    /// forward inside that known byte string. Token widths are nonzero
    /// and checked against the selected window before any dynamic view.
    pub(crate) fn project(&self, clone: &PackageCall, append: &PackageCall) -> Result<ScalarBody> {
        use Comparison::{Equal, Less, LessOrEqual, NotEqual};
        let multi = self.metadata.is_some();
        let pin = |value: &[u8]| {
            std::str::from_utf8(value).is_ok_and(|value| crate::check_hash(value).is_ok())
        };
        if self.choices.len() != if multi { 4 } else { 20 }
            || self.operands.len() != self.replacements.len()
            || self.leaf_operands.len() != self.leaf_replacements.len()
            || self.operands.is_empty()
            || (!multi && self.leaf_operands.is_empty())
            || self
                .operands
                .iter()
                .chain(&self.leaf_operands)
                .any(Vec::is_empty)
            || self
                .choices
                .iter()
                .any(|arm| arm.main && arm.input.len() <= 2484)
            || self.metadata.as_ref().is_some_and(|(links, arms)| {
                links.len() != 128
                    || !links.chunks_exact(64).all(pin)
                    || arms.len() != self.choices.len()
                    || arms
                        .iter()
                        .any(|arm| !pin(&arm.implementation) || !pin(&arm.signature))
                    || self.choices[0].input.len() <= 2188
            })
        {
            return Err(invalid(
                "command rewrite requires complete bounded choices and nonempty scan tokens",
            ));
        }
        if clone.qualified_interface != "stdlib.to_vec"
            || append.qualified_interface != "stdlib.extend_from_slice"
        {
            return Err(invalid(
                "command rewrite requires exact clone and append specializations",
            ));
        }

        let size = BodyType::Scalar(ScalarType::Usize);
        let boolean = BodyType::Scalar(ScalarType::Bool);
        let vector = BodyType::Owner {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            kind: OwnerKind::Vector,
            borrow: OwnerBorrow::Owned,
        };
        let clone_type = PackageCallSignature::byte_vector(clone)?;
        let append_type = PackageCallSignature::byte_vector(append)?;
        let base = if multi { 6 } else { 1 };
        let header = base;
        let main = base + 1;
        let scanner = base + 2;
        let projector = base + 3;
        let kind = base + 4;
        let claimed = base + 5;
        let output = base + 6;
        let input_len = base + 7;
        let operands = base + 8;
        let replacements = base + 9;
        let leaf_operands = base + 10;
        let leaf_replacements = base + 11;
        let cursor = base + if multi { 10 } else { 12 };
        let unchanged = cursor + 1;
        let first_start = cursor + 2;
        let first_end = cursor + 3;
        let second_start = cursor + 4;
        let second_end = cursor + 5;
        let first_window = cursor + 6;
        let second_window = cursor + 7;
        let limit = cursor + 8;
        let delimiter = cursor + 9;
        let slot = cursor + 10;
        let count = cursor + 11;
        let token = cursor + 12;
        let width = cursor + 13;
        let token_window = cursor + 14;
        let replacement = cursor + 15;
        let clone_empty = || E::PackageCall {
            reference: clone.clone(),
            signature: clone_type.clone(),
            arguments: vec![literal(b"")],
        };
        let reject = || S::Return {
            value: clone_empty(),
        };
        let append_value = |data| S::Discard {
            value: E::PackageCall {
                reference: append.clone(),
                signature: append_type.clone(),
                arguments: vec![bind(output), data],
            },
        };
        let eq_bytes = |id, bytes: &[u8]| comparison(Equal, bind(id), literal(bytes));
        let different = |id, bytes: &[u8]| comparison(NotEqual, bind(id), literal(bytes));
        let last_window = |end| window(bind(0), bind(unchanged), Some(bind(end)));

        let mut statements = vec![];
        if let Some((links, _)) = &self.metadata {
            statements.push(branch(different(4, links), vec![reject()]));
        }
        statements.extend([
            local(header, shared(), view(b"")),
            local(main, boolean.clone(), flag(false)),
            local(scanner, boolean.clone(), flag(false)),
            local(projector, boolean, flag(false)),
            local(kind, BodyType::Scalar(ScalarType::U8), byte(0)),
            local(claimed, BodyType::boolean(), flag(false)),
        ]);
        for (index, choice) in self.choices.iter().enumerate() {
            let mut selected = Vec::new();
            let condition = if let Some((_, keys)) = &self.metadata {
                let key = &keys[index];
                let wrong_metadata = or(
                    or(
                        if index == 0 {
                            flag(false)
                        } else {
                            not(bind(5))
                        },
                        different(3, &key.signature),
                    ),
                    or(
                        different(1, &key.source_signature),
                        different(0, &choice.input),
                    ),
                );
                selected.push(branch(wrong_metadata, vec![reject()]));
                eq_bytes(2, &key.implementation)
            } else {
                eq_bytes(0, &choice.input)
            };
            selected.extend([
                assign(header, view(&choice.header)),
                assign(main, flag(choice.main)),
                assign(scanner, flag(choice.scanner)),
                assign(projector, flag(choice.projector)),
                assign(kind, byte(choice.header_kind)),
                assign(claimed, flag(true)),
            ]);
            statements.push(branch(and(not(bind(claimed)), condition), selected));
        }
        statements.push(branch(not(bind(claimed)), vec![reject()]));
        statements.push(local(output, vector.clone(), clone_empty()));
        let (bytes_helper, append_helper) = match &self.metadata {
            Some((_, keys)) => (
                eq_bytes(2, &keys[2].implementation),
                or(
                    eq_bytes(2, &keys[0].implementation),
                    eq_bytes(2, &keys[2].implementation),
                ),
            ),
            None => (
                comparison(Equal, bind(kind), byte(2)),
                comparison(NotEqual, bind(kind), byte(0)),
            ),
        };
        statements.extend([
            branch(
                bytes_helper,
                vec![append_value(literal(&self.bytes_helper))],
            ),
            branch(
                append_helper,
                vec![append_value(literal(&self.append_helper))],
            ),
            append_value(bind(header)),
            local(input_len, size.clone(), length(0)),
        ]);
        for (id, items) in [
            (operands, &self.operands),
            (replacements, &self.replacements),
        ] {
            let (ty, value) = table(items);
            statements.push(local(id, ty, value));
        }
        if !multi {
            for (id, items) in [
                (leaf_operands, &self.leaf_operands),
                (leaf_replacements, &self.leaf_replacements),
            ] {
                let (ty, value) = table(items);
                statements.push(local(id, ty, value));
            }
        }
        statements.extend([
            local(cursor, size.clone(), integer(0)),
            local(unchanged, size.clone(), integer(0)),
            local(first_start, size.clone(), bind(input_len)),
            local(first_end, size.clone(), bind(input_len)),
            local(second_start, size.clone(), bind(input_len)),
            local(second_end, size.clone(), bind(input_len)),
        ]);
        if let Some((_, keys)) = &self.metadata {
            statements.push(branch(
                and(not(bind(5)), eq_bytes(2, &keys[0].implementation)),
                vec![
                    append_value(literal(&self.legacy_prologue)),
                    assign(cursor, integer(2)),
                    assign(unchanged, integer(2)),
                    assign(first_start, integer(1634)),
                    assign(first_end, integer(2188)),
                ],
            ));
        }
        statements.push(branch(
            bind(main),
            vec![
                assign(first_start, integer(510)),
                assign(first_end, integer(653)),
                assign(second_start, integer(2003)),
                assign(second_end, integer(2484)),
            ],
        ));

        let advance = || add(bind(cursor), bind(width));
        let cursor_before = |bound| comparison(Less, bind(cursor), bind(bound));
        let cursor_at = |bound| comparison(Equal, bind(cursor), bind(bound));
        let increment = |id| assign(id, add(bind(id), integer(1)));
        let jump = |start, end, view| {
            branch(
                cursor_at(start),
                vec![
                    local(view, shared(), last_window(cursor)),
                    append_value(bind(view)),
                    assign(cursor, bind(end)),
                    assign(unchanged, bind(cursor)),
                ],
            )
        };
        let use_full_table = || or(bind(main), bind(projector));
        let mut temp = TEMPORARY_ID_BASE;
        let mut choose = |condition, ty: BodyType, yes, no| {
            let id = temp;
            temp += 1;
            let value = |initializer| S::TempLet {
                id,
                ty: ty.clone(),
                initializer,
            };
            (
                S::If {
                    condition,
                    then_branch: vec![value(yes)],
                    else_branch: vec![value(no)],
                },
                bind(id),
            )
        };
        let mut scan = vec![
            branch(not(cursor_before(input_len)), vec![S::Break]),
            jump(first_start, first_end, first_window),
            jump(second_start, second_end, second_window),
            local(limit, size.clone(), bind(input_len)),
            S::If {
                condition: cursor_before(first_start),
                then_branch: vec![assign(limit, bind(first_start))],
                else_branch: vec![branch(
                    cursor_before(second_start),
                    vec![assign(limit, bind(second_start))],
                )],
            },
            local(
                delimiter,
                BodyType::Scalar(ScalarType::U8),
                index(0, cursor),
            ),
            branch(
                or(
                    comparison(Equal, bind(delimiter), byte(b'"')),
                    comparison(Equal, bind(delimiter), byte(39)),
                ),
                vec![
                    increment(cursor),
                    S::Loop {
                        body: vec![
                            branch(
                                not(and(
                                    cursor_before(limit),
                                    comparison(NotEqual, index(0, cursor), bind(delimiter)),
                                )),
                                vec![S::Break],
                            ),
                            branch(
                                comparison(Equal, index(0, cursor), byte(b'\\')),
                                vec![increment(cursor), branch(cursor_at(limit), vec![reject()])],
                            ),
                            increment(cursor),
                        ],
                    },
                    branch(cursor_at(limit), vec![reject()]),
                    increment(cursor),
                    S::Continue,
                ],
            ),
            local(slot, size.clone(), integer(0)),
        ];
        if multi {
            scan.push(local(count, size.clone(), length(operands)));
        } else {
            let (branch, value) = choose(
                use_full_table(),
                size.clone(),
                length(operands),
                length(leaf_operands),
            );
            scan.extend([branch, local(count, size.clone(), value)]);
        }
        let mut token_scan = vec![branch(
            not(comparison(Less, bind(slot), bind(count))),
            vec![S::Break],
        )];
        if multi {
            token_scan.push(local(token, shared(), index(operands, slot)));
        } else {
            let (branch, value) = choose(
                use_full_table(),
                shared(),
                index(operands, slot),
                index(leaf_operands, slot),
            );
            token_scan.extend([branch, local(token, shared(), value)]);
        }
        token_scan.push(local(width, size.clone(), length(token)));
        let mut matched = vec![
            local(token_window, shared(), last_window(cursor)),
            append_value(bind(token_window)),
        ];
        if multi {
            matched.push(local(replacement, shared(), index(replacements, slot)));
        } else {
            let (select, value) = choose(
                use_full_table(),
                shared(),
                index(replacements, slot),
                index(leaf_replacements, slot),
            );
            matched.extend([select, local(replacement, shared(), value)]);
            matched.push(branch(
                and(
                    not(use_full_table()),
                    and(bind(scanner), eq_bytes(token, &self.scanner_operand)),
                ),
                vec![assign(replacement, view(&self.scanner_replacement))],
            ));
        }
        matched.extend([
            append_value(bind(replacement)),
            assign(cursor, advance()),
            assign(unchanged, bind(cursor)),
            S::Break,
        ]);
        token_scan.extend([
            branch(
                and(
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
                        bind(token),
                    ),
                ),
                matched,
            ),
            increment(slot),
        ]);
        scan.extend([
            S::Loop { body: token_scan },
            branch(
                comparison(Equal, bind(slot), bind(count)),
                vec![increment(cursor)],
            ),
        ]);
        // The final shared window is placed in a local, then lent to append.
        statements.push(S::Loop { body: scan });
        statements.push(local(cursor + 16, shared(), last_window(input_len)));
        statements.push(append_value(bind(cursor + 16)));
        statements.push(S::Return {
            value: bind(output),
        });

        let mut parameters = vec![shared(); if multi { 5 } else { 1 }];
        if multi {
            parameters.push(BodyType::Scalar(ScalarType::Bool));
        }
        Ok(ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters,
            result: vector,
            statements,
        })
    }
}
