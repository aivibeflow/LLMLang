//! Conditional state-transition facts for the exact typed frame validator.

use super::super::{stride_outcome::false_return, LoopDirection, Place};
use super::{
    binding, integer, BodyType, CheckedArithmetic, Comparison, Expression as E, ScalarBody,
    ScalarType, Statement as S, legacy_frame_body_hash,
};
use crate::{invalid, Result};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
pub(super) struct Paths {
    initialization: Vec<String>,
    pub(super) closing_memo: String,
    closer_guard: String,
    pub(super) branch_open: String,
    pub(super) loop_open: String,
    clear_loop: String,
    reset_end: String,
    reset_closer: String,
    pub(super) record_write: String,
    pub(super) outer_increment: String,
}

/// State and progress facts scoped to typed AST transitions under the count bounds.
#[derive(Serialize)]
pub struct StateFact {
    status: &'static str,
    pub(super) body_hash: &'static str,
    pub(super) paths: Paths,
    invariant: &'static str,
    clearing_invariant: &'static str,
    outer_variant: &'static str,
    clearing_variant: &'static str,
    counts_checked: u32,
    record_index_max: u32,
    clear_index_max: u32,
    remaining: [&'static str; 3],
}

fn compare(operator: Comparison, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn plus(id: u32, delta: u64) -> E {
    E::CheckedArithmetic {
        operator: CheckedArithmetic::Add,
        left: Box::new(binding(id)),
        right: Box::new(integer(ScalarType::Usize, delta)),
    }
}

fn zero(ty: ScalarType) -> E {
    integer(ty, 0)
}

fn local(id: u32, value: E) -> S {
    S::Assign {
        place: Place::Local { id },
        value,
    }
}

fn element(array: u32, index: u32, value: E) -> S {
    S::Assign {
        place: Place::Element {
            base: Box::new(binding(array)),
            index: Box::new(binding(index)),
        },
        value,
    }
}

fn initialized(statement: &S, ty: ScalarType, value: E) -> Option<u32> {
    match statement {
        S::Let {
            id,
            ty: BodyType::Scalar(actual),
            initializer,
        } if *actual == ty && *initializer == value => Some(*id),
        _ => None,
    }
}

fn initialized_array(statement: &S, ty: ScalarType, value: E) -> Option<u32> {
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
            && elements.iter().all(|item| *item == value) =>
        {
            Some(*id)
        }
        _ => None,
    }
}

fn has_conjunct(condition: &E, target: &E) -> bool {
    condition == target
        || matches!(condition, E::LogicalAnd { left, right }
        if has_conjunct(left, target) || has_conjunct(right, target))
}

/// Count assignments throughout the typed serialization, including expression branches.
fn local_writes(node: &Value, id: u32) -> usize {
    match node {
        Value::Array(items) => items.iter().map(|value| local_writes(value, id)).sum(),
        Value::Object(fields) => {
            usize::from(
                node["kind"] == "assign"
                    && node["place"]["kind"] == "local"
                    && node["place"]["id"] == id,
            ) + fields
                .values()
                .map(|value| local_writes(value, id))
                .sum::<usize>()
        }
        _ => 0,
    }
}

/// Check the integer transition endpoints for all supported record counts.
fn check_bounds() -> Result<()> {
    let state = |i, s, e, n| (0..=i).contains(&s) && i <= n && (e == 0 || i < e && e < n);
    let bad = || invalid("frame validator state transition violates its bounded invariant");
    for n in 1..=256_i32 {
        if !state(0, 0, 0, n) {
            return Err(bad());
        }
        for i in 0..n {
            let next = i + 1;
            // The inequalities are monotone in start and end. Check the
            // extreme allowed starts and ends for each nonempty interval.
            for start in [0, i] {
                if !state(next, start, 0, n) {
                    return Err(bad());
                }
                if next + 1 < n
                    && ![next + 1, n - 1]
                        .into_iter()
                        .all(|end| state(next, start, end, n))
                {
                    return Err(bad());
                }
            }
            for first_end in [next + 1, next + 2] {
                if first_end < n
                    && ![first_end, n - 1]
                        .into_iter()
                        .all(|end| state(next, next, end, n))
                {
                    return Err(bad());
                }
            }
            // If the closer is reached, the clear cursor starts at a value
            // in 0..=i. Each earlier cursor has an in-range store and a
            // nonnegative, strictly smaller remaining distance after step.
            if i > 255 || !(0..n - i).contains(&(n - next)) || !state(next, i, 0, n) {
                return Err(bad());
            }
        }
    }
    for index in 0..=255 {
        for cursor in 0..index {
            let next = cursor + 1;
            if cursor > 254 || next > index || !(0..index - cursor).contains(&(index - next)) {
                return Err(bad());
            }
        }
    }
    Ok(())
}

/// Replay only block-state, index bounds and progress on the exact typed body.
pub fn checked_state(body: &ScalarBody) -> Result<StateFact> {
    super::checked_calls(body)?;
    check_transitions(body, legacy_frame_body_hash())
}

/// Recompute block-state facts for the exact ordinary comparison body.
pub fn checked_ordinary_state(body: &ScalarBody) -> Result<StateFact> {
    if body.body_hash()? != super::ordinary_frame_body_hash() {
        return Err(invalid("ordinary validator state requires its exact typed body"));
    }
    check_transitions(body, super::ordinary_frame_body_hash())
}

/// One fixed local array and its uniform initial value.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ArrayState {
    pub declaration: String,
    pub binding: u32,
    pub element: ScalarType,
    pub length: u64,
    pub initial: ArrayInitial,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ArrayInitial {
    U8 { value: u8 },
    Bool { value: bool },
}

/// An ordered strict loop guard and its ordinary continuing update.
/// Executing the update remains conditional on reaching the backedge.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct LoopEdge {
    pub statement: String,
    pub counter: u32,
    pub bound: u32,
    pub direction: LoopDirection,
    pub guard: Comparison,
    pub step: String,
    pub checked_increment: u64,
}

/// Structural state and progress of the exact record and clearing shapes.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct LoopState {
    pub arrays: [ArrayState; 2],
    pub record: LoopEdge,
    pub clearing: LoopEdge,
    pub closes_when: u32,
    pub record_write: String,
    pub clearing_write: String,
}

struct LoopShape<'a> {
    projected: LoopState,
    position: usize,
    records: &'a [S],
    close_pos: usize,
    end: u32,
    closer: u32,
    saw_exit: u32,
}

/// Project the fixed state arrays and loop edges without evaluating bounds
/// or assuming that a checked increment or a callee returns normally.
pub fn project_loop_state(body: &ScalarBody) -> Result<LoopState> {
    Ok(project_loop_shape(body)?.projected)
}

fn project_loop_shape(body: &ScalarBody) -> Result<LoopShape<'_>> {
    let bad = || invalid("frame validator block-state structure differs");
    let (position, measure, guard, records) = body
        .statements
        .iter()
        .enumerate()
        .find_map(|(pos, statement)| {
            if let S::While {
                condition,
                body,
                measure,
            } = statement
            {
                Some((pos, measure, condition, body.as_slice()))
            } else {
                None
            }
        })
        .ok_or_else(bad)?;
    let E::Binding { id: count } = measure.bound else {
        return Err(bad());
    };
    let index = measure.counter;
    let size = ScalarType::Usize;
    let byte = ScalarType::U8;
    let no = E::Bool { value: false };
    let lt = |left, right| compare(Comparison::Less, left, right);
    if measure.direction != LoopDirection::IncrementToBound
        || *guard != lt(binding(index), binding(count))
    {
        return Err(bad());
    }

    let [.., kinds, mutable, start, end, closer, saw_exit, counter] = &body.statements[..position]
    else {
        return Err(bad());
    };
    let kinds = initialized_array(kinds, byte, zero(byte)).ok_or_else(bad)?;
    let mutable = initialized_array(mutable, ScalarType::Bool, no.clone()).ok_or_else(bad)?;
    let start = initialized(start, size, zero(size)).ok_or_else(bad)?;
    let end = initialized(end, size, zero(size)).ok_or_else(bad)?;
    let closer = initialized(closer, byte, zero(byte)).ok_or_else(bad)?;
    let saw_exit = initialized(saw_exit, ScalarType::Bool, no.clone()).ok_or_else(bad)?;
    if initialized(counter, size, zero(size)) != Some(index) {
        return Err(bad());
    }

    let bindings = [kinds, mutable, index, count, start, end, closer, saw_exit];
    if bindings.iter().enumerate().any(|(position, id)| bindings[..position].contains(id)) {
        return Err(bad());
    }

    let close_pos = records.len().checked_sub(3).ok_or_else(bad)?;
    let [S::If {
        condition: close,
        then_branch: finishing,
        else_branch,
    }, store, step] = &records[close_pos..]
    else {
        return Err(bad());
    };
    let E::Binding { id: ends_block } = close else {
        return Err(bad());
    };
    let [S::While {
        condition: clear_guard,
        body: clearing,
        measure: clear_measure,
    }, reset_end, reset_closer] = finishing.as_slice()
    else {
        return Err(bad());
    };
    let S::Assign {
        value: E::Binding { id: kind },
        ..
    } = store
    else {
        return Err(bad());
    };
    if !else_branch.is_empty()
        || clear_measure.direction != LoopDirection::IncrementToBound
        || clear_measure.counter != start
        || clear_measure.bound != binding(index)
        || *clear_guard != lt(binding(start), binding(index))
        || clearing.as_slice()
            != [
                element(kinds, start, zero(byte)),
                local(start, plus(start, 1)),
            ]
        || *reset_end != local(end, zero(size))
        || *reset_closer != local(closer, zero(byte))
        || *store != element(kinds, index, binding(*kind))
        || *step != local(index, plus(index, 1))
    {
        return Err(bad());
    }
    let record_path = format!("/body/statements/{position}");
    let clearing_path = format!("{record_path}/body/{close_pos}/then_branch/0");
    let edge = |statement: String, counter, bound, step_index| LoopEdge {
        step: format!("{statement}/body/{step_index}"),
        statement,
        counter,
        bound,
        direction: LoopDirection::IncrementToBound,
        guard: Comparison::Less,
        checked_increment: 1,
    };
    let array = |offset, binding, element, initial| ArrayState {
        declaration: format!("/body/statements/{}", position - offset),
        binding,
        element,
        length: 256,
        initial,
    };
    Ok(LoopShape {
        projected: LoopState {
            arrays: [
                array(7, kinds, byte, ArrayInitial::U8 { value: 0 }),
                array(6, mutable, ScalarType::Bool, ArrayInitial::Bool { value: false }),
            ],
            record_write: format!("{record_path}/body/{}/place", close_pos + 1),
            clearing_write: format!("{clearing_path}/body/0/place"),
            record: edge(record_path, index, count, close_pos + 2),
            clearing: edge(clearing_path, start, index, 1),
            closes_when: *ends_block,
        },
        position,
        records,
        close_pos,
        end,
        closer,
        saw_exit,
    })
}

fn check_transitions(body: &ScalarBody, body_hash: &'static str) -> Result<StateFact> {
    let bad = || invalid("frame validator block-state structure differs");
    let LoopShape { projected, position, records, close_pos, end, closer, saw_exit } =
        project_loop_shape(body)?;
    let index = projected.record.counter;
    let count = projected.record.bound;
    let start = projected.clearing.counter;
    let ends_block = projected.closes_when;
    let size = ScalarType::Usize;
    let byte = ScalarType::U8;
    let no = E::Bool { value: false };
    let yes = E::Bool { value: true };
    let lt = |left, right| compare(Comparison::Less, left, right);
    let gt = |left, right| compare(Comparison::Greater, left, right);
    let eq = |left, right| compare(Comparison::Equal, left, right);
    let memo = records[..close_pos]
        .iter()
        .position(|s| {
            initialized(s, ScalarType::Bool, eq(binding(end), plus(index, 1))) == Some(ends_block)
        })
        .ok_or_else(bad)?;
    let S::If {
        condition,
        then_branch,
        else_branch,
    } = records.get(memo + 1).ok_or_else(bad)?
    else {
        return Err(bad());
    };
    let [S::If {
        condition:
            E::Compare {
                operator: Comparison::NotEqual,
                left,
                right,
            },
        then_branch: reject,
        else_branch: okay,
    }] = then_branch.as_slice()
    else {
        return Err(bad());
    };
    let E::Binding { id: opcode } = **left else {
        return Err(bad());
    };
    let tag = |value: u8| eq(binding(opcode), integer(byte, value.into()));
    let [S::If {
        condition: E::LogicalOr { left: r, right: e },
        then_branch: stray,
        else_branch: ordinary,
    }] = else_branch.as_slice()
    else {
        return Err(bad());
    };
    if *condition != binding(ends_block)
        || **right != binding(closer)
        || !false_return(reject)
        || !okay.is_empty()
        || **r != tag(b'r')
        || **e != tag(b'e')
        || !false_return(stray)
        || !ordinary.is_empty()
    {
        return Err(bad());
    }

    let (dispatch_pos, dispatch) = records
        .get(memo + 2..close_pos)
        .ok_or_else(bad)?
        .iter()
        .enumerate()
        .find_map(|(pos, stmt)| {
            if let S::Block { statements } = stmt {
                Some((memo + 2 + pos, statements))
            } else {
                None
            }
        })
        .ok_or_else(bad)?;
    let [S::Let {
        id: selected,
        ty: BodyType::Scalar(ScalarType::Bool),
        initializer,
    }, branches @ .., S::If {
        condition: fallthrough,
        then_branch: missing,
        else_branch: none,
    }] = dispatch.as_slice()
    else {
        return Err(bad());
    };
    let unselected = E::LogicalNot {
        operand: Box::new(binding(*selected)),
    };
    if *initializer != no
        || *fallthrough != unselected
        || !false_return(missing)
        || !none.is_empty()
    {
        return Err(bad());
    }
    let select = local(*selected, yes);
    if !branches.iter().all(|statement| {
        matches!(
            statement, S::If { condition: E::LogicalAnd { left, .. }, then_branch, else_branch }
            if **left == unselected && then_branch.last() == Some(&select) && else_branch.is_empty()
        )
    }) {
        return Err(bad());
    }
    let opener = |code, close_tag, delta| -> Result<usize> {
        for (pos, statement) in branches.iter().enumerate() {
            let S::If {
                condition,
                then_branch,
                else_branch,
            } = statement
            else {
                continue;
            };
            if !has_conjunct(condition, &tag(code)) || !has_conjunct(condition, &unselected) {
                continue;
            }
            let [set_start, S::Assign {
                value: E::Binding { id: target },
                ..
            }, set_closer, rest @ ..] = then_branch.as_slice()
            else {
                return Err(bad());
            };
            if *set_start != local(start, plus(index, 1))
                || then_branch[1] != local(end, binding(*target))
                || *set_closer != local(closer, integer(byte, close_tag))
                || !else_branch.is_empty()
                || !has_conjunct(condition, &eq(binding(end), zero(size)))
                || !has_conjunct(condition, &gt(binding(*target), plus(index, delta)))
                || !has_conjunct(condition, &lt(binding(*target), binding(count)))
                || (code == b'w' && rest.first() != Some(&local(saw_exit, no.clone())))
            {
                return Err(bad());
            }
            return Ok(pos + 1);
        }
        Err(bad())
    };
    let branch_open = opener(b'b', u64::from(b'r'), 1)?;
    let loop_open = opener(b'w', u64::from(b'e'), 2)?;

    let serialized = serde_json::to_value(&body.statements)?;
    for (id, writes) in [
        (index, 1),
        (count, 0),
        (ends_block, 0),
        (opcode, 0),
        (*selected, branches.len()),
        (start, 3),
        (end, 3),
        (closer, 3),
        (saw_exit, 2),
    ] {
        if local_writes(&serialized, id) != writes {
            return Err(bad());
        }
    }
    check_bounds()?;

    let top = format!("/body/statements/{position}");
    let path = |position| format!("{top}/body/{position}");
    let closing = path(close_pos);
    let arm = |position| format!("{}/statements/{position}", path(dispatch_pos));
    Ok(StateFact {
        status: "CHECKED_AST_TRANSITIONS",
        body_hash,
        paths: Paths {
            initialization: (position - 7..position).map(|pos| format!("/body/statements/{pos}")).collect(),
            closing_memo: path(memo),
            closer_guard: path(memo + 1),
            branch_open: arm(branch_open),
            loop_open: arm(loop_open),
            clear_loop: format!("{closing}/then_branch/0"),
            reset_end: format!("{closing}/then_branch/1"),
            reset_closer: format!("{closing}/then_branch/2"),
            record_write: path(close_pos + 1),
            outer_increment: path(close_pos + 2),
        },
        invariant: "0 <= start <= index <= count; either end = closer = 0 or index < end < count and closer is r or e",
        clearing_invariant: "0 <= entry_start <= cursor <= index < count",
        outer_variant: "count - index",
        clearing_variant: "index - cursor",
        counts_checked: 256,
        record_index_max: 255,
        clear_index_max: 254,
        remaining: [
            "count in [1, 256] depends on the length guards and exact layout/provider facts",
            "saw_exit and opcode values have no functional correctness claim in this state fact",
            "ordinary native lowering and whole-body verification remain separate",
        ],
    })
}
