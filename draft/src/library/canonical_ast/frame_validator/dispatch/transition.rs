//! Check the shapes that instantiate the ordered dispatch and continuation laws.
//! Replay every frame-grammar payload, including the rejecting allocation and call paths.

mod grammar;

use super::{check_header, check_record, integer, Record, ScalarBody, State};
use crate::{
    canonical_ast::{
        frame_validator::ordinary_frame_body_hash, BodyType, CheckedArithmetic as Math, Comparison,
        ConversionMode, Expression as E, LoopDirection, Place, ScalarType, Statement as S,
    },
    invalid, Result,
};
use serde::Serialize;

/// Kernel-checked laws paired with the syntactic transition checker.
/// Runtime validation does not launch Lean.
pub const LAW_SOURCE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/frame_dispatch_transition.lean"
));

const DISPATCH: &str = "/body/statements/23/body/22";
const ORIGIN: &str = "/body/statements/23/body/3/initializer";
const REGISTER: &str = "/body/statements/23/body/22/statements/1";
const CONTINUATION: &str = "/body/statements/23/body/24";
const GROUPS: [&[u8]; 25] = [
    b"p", b"c", b"+-*", b"t", b"i", b"q", b"<=", b"b", b"r", b"mn", b"s", b"w", b"x", b"e", b"a",
    b"A", b"l", b"d", b"u", b"j", b"k", b"R", b"G", b"W", b"C",
];

#[derive(Serialize)]
pub struct CheckedTransitions {
    #[serde(skip)]
    entry_bindings: [u32; 8],
    dispatch: &'static str,
    record_origin: &'static str,
    checked_ordered_arms: usize,
    checked_payloads: Vec<String>,
    continuation: &'static str,
    premise: &'static str,
}

impl CheckedTransitions {
    pub(crate) fn entry_bindings(&self) -> [u32; 8] {
        self.entry_bindings
    }
}

fn changed(path: &str) -> crate::Error {
    invalid(format!("validator dispatch transition differs at {path}"))
}

fn require(holds: bool, path: &str) -> Result<()> {
    if holds {
        Ok(())
    } else {
        Err(changed(path))
    }
}

fn binding(id: u32) -> E {
    E::Binding { id }
}

fn number(kind: ScalarType, value: u64) -> E {
    integer(kind, value)
}

fn compare(operator: Comparison, a: E, b: E) -> E {
    E::Compare {
        operator,
        left: Box::new(a),
        right: Box::new(b),
    }
}

fn arithmetic(operator: Math, a: E, b: E) -> E {
    E::CheckedArithmetic {
        operator,
        left: Box::new(a),
        right: Box::new(b),
    }
}

fn assign(place: u32, value: E) -> S {
    S::Assign {
        place: Place::Local { id: place },
        value,
    }
}

fn store(array: u32, index: u32, value: E) -> S {
    S::Assign {
        place: Place::Element {
            base: Box::new(binding(array)),
            index: Box::new(binding(index)),
        },
        value,
    }
}

fn read(array: u32, index: E) -> E {
    E::Index {
        base: Box::new(binding(array)),
        index: Box::new(index),
    }
}

fn not_selected(id: u32) -> E {
    E::LogicalNot {
        operand: Box::new(binding(id)),
    }
}

fn constant(kind: u8) -> E {
    number(ScalarType::U8, kind.into())
}

fn size(value: u64) -> E {
    number(ScalarType::Usize, value)
}

fn at_next(index: u32) -> E {
    arithmetic(Math::Add, binding(index), size(1))
}

fn tag(opcode: u32, byte: u8) -> E {
    compare(Comparison::Equal, binding(opcode), constant(byte))
}

/// Extract the ordered operands of one associative short-circuit chain.
fn ordered<'a>(term: &'a E, is_and: bool, steps: &mut Vec<&'a E>) {
    match (term, is_and) {
        (E::LogicalAnd { left, right }, true) | (E::LogicalOr { left, right }, false) => {
            ordered(left, is_and, steps);
            ordered(right, is_and, steps);
        }
        _ => steps.push(term),
    }
}

fn tags(term: &E, opcode: u32, expected: &[u8]) -> bool {
    let mut steps = Vec::new();
    ordered(term, false, &mut steps);
    steps.len() == expected.len()
        && steps
            .into_iter()
            .zip(expected)
            .all(|(step, &byte)| *step == tag(opcode, byte))
}

fn pure_guard(term: &E) -> bool {
    match term {
        E::Bool { .. } | E::Integer { .. } | E::Binding { .. } => true,
        E::LogicalAnd { left, right }
        | E::LogicalOr { left, right }
        | E::Compare { left, right, .. }
        | E::CheckedArithmetic { left, right, .. }
        | E::Index {
            base: left,
            index: right,
        } => pure_guard(left) && pure_guard(right),
        E::LogicalNot { operand }
        | E::IntegerConversion {
            operand,
            mode: ConversionMode::Proof,
            ..
        } => pure_guard(operand),
        _ => false,
    }
}

/// No operation may alter the selector, opcode or pending result before the
/// arm's commit pair. An early reject terminates instead of resuming the scan.
fn arm_prefix_preserves_registers(statements: &[S], protected: &[u32]) -> bool {
    statements.iter().all(|stmt| match stmt {
        S::Let {
            id, initializer, ..
        }
        | S::TempLet {
            id, initializer, ..
        } => !protected.contains(id) && pure_guard(initializer),
        S::Assign {
            place: Place::Local { id },
            value,
        } => !protected.contains(id) && pure_guard(value),
        S::Assign {
            place: Place::Element { base, index },
            value,
        } => pure_guard(base) && pure_guard(index) && pure_guard(value),
        S::If {
            condition,
            then_branch,
            else_branch,
        } => {
            pure_guard(condition)
                && arm_prefix_preserves_registers(then_branch, protected)
                && arm_prefix_preserves_registers(else_branch, protected)
        }
        S::Return {
            value: E::Bool { value: false },
        } => true,
        _ => false,
    })
}

fn arm<'a>(
    source: &'a S,
    selected: u32,
    chosen: u32,
    opcode: u32,
    opcodes: &[u8],
    path: &str,
) -> Result<(Vec<&'a E>, &'a [S], &'a E)> {
    let S::If {
        condition: E::LogicalAnd { left, right },
        then_branch,
        else_branch,
    } = source
    else {
        return Err(changed(path));
    };
    require(
        **left == not_selected(selected) && else_branch.is_empty(),
        path,
    )?;
    let [prefix @ .., S::Assign {
        place: Place::Local { id },
        value,
    }, latch] = then_branch.as_slice()
    else {
        return Err(changed(path));
    };
    require(
        *id == chosen
            && *latch == assign(selected, E::Bool { value: true })
            && arm_prefix_preserves_registers(prefix, &[selected, chosen, opcode]),
        path,
    )?;
    // The payload follows the opcode membership test. Inspect only the
    // left spine to keep disjunctions inside a payload in their own branch.
    let mut guard = Vec::new();
    ordered(right, true, &mut guard);
    let Some((membership, payload)) = guard.split_first() else {
        return Err(changed(path));
    };
    require(
        tags(membership, opcode, opcodes) && payload.iter().all(|term| pure_guard(term)),
        path,
    )?;
    Ok((payload.to_vec(), prefix, value))
}

fn reject(source: &S, test: E) -> bool {
    matches!(source, S::If { condition, then_branch, else_branch }
        if *condition == test && then_branch == &[S::Return { value: E::Bool { value: false } }]
            && else_branch.is_empty())
}

fn close_precondition(
    memo: &S,
    check: &S,
    end: u32,
    index: u32,
    closer: u32,
    opcode: u32,
) -> Result<u32> {
    let expected = compare(Comparison::Equal, binding(end), at_next(index));
    let S::Let {
        id,
        ty: BodyType::Scalar(ScalarType::Bool),
        initializer,
    } = memo
    else {
        return Err(changed(CONTINUATION));
    };
    let S::If {
        condition,
        then_branch,
        else_branch,
    } = check
    else {
        return Err(changed(CONTINUATION));
    };
    let ([matching], [stray]) = (then_branch.as_slice(), else_branch.as_slice()) else {
        return Err(changed(CONTINUATION));
    };
    let closing_opcode = E::LogicalOr {
        left: Box::new(tag(opcode, b'r')),
        right: Box::new(tag(opcode, b'e')),
    };
    require(
        *initializer == expected
            && *condition == binding(*id)
            && reject(
                matching,
                compare(Comparison::NotEqual, binding(opcode), binding(closer)),
            )
            && reject(stray, closing_opcode),
        CONTINUATION,
    )?;
    Ok(*id)
}

/// Match the clear loop and the common write and increment. The half-open
/// range law is valid for any original cells and any selected kind.
fn continuation(close: &S, write: &S, step: &S, state: &State, memo: u32, kind: u32) -> Result<()> {
    let S::If {
        condition,
        then_branch,
        else_branch,
    } = close
    else {
        return Err(changed(CONTINUATION));
    };
    let [S::While {
        condition: guard,
        body: clearing,
        measure,
    }, reset, closer] = then_branch.as_slice()
    else {
        return Err(changed(CONTINUATION));
    };
    require(
        *condition == binding(memo)
            && else_branch.is_empty()
            && *guard == compare(Comparison::Less, binding(state.start), binding(state.index))
            && measure.counter == state.start
            && measure.bound == binding(state.index)
            && measure.direction == LoopDirection::IncrementToBound
            && *clearing
                == [
                    store(state.kinds, state.start, constant(0)),
                    assign(state.start, at_next(state.start)),
                ]
            && *reset == assign(state.end, size(0))
            && *closer == assign(state.closer, constant(0))
            && *write == store(state.kinds, state.index, binding(kind))
            && *step == assign(state.index, at_next(state.index)),
        CONTINUATION,
    )
}

fn id(source: &S, kind: ScalarType) -> Option<u32> {
    match source {
        S::Let {
            id,
            ty: BodyType::Scalar(actual),
            ..
        } if *actual == kind => Some(*id),
        _ => None,
    }
}

/// Link the record roles to the actual loop ordinal and surviving frame.
/// The signed prefix check also follows the result of the stride call
/// through both the unsigned offset and the signed reader argument.
fn record_origin(records: &[S], index: u32, input: u32) -> Result<(u32, u32)> {
    let (prefix, opcode_step) = records.split_at(8);
    let S::Let {
        initializer: ordinal,
        ..
    } = &prefix[0]
    else {
        return Err(changed(ORIGIN));
    };
    let S::Let {
        id: signed,
        initializer: E::DirectCall { arguments, .. },
        ..
    } = &prefix[6]
    else {
        return Err(changed(ORIGIN));
    };
    let S::Let {
        id: opcode,
        ty: BodyType::Scalar(ScalarType::U8),
        initializer:
            E::IntegerConversion {
                source: ScalarType::I32,
                target: ScalarType::U8,
                mode: ConversionMode::Proof,
                operand,
            },
    } = &opcode_step[0]
    else {
        return Err(changed(ORIGIN));
    };
    require(
        *ordinal == binding(index)
            && arguments.first() == Some(&binding(input))
            && **operand == binding(*signed)
            && super::super::super::signed_opcode::check_ordinary_prefix(prefix, *signed),
        ORIGIN,
    )?;
    let offset = id(&prefix[5], ScalarType::Usize).ok_or_else(|| changed(ORIGIN))?;
    Ok((offset, *opcode))
}

/// Independently replay the exact source sites. The authoring caller already
/// checked the source/VIR pairing and the provider-dependent bounds.
pub fn check(body: &ScalarBody) -> Result<CheckedTransitions> {
    require(body.body_hash()? == ordinary_frame_body_hash(), DISPATCH)?;
    let entries = &body.statements;
    let header = check_header(entries.get(7..).ok_or_else(|| changed(DISPATCH))?)
        .ok_or_else(|| changed(DISPATCH))?;
    let [before @ .., S::While {
        condition,
        body: records,
        measure,
    }, final_return] = entries.as_slice()
    else {
        return Err(changed(DISPATCH));
    };
    require(before.len() == 23 && records.len() == 27, DISPATCH)?;
    let shape = super::super::state::project_loop_state(body)?;
    let state = State {
        kinds: shape.arrays[0].binding,
        mutable: shape.arrays[1].binding,
        index: shape.record.counter,
        count: shape.record.bound,
        start: shape.clearing.counter,
        end: id(&before[19], ScalarType::Usize).ok_or_else(|| changed(CONTINUATION))?,
        closer: id(&before[20], ScalarType::U8).ok_or_else(|| changed(CONTINUATION))?,
        saw_exit: id(&before[21], ScalarType::Bool).ok_or_else(|| changed(CONTINUATION))?,
    };
    require(
        *condition == compare(Comparison::Less, binding(state.index), binding(state.count))
            && measure.counter == state.index
            && measure.bound == binding(state.count)
            && measure.direction == LoopDirection::IncrementToBound,
        CONTINUATION,
    )?;
    let header_geometry = super::super::vir_prefix::header::project_header(body)?;
    require(header_geometry.count.result_binding == state.count, ORIGIN)?;
    let (offset, opcode) = record_origin(
        records,
        state.index,
        header_geometry.capacity.extent.argument,
    )?;
    let record =
        check_record(&records[9..], &state, offset, opcode).ok_or_else(|| changed(REGISTER))?;
    let memo = close_precondition(
        &records[19],
        &records[20],
        state.end,
        state.index,
        state.closer,
        opcode,
    )?;
    let S::Let {
        id: chosen,
        ty: BodyType::Scalar(ScalarType::U8),
        initializer,
    } = &records[21]
    else {
        return Err(changed(DISPATCH));
    };
    let S::Block { statements } = &records[22] else {
        return Err(changed(DISPATCH));
    };
    let [S::Let {
        id: selected,
        ty: BodyType::Scalar(ScalarType::Bool),
        initializer: pending,
    }, arms @ .., fallback] = statements.as_slice()
    else {
        return Err(changed(DISPATCH));
    };
    require(
        *initializer == constant(0)
            && *pending == (E::Bool { value: false })
            && reject(fallback, not_selected(*selected))
            && arms.len() == GROUPS.len(),
        DISPATCH,
    )?;
    let mut seen = [false; 256];
    let mut checked_payloads = Vec::with_capacity(arms.len());
    for (i, (source, opcodes)) in arms.iter().zip(GROUPS).enumerate() {
        let path = format!("{DISPATCH}/statements/{}", i + 1);
        for &opcode in opcodes {
            require(
                !std::mem::replace(&mut seen[usize::from(opcode)], true),
                &path,
            )?;
        }
        let (tests, effects, result) = arm(source, *selected, *chosen, opcode, opcodes, &path)?;
        grammar::check(
            opcodes, &tests, effects, result, &header, &state, &record, &path,
        )?;
        checked_payloads.push(path);
    }
    let kind = id(&records[23], ScalarType::U8).ok_or_else(|| changed(CONTINUATION))?;
    require(
        matches!(&records[23], S::Let { initializer, .. } if *initializer == binding(*chosen)),
        CONTINUATION,
    )?;
    continuation(&records[24], &records[25], &records[26], &state, memo, kind)?;
    let last = read(
        state.kinds,
        arithmetic(Math::Subtract, binding(state.count), size(1)),
    );
    require(
        *final_return
            == (S::Return {
                value: compare(Comparison::Equal, last, constant(b'i')),
            }),
        CONTINUATION,
    )?;
    Ok(CheckedTransitions {
        entry_bindings: [state.kinds, state.mutable, state.start, state.end, state.closer,
            state.saw_exit, state.index, state.count],
        dispatch: DISPATCH,
        record_origin: ORIGIN,
        checked_ordered_arms: GROUPS.len(),
        checked_payloads,
        continuation: CONTINUATION,
        premise: "paired typed source and VIR with pinned providers, 0 <= start <= index < count <= 256, the checked block invariant and a verified payload at the continuation",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::LoopMeasure;

    fn bool_value(value: bool) -> E {
        E::Bool { value }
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

    fn state() -> State {
        State {
            kinds: 2,
            mutable: 3,
            start: 4,
            end: 5,
            closer: 6,
            saw_exit: 7,
            index: 8,
            count: 9,
        }
    }

    #[test]
    fn selection_requires_short_circuit_order_and_a_write_free_decline() {
        let selected = 10;
        let chosen = 11;
        let opcode = 12;
        let cases = |first, second| or(tag(opcode, first), tag(opcode, second));
        let make = |condition, prefix: Vec<S>, on_decline| {
            let mut then_branch = prefix;
            then_branch.extend([
                assign(chosen, constant(b'i')),
                assign(selected, bool_value(true)),
            ]);
            S::If {
                condition,
                then_branch,
                else_branch: on_decline,
            }
        };
        let correct = and(not_selected(selected), cases(b'+', b'-'));
        let check = |statement: &S| arm(statement, selected, chosen, opcode, b"+-", "/arm").is_ok();
        assert!(check(&make(correct.clone(), vec![], vec![])));
        assert!(!check(&make(
            and(cases(b'+', b'-'), not_selected(selected)),
            vec![],
            vec![]
        )));
        assert!(!check(&make(
            and(not_selected(selected), cases(b'-', b'+')),
            vec![],
            vec![]
        )));
        assert!(!check(&make(
            correct.clone(),
            vec![],
            vec![assign(2, constant(0))]
        )));
        assert!(!check(&make(
            correct.clone(),
            vec![assign(opcode, constant(b'p'))],
            vec![]
        )));
        let mut no_commit = make(correct, vec![], vec![]);
        let S::If { then_branch, .. } = &mut no_commit else {
            unreachable!()
        };
        then_branch.pop();
        assert!(!check(&no_commit));
    }

    #[test]
    fn clearing_must_stop_before_the_record_store_and_keep_the_memo() {
        let state = state();
        let memo = 13;
        let kind = 14;
        let make = |guard_operator, zero_array, memo_binding| S::If {
            condition: binding(memo_binding),
            then_branch: vec![
                S::While {
                    condition: compare(guard_operator, binding(state.start), binding(state.index)),
                    body: vec![
                        store(zero_array, state.start, constant(0)),
                        assign(state.start, at_next(state.start)),
                    ],
                    measure: LoopMeasure {
                        counter: state.start,
                        bound: binding(state.index),
                        direction: LoopDirection::IncrementToBound,
                    },
                },
                assign(state.end, size(0)),
                assign(state.closer, constant(0)),
            ],
            else_branch: Vec::new(),
        };
        let check = |close: &S, target| {
            continuation(
                close,
                &store(state.kinds, target, binding(kind)),
                &assign(state.index, at_next(state.index)),
                &state,
                memo,
                kind,
            )
            .is_ok()
        };
        let correct = make(Comparison::Less, state.kinds, memo);
        assert!(check(&correct, state.index));
        assert!(!check(&correct, state.start));
        assert!(!check(
            &make(Comparison::LessOrEqual, state.kinds, memo),
            state.index
        ));
        assert!(!check(
            &make(Comparison::Less, state.mutable, memo),
            state.index
        ));
        assert!(!check(
            &make(Comparison::Less, state.kinds, 15),
            state.index
        ));
    }

    #[test]
    fn register_grammar_requires_header_arity_padding_and_both_result_kinds() {
        use super::super::Header;
        let state = state();
        let header = Header {
            wide: 12,
            storage: 13,
            loops: 14,
            reads: 15,
            guards: 16,
            input_arity: 17,
        };
        let r = Record {
            opcode: 18,
            first: 19,
            second: 20,
            third: 21,
            last_zero: 22,
            trailing: 23,
            unary: 24,
            left: 25,
            right: 26,
        };
        let arity = |id| E::IntegerConversion {
            source: ScalarType::U8,
            target: ScalarType::Usize,
            mode: ConversionMode::Proof,
            operand: Box::new(binding(id)),
        };
        let join = |byte| {
            vec![S::TempLet {
                id: 27,
                ty: BodyType::Scalar(ScalarType::U8),
                initializer: constant(byte),
            }]
        };
        let effect = |view| S::If {
            condition: and(
                binding(header.reads),
                compare(Comparison::Equal, binding(r.first), size(0)),
            ),
            then_branch: join(view),
            else_branch: join(b'i'),
        };
        let test = |arity_binding, padding_binding, view| {
            let bound = compare(Comparison::Less, binding(r.first), arity(arity_binding));
            grammar::check(
                b"p",
                &[&bound, &binding(padding_binding)],
                &[effect(view)],
                &binding(27),
                &header,
                &state,
                &r,
                REGISTER,
            )
            .is_ok()
        };
        assert!(test(header.input_arity, r.unary, b'v'));
        assert!(!test(1, r.unary, b'v'));
        assert!(!test(header.input_arity, r.trailing, b'v'));
        assert!(!test(header.input_arity, r.unary, b'i'));
    }
}
