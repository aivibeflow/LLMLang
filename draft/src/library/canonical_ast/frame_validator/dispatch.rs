//! Check the archived opcode rules against the exact typed validator.
pub mod branch_open;
pub mod loop_open;
pub mod transition;

use super::super::{stride_outcome::false_return, Place};
use super::{
    binding as b, checked_calls, integer, BodyType, CheckedArithmetic as Math,
    Comparison as Compare, Expression as E, ScalarBody, ScalarType, Statement as S, BODY_HASH,
};
use crate::{invalid, Result};
use serde::Serialize;

#[derive(Serialize)]
pub struct DispatchArm {
    pub path: String,
    pub opcodes: String,
}

/// Structural correspondence under the separately checked frame and state premises.
#[derive(Serialize)]
pub struct DispatchFact {
    pub status: &'static str,
    pub body_hash: &'static str,
    pub header_rejection: String,
    pub dispatch: String,
    pub fallback: String,
    pub final_return: String,
    pub arms: Vec<DispatchArm>,
    pub scope: &'static str,
}

fn byte(value: u8) -> E {
    integer(ScalarType::U8, u64::from(value))
}
fn size(value: u64) -> E {
    integer(ScalarType::Usize, value)
}
fn boolean(value: bool) -> E {
    E::Bool { value }
}
fn cmp(operator: Compare, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}
fn eq(left: E, right: E) -> E {
    cmp(Compare::Equal, left, right)
}
fn ne(left: E, right: E) -> E {
    cmp(Compare::NotEqual, left, right)
}
fn lt(left: E, right: E) -> E {
    cmp(Compare::Less, left, right)
}
fn gt(left: E, right: E) -> E {
    cmp(Compare::Greater, left, right)
}
fn le(left: E, right: E) -> E {
    cmp(Compare::LessOrEqual, left, right)
}
fn not(value: E) -> E {
    E::LogicalNot {
        operand: Box::new(value),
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
fn all<const N: usize>(first: E, rest: [E; N]) -> E {
    rest.into_iter().fold(first, and)
}
fn any<const N: usize>(first: E, rest: [E; N]) -> E {
    rest.into_iter().fold(first, or)
}
fn math(operator: Math, left: E, right: E) -> E {
    E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}
fn advance(id: u32, by: u64) -> E {
    math(Math::Add, b(id), size(by))
}
fn at(base: u32, index: E) -> E {
    E::Index {
        base: Box::new(b(base)),
        index: Box::new(index),
    }
}
fn widen(id: u32) -> E {
    E::IntegerConversion {
        source: ScalarType::U8,
        target: ScalarType::Usize,
        mode: super::ConversionMode::Proof,
        operand: Box::new(b(id)),
    }
}
fn set(id: u32, value: E) -> S {
    S::Assign {
        place: Place::Local { id },
        value,
    }
}
fn element(array: u32, index: u32, value: E) -> S {
    S::Assign {
        place: Place::Element {
            base: Box::new(b(array)),
            index: Box::new(b(index)),
        },
        value,
    }
}
fn rejects(statement: &S, expected: E) -> bool {
    matches!(statement, S::If { condition, then_branch, else_branch }
        if *condition == expected && else_branch.is_empty() && false_return(then_branch))
}
fn local(statement: &S, ty: ScalarType, expected: &E) -> Option<u32> {
    match statement {
        S::Let {
            id,
            ty: BodyType::Scalar(actual),
            initializer,
        } if *actual == ty && initializer == expected => Some(*id),
        _ => None,
    }
}
fn array(statement: &S, ty: ScalarType, expected: &E) -> Option<u32> {
    match statement {
        S::Let {
            id,
            ty:
                BodyType::Array {
                    element,
                    length: 256,
                },
            initializer:
                E::ArrayLiteral {
                    length: 256,
                    elements,
                },
        } if **element == BodyType::Scalar(ty)
            && elements.len() == 256
            && elements.iter().all(|element| element == expected) =>
        {
            Some(*id)
        }
        _ => None,
    }
}
fn joined(arm: &[S], ty: ScalarType, value: &E) -> Option<u32> {
    match arm {
        [S::TempLet {
            id,
            ty: BodyType::Scalar(actual),
            initializer,
        }] if *actual == ty && initializer == value => Some(*id),
        _ => None,
    }
}
fn choice(statement: &S, condition: E, ty: ScalarType, yes: E, no: E) -> Option<u32> {
    let S::If {
        condition: actual,
        then_branch,
        else_branch,
    } = statement
    else {
        return None;
    };
    if *actual != condition {
        return None;
    }
    let yes_id = joined(then_branch, ty, &yes)?;
    (joined(else_branch, ty, &no) == Some(yes_id)).then_some(yes_id)
}

struct Header {
    wide: u32,
    storage: u32,
    loops: u32,
    reads: u32,
    guards: u32,
    input_arity: u32,
}

fn check_header(statements: &[S]) -> Option<Header> {
    let [wide, storage, loops, reads, guards, reject, arity, ..] = statements else {
        return None;
    };
    let input = |position| at(0, size(position));
    let profile = |tag| eq(input(2), byte(tag));
    let wide = local(wide, ScalarType::Bool, &profile(b'W'))?;
    let storage = local(storage, ScalarType::Bool, &or(profile(b'B'), b(wide)))?;
    let loops = local(loops, ScalarType::Bool, &or(profile(b'L'), b(storage)))?;
    let reads = local(reads, ScalarType::Bool, &profile(b'R'))?;
    let guards = local(
        guards,
        ScalarType::Bool,
        &any(profile(b'X'), [b(loops), b(reads)]),
    )?;
    let invalid_header = any(
        ne(input(0), byte(b'L')),
        [
            ne(input(1), byte(b'S')),
            and(ne(input(2), byte(b'1')), not(b(guards))),
            gt(input(3), byte(2)),
            and(b(reads), ne(input(3), byte(2))),
        ],
    );
    if !rejects(reject, invalid_header) {
        return None;
    }
    let input_arity = local(arity, ScalarType::U8, &input(3))?;
    Some(Header {
        wide,
        storage,
        loops,
        reads,
        guards,
        input_arity,
    })
}

struct State {
    kinds: u32,
    mutable: u32,
    start: u32,
    end: u32,
    closer: u32,
    saw_exit: u32,
    index: u32,
    count: u32,
}
struct Record {
    opcode: u32,
    first: u32,
    second: u32,
    third: u32,
    last_zero: u32,
    trailing: u32,
    unary: u32,
    left: u32,
    right: u32,
}

fn check_record(records: &[S], state: &State, offset: u32, opcode: u32) -> Option<Record> {
    let [first, second, third, last_zero, trailing, unary, left_choice, left, right_choice, right, ..] =
        records
    else {
        return None;
    };
    let operand = |slot| at(0, advance(offset, slot));
    let widening = |slot| E::IntegerConversion {
        source: ScalarType::U8,
        target: ScalarType::Usize,
        mode: super::ConversionMode::Proof,
        operand: Box::new(operand(slot)),
    };
    let first = local(first, ScalarType::Usize, &widening(1))?;
    let second = local(second, ScalarType::Usize, &widening(2))?;
    let third = local(third, ScalarType::Usize, &widening(3))?;
    let last_zero = local(last_zero, ScalarType::Bool, &eq(operand(4), byte(0)))?;
    let trailing = local(
        trailing,
        ScalarType::Bool,
        &and(eq(b(third), size(0)), b(last_zero)),
    )?;
    let unary = local(
        unary,
        ScalarType::Bool,
        &and(eq(b(second), size(0)), b(trailing)),
    )?;
    let guarded_read = |statement: &S, operand| {
        choice(
            statement,
            lt(b(operand), b(state.index)),
            ScalarType::U8,
            at(state.kinds, b(operand)),
            byte(0),
        )
    };
    let left = local(left, ScalarType::U8, &b(guarded_read(left_choice, first)?))?;
    let right = local(
        right,
        ScalarType::U8,
        &b(guarded_read(right_choice, second)?),
    )?;
    Some(Record {
        opcode,
        first,
        second,
        third,
        last_zero,
        trailing,
        unary,
        left,
        right,
    })
}

enum Output {
    Value(E),
    Register,
    WideAllocation,
    Call,
}

struct Rule {
    tags: &'static [u8],
    guard: Option<E>,
    writes: Vec<S>,
    output: Output,
}

fn rules(h: &Header, s: &State, r: &Record) -> Vec<Rule> {
    let l = |kind| eq(b(r.left), byte(kind));
    let right = |kind| eq(b(r.right), byte(kind));
    let tag = |op| eq(b(r.opcode), byte(op));
    let end_inactive = || eq(b(s.end), size(0));
    let prior = |kind| {
        and(
            lt(b(r.third), b(s.index)),
            eq(at(s.kinds, b(r.third)), byte(kind)),
        )
    };
    let ordinary = |tags: &'static [u8], guard: E, value: u8| Rule {
        tags,
        guard: Some(guard),
        writes: Vec::new(),
        output: Output::Value(byte(value)),
    };
    let branch = |order| gt(b(order), advance(s.index, 1));
    let open = |end, closer| {
        vec![
            set(s.start, advance(s.index, 1)),
            set(s.end, b(end)),
            set(s.closer, byte(closer)),
        ]
    };
    let mut loop_writes = open(r.first, b'e');
    loop_writes.push(set(s.saw_exit, boolean(false)));
    vec![
        Rule {
            tags: b"p",
            guard: Some(and(lt(b(r.first), widen(h.input_arity)), b(r.unary))),
            writes: Vec::new(),
            output: Output::Register,
        },
        Rule {
            tags: b"c",
            guard: None,
            writes: Vec::new(),
            output: Output::Value(byte(b'i')),
        },
        ordinary(b"+-*", all(l(b'i'), [right(b'i'), b(r.trailing)]), b'i'),
        ordinary(
            b"t",
            all(b(h.guards), [le(b(r.first), size(1)), b(r.unary)]),
            b'b',
        ),
        ordinary(b"i", all(b(h.guards), [l(b'i'), b(r.unary)]), b'i'),
        ordinary(b"q", all(b(h.guards), [l(b'b'), b(r.unary)]), b'b'),
        ordinary(
            b"<=",
            all(b(h.guards), [l(b'i'), right(b'i'), b(r.trailing)]),
            b'b',
        ),
        Rule {
            tags: b"b",
            guard: Some(all(
                b(h.guards),
                [
                    end_inactive(),
                    l(b'b'),
                    b(r.trailing),
                    branch(r.second),
                    lt(b(r.second), b(s.count)),
                ],
            )),
            writes: open(r.second, b'r'),
            output: Output::Value(byte(0)),
        },
        ordinary(b"r", all(b(h.guards), [l(b'i'), b(r.unary)]), 0),
        Rule {
            tags: b"mn",
            guard: Some(all(
                b(h.loops),
                [
                    end_inactive(),
                    b(r.unary),
                    or(and(tag(b'm'), l(b'i')), and(tag(b'n'), l(b'b'))),
                ],
            )),
            writes: vec![element(s.mutable, s.index, boolean(true))],
            output: Output::Value(b(r.left)),
        },
        ordinary(
            b"s",
            all(
                b(h.loops),
                [
                    ne(b(r.left), byte(0)),
                    eq(b(r.left), b(r.right)),
                    at(s.mutable, b(r.first)),
                    b(r.trailing),
                ],
            ),
            0,
        ),
        Rule {
            tags: b"w",
            guard: Some(all(
                b(h.loops),
                [
                    end_inactive(),
                    b(r.unary),
                    gt(b(r.first), advance(s.index, 2)),
                    lt(b(r.first), b(s.count)),
                ],
            )),
            writes: loop_writes,
            output: Output::Value(byte(0)),
        },
        Rule {
            tags: b"x",
            guard: Some(all(
                b(h.loops),
                [
                    eq(b(s.closer), byte(b'e')),
                    l(b'b'),
                    eq(b(r.second), b(s.end)),
                    b(r.trailing),
                ],
            )),
            writes: vec![set(s.saw_exit, boolean(true))],
            output: Output::Value(byte(0)),
        },
        ordinary(
            b"e",
            all(
                b(h.loops),
                [
                    b(s.saw_exit),
                    eq(advance(r.first, 1), b(s.start)),
                    b(r.unary),
                ],
            ),
            0,
        ),
        ordinary(b"a", all(b(h.storage), [end_inactive(), b(r.unary)]), b'a'),
        Rule {
            tags: b"A",
            guard: Some(all(b(h.wide), [end_inactive(), b(r.trailing)])),
            writes: Vec::new(),
            output: Output::WideAllocation,
        },
        ordinary(b"l", all(b(h.wide), [l(b'a'), b(r.unary)]), b'i'),
        ordinary(
            b"d",
            all(
                b(h.wide),
                [
                    l(b'a'),
                    right(b'i'),
                    b(r.last_zero),
                    lt(b(r.third), b(s.index)),
                    eq(at(s.kinds, b(r.third)), byte(b'i')),
                ],
            ),
            b'i',
        ),
        ordinary(b"u", and(b(h.storage), b(r.unary)), b'u'),
        ordinary(b"j", all(b(h.storage), [l(b'i'), b(r.unary)]), b'u'),
        ordinary(b"k", all(b(h.storage), [l(b'u'), b(r.unary)]), b'i'),
        ordinary(
            b"R",
            all(b(h.storage), [l(b'a'), right(b'i'), b(r.trailing)]),
            b'u',
        ),
        ordinary(
            b"G",
            all(
                b(h.reads),
                [
                    l(b'v'),
                    right(b'i'),
                    b(r.last_zero),
                    lt(b(r.third), b(s.index)),
                    eq(at(s.kinds, b(r.third)), byte(b'i')),
                ],
            ),
            b'i',
        ),
        ordinary(
            b"W",
            all(
                b(h.storage),
                [
                    l(b'a'),
                    right(b'i'),
                    b(r.last_zero),
                    lt(b(r.third), b(s.index)),
                    eq(at(s.kinds, b(r.third)), byte(b'u')),
                ],
            ),
            0,
        ),
        Rule {
            tags: b"C",
            guard: Some(all(b(h.wide), [eq(b(r.first), size(0)), b(r.last_zero)])),
            writes: Vec::new(),
            output: Output::Call,
        },
    ]
}

fn arity_choice(statement: &S, arity: u32, outcomes: &[E], index: u8) -> Option<u32> {
    let [outcome, remaining @ ..] = outcomes else {
        return None;
    };
    let S::If {
        condition,
        then_branch,
        else_branch,
    } = statement
    else {
        return None;
    };
    if *condition != eq(b(arity), byte(index)) {
        return None;
    }
    let id = joined(then_branch, ScalarType::Bool, outcome)?;
    if remaining.is_empty() {
        return (joined(else_branch, ScalarType::Bool, &boolean(false)) == Some(id)).then_some(id);
    }
    let [next, continuation] = else_branch.as_slice() else {
        return None;
    };
    let nested = arity_choice(next, arity, remaining, index + 1)?;
    (joined(
        std::slice::from_ref(continuation),
        ScalarType::Bool,
        &b(nested),
    ) == Some(id))
    .then_some(id)
}

fn check_output(rule: &Rule, body: &[S], value: &E, h: &Header, s: &State, r: &Record) -> bool {
    match &rule.output {
        Output::Value(expected) => value == expected && body == rule.writes.as_slice(),
        Output::Register => {
            let [select] = body else {
                return false;
            };
            choice(
                select,
                and(b(h.reads), eq(b(r.first), size(0))),
                ScalarType::U8,
                byte(b'v'),
                byte(b'i'),
            )
            .is_some_and(|id| *value == b(id))
        }
        Output::WideAllocation => {
            let [capacity, reject] = body else {
                return false;
            };
            let expected = math(
                Math::Add,
                math(Math::Multiply, b(r.first), size(256)),
                b(r.second),
            );
            let Some(id) = local(capacity, ScalarType::Usize, &expected) else {
                return false;
            };
            *value == byte(b'a') && rejects(reject, or(eq(b(id), size(0)), gt(b(id), size(1285))))
        }
        Output::Call => {
            let [select, named, reject] = body else {
                return false;
            };
            let right_is_int = eq(b(r.right), byte(b'i'));
            let by_arity = [
                and(eq(b(r.second), size(0)), eq(b(r.third), size(0))),
                and(right_is_int.clone(), eq(b(r.third), size(0))),
                all(
                    right_is_int,
                    [
                        lt(b(r.third), b(s.index)),
                        eq(at(s.kinds, b(r.third)), byte(b'i')),
                    ],
                ),
            ];
            // C uses the second function parameter, not the frame's header arity.
            let callee_arity = 1;
            let Some(arity_result) = arity_choice(select, callee_arity, &by_arity, 0) else {
                return false;
            };
            local(named, ScalarType::Bool, &b(arity_result))
                .is_some_and(|id| *value == byte(b'i') && rejects(reject, not(b(id))))
        }
    }
}

struct PrefixPositions {
    header: usize,
    offset: usize,
    opcode: usize,
}

/// Check the complete ordered dispatch against the independent archived rule table.
pub fn checked_dispatch(body: &ScalarBody) -> Result<DispatchFact> {
    checked_calls(body)?;
    check_dispatch(body, BODY_HASH, PrefixPositions { header: 4, offset: 1, opcode: 4 })
        .map(|(dispatch, _, _)| dispatch)
}

/// Replay the archived rule table on the exact ordinary comparison body's typed paths.
pub fn checked_ordinary_dispatch(body: &ScalarBody) -> Result<DispatchFact> {
    checked_ordinary(body).map(|(dispatch, _, _)| dispatch)
}

fn checked_ordinary(body: &ScalarBody) -> Result<(DispatchFact, loop_open::LoopOpen, branch_open::BranchOpen)> {
    let expected = super::ORDINARY_BODY_HASH;
    if body.body_hash()? != expected {
        return Err(invalid("ordinary validator dispatch requires its exact typed body"));
    }
    check_dispatch(body, expected, PrefixPositions { header: 7, offset: 5, opcode: 8 })
}

fn check_dispatch(
    body: &ScalarBody,
    body_hash: &'static str,
    positions: PrefixPositions,
) -> Result<(DispatchFact, loop_open::LoopOpen, branch_open::BranchOpen)> {
    let error = || invalid("frame validator header, opcode dispatch, or closing result differs");
    let header = body.statements.get(positions.header..).and_then(check_header).ok_or_else(error)?;
    let (outer, records, measure) = body
        .statements
        .iter()
        .enumerate()
        .find_map(|(position, statement)| match statement {
            S::While { body, measure, .. } => Some((position, body, measure)),
            _ => None,
        })
        .ok_or_else(error)?;
    let E::Binding { id: count } = measure.bound else {
        return Err(error());
    };
    let [.., kinds, mutable, start, end, closer, saw_exit, index] = &body.statements[..outer]
    else {
        return Err(error());
    };
    let state = State {
        kinds: array(kinds, ScalarType::U8, &byte(0)).ok_or_else(error)?,
        mutable: array(mutable, ScalarType::Bool, &boolean(false)).ok_or_else(error)?,
        start: local(start, ScalarType::Usize, &size(0)).ok_or_else(error)?,
        end: local(end, ScalarType::Usize, &size(0)).ok_or_else(error)?,
        closer: local(closer, ScalarType::U8, &byte(0)).ok_or_else(error)?,
        saw_exit: local(saw_exit, ScalarType::Bool, &boolean(false)).ok_or_else(error)?,
        index: local(index, ScalarType::Usize, &size(0))
            .filter(|id| *id == measure.counter)
            .ok_or_else(error)?,
        count,
    };
    let Some(S::Let { id: offset, .. }) = records.get(positions.offset) else {
        return Err(error());
    };
    let Some(S::Let { id: opcode, .. }) = records.get(positions.opcode) else {
        return Err(error());
    };
    let record = check_record(records.get(positions.opcode + 1..).ok_or_else(error)?, &state, *offset, *opcode)
        .ok_or_else(error)?;
    let [.., result, S::Block {
        statements: dispatch,
    }, kind, _, store, _] = records.as_slice()
    else {
        return Err(error());
    };
    let chosen = local(result, ScalarType::U8, &byte(0)).ok_or_else(error)?;
    let kind = local(kind, ScalarType::U8, &b(chosen)).ok_or_else(error)?;
    if *store != element(state.kinds, state.index, b(kind)) {
        return Err(error());
    }
    let [selected, branches @ .., fallback] = dispatch.as_slice() else {
        return Err(error());
    };
    let selected = local(selected, ScalarType::Bool, &boolean(false)).ok_or_else(error)?;
    let unselected = not(b(selected));
    if !rejects(fallback, unselected.clone()) {
        return Err(error());
    }

    let rules = rules(&header, &state, &record);
    if branches.len() != rules.len() {
        return Err(error());
    }
    let dispatch_path = format!("/body/statements/{outer}/body/{}", records.len() - 5);
    let mut arms = Vec::with_capacity(rules.len());
    for (position, (statement, rule)) in branches.iter().zip(rules).enumerate() {
        let path = format!("{dispatch_path}/statements/{}", position + 1);
        let opcodes: String = rule.tags.iter().copied().map(char::from).collect();
        let bad_arm = || {
            invalid(format!(
                "frame validator opcode rule {opcodes} differs at {path}"
            ))
        };
        let S::If {
            condition,
            then_branch,
            else_branch,
        } = statement
        else {
            return Err(bad_arm());
        };
        let [effects @ .., S::Assign {
            place: Place::Local { id },
            value,
        }, selected_write] = then_branch.as_slice()
        else {
            return Err(bad_arm());
        };
        let mut tags = rule.tags.iter().map(|&op| eq(b(record.opcode), byte(op)));
        let membership = tags.next().ok_or_else(bad_arm)?;
        let membership = tags.fold(membership, or);
        let condition_when_available = match &rule.guard {
            Some(guard) => and(membership, guard.clone()),
            None => membership,
        };
        if *condition != and(unselected.clone(), condition_when_available)
            || !else_branch.is_empty()
            || *id != chosen
            || *selected_write != set(selected, boolean(true))
            || !check_output(&rule, effects, value, &header, &state, &record)
        {
            return Err(bad_arm());
        }
        arms.push(DispatchArm { path, opcodes });
    }
    let expected_return = S::Return {
        value: eq(
            at(state.kinds, math(Math::Subtract, b(state.count), size(1))),
            byte(b'i'),
        ),
    };
    if body.statements.last() != Some(&expected_return) {
        return Err(error());
    }

    let loop_path = arms
        .iter()
        .find(|arm| arm.opcodes == "w")
        .ok_or_else(error)?
        .path
        .clone();
    let loop_open = loop_open::LoopOpen {
        path: loop_path,
        opcode: record.opcode,
        selected,
        loops: header.loops,
        unary: record.unary,
        target: record.first,
        index: state.index,
        count: state.count,
        start: state.start,
        end: state.end,
        closer: state.closer,
        saw_exit: state.saw_exit,
        chosen,
        kinds: state.kinds,
        mutable: state.mutable,
    };
    let branch_path = arms.iter().find(|arm| arm.opcodes == "b").ok_or_else(error)?.path.clone();
    let branch_open = branch_open::BranchOpen {
        path: branch_path,
        opcode: record.opcode,
        selected,
        guards: header.guards,
        left_kind: record.left,
        trailing: record.trailing,
        target: record.second,
        index: state.index,
        count: state.count,
        start: state.start,
        end: state.end,
        closer: state.closer,
        saw_exit: state.saw_exit,
        chosen,
        kinds: state.kinds,
        mutable: state.mutable,
    };
    Ok((DispatchFact {
        status: "CHECKED_TYPED_DISPATCH",
        body_hash,
        header_rejection: format!("/body/statements/{}", positions.header + 5),
        fallback: format!("{dispatch_path}/statements/{}", branches.len() + 1),
        dispatch: dispatch_path,
        final_return: format!("/body/statements/{}", body.statements.len() - 1),
        arms,
        scope: "conditional on the exact frame provider results, checked numeric and memory bounds, and block-state invariants; native admission and execution correspondence are separate",
    }, loop_open, branch_open))
}
